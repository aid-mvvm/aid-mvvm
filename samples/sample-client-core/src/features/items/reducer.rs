use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};

use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CoreError, EffectId, EffectMetadata, EffectPriority,
    EffectSchedule, HasEffectId, Reducer, ResponseParser, Transition,
};
use aid_mvvm_router::{
    DeepLinkTabPolicy, NavigationEvent, NavigationStack, NavigationState, Route, RouterError,
    TabId, TabPlacement, TabWorkspace, TabWorkspaceEvent,
};
use serde::Deserialize;

use super::effect::ItemsEffect;
use super::event::ItemsEvent;
use super::routes::{
    ItemsNavigationAction, ItemsRoute, action_to_event, initial_navigation,
    navigation_from_projection, parse_items_deep_link, project_navigation,
};
use super::state::{
    CollectionSummary, ItemDetail, ItemDetailStatus, ItemsError, ItemsListStatus, ItemsState,
    ScreenContent, ScreenEntryState, ScreenLoadStatus, SubDetail, SubDetailSummary,
};
use super::tabs::{
    apply_workspace_event_with_transition, find_route_tab_index, hierarchy_tab_id, home_tab_id,
    initial_tab_workspace, item_tab_id, latest_transition, sync_active_tab, title_for_route,
};
use crate::config::SampleConfig;

#[derive(Debug, Clone)]
pub struct ItemsReducer {
    pub config: SampleConfig,
    next_effect_seq: Arc<AtomicU32>,
    next_screen_seq: Arc<AtomicU64>,
}

impl ItemsReducer {
    pub fn new(config: SampleConfig) -> Self {
        Self {
            config,
            next_effect_seq: Arc::new(AtomicU32::new(1)),
            next_screen_seq: Arc::new(AtomicU64::new(0)),
        }
    }

    fn assign_screen_ids(
        &self,
        routes: Vec<ItemsRoute>,
    ) -> Result<aid_mvvm_router::ReconstructedStack<ItemsRoute>, ItemsError> {
        let mut next = self
            .next_screen_seq
            .fetch_add(routes.len() as u64, Ordering::Relaxed);
        aid_mvvm_router::assign_screen_ids(routes, &mut next).map_err(ItemsError::from)
    }

    fn load_screen_kind(route: &ItemsRoute) -> Option<&'static str> {
        match route {
            ItemsRoute::Collections => Some("collections"),
            ItemsRoute::CollectionItems { .. } => Some("collection-items"),
            ItemsRoute::CollectionItemDetail { .. } => Some("collection-item-detail"),
            ItemsRoute::CollectionItemSubDetail { .. } => Some("collection-item-subdetail"),
            _ => None,
        }
    }

    fn load_screen_effect_id(
        &self,
        route: &ItemsRoute,
        screen_id: &aid_mvvm_core::ScreenId,
    ) -> EffectId {
        let kind = Self::load_screen_kind(route).unwrap_or("collections");
        let seq = self.next_effect_seq.fetch_add(1, Ordering::Relaxed);
        EffectId {
            value: format!("load-screen-{kind}-{}-{seq}", screen_id.value),
        }
    }

    fn load_screen_request(
        &self,
        effect_id: EffectId,
        route: &ItemsRoute,
    ) -> Result<ApiRequest, ItemsError> {
        let path = route.to_serialized().path;
        Ok(ApiRequest::new(effect_id, ApiMethod::Get, path)?
            .with_header("accept", "application/json")?)
    }

    fn active_tab_index(&self, next: &ItemsState) -> Result<usize, ItemsError> {
        let active_id = next
            .tabs
            .active_tab
            .clone()
            .ok_or(RouterError::NoActiveTab)?;
        next.tabs
            .tabs
            .iter()
            .position(|tab| tab.id == active_id)
            .ok_or_else(|| RouterError::UnknownTab {
                tab_id: active_id.value.clone(),
            })
            .map_err(ItemsError::from)
    }

    fn schedule_reconstructed_stack(
        &self,
        next: &mut ItemsState,
        tab_index: usize,
        stack_routes: Vec<ItemsRoute>,
        high_priority_destination: bool,
    ) -> Result<Vec<ItemsEffect>, ItemsError> {
        if stack_routes.is_empty() {
            return Ok(Vec::new());
        }
        let reconstructed = self.assign_screen_ids(stack_routes)?;
        let destination = reconstructed
            .entries
            .last()
            .cloned()
            .ok_or(ItemsError::EmptyItemId)?;
        let destination_effect_id =
            self.load_screen_effect_id(&destination.route, &destination.screen_id);
        let mut schedules =
            reconstructed.deep_link_schedules(std::slice::from_ref(&destination_effect_id));
        if !high_priority_destination && let Some((_, schedule)) = schedules.first_mut() {
            schedule.priority = EffectPriority::Background;
        }
        let mut entries: Vec<ScreenEntryState> = Vec::new();
        let mut effects: Vec<ItemsEffect> = Vec::new();
        for (screen_id, schedule) in &schedules {
            let Some(entry) = reconstructed
                .entries
                .iter()
                .find(|e| &e.screen_id == screen_id)
            else {
                continue;
            };
            let effect_id = if *screen_id == destination.screen_id {
                destination_effect_id.clone()
            } else {
                self.load_screen_effect_id(&entry.route, screen_id)
            };
            let request = self.load_screen_request(effect_id.clone(), &entry.route)?;
            entries.push(ScreenEntryState {
                screen_id: screen_id.clone(),
                route: entry.route.clone(),
                status: ScreenLoadStatus::Loading,
                active_effect_id: Some(effect_id.clone()),
                active_schedule: Some(schedule.clone()),
            });
            effects.push(ItemsEffect::LoadScreen {
                effect_id,
                screen_id: screen_id.clone(),
                route: entry.route.clone(),
                request,
                schedule: schedule.clone(),
            });
        }
        // Preserve reconstructed order (root -> destination) for screen_entries.
        entries.sort_by_key(|e| {
            reconstructed
                .entries
                .iter()
                .position(|r| r.screen_id == e.screen_id)
                .unwrap_or(usize::MAX)
        });
        let tab_id = next
            .tabs
            .tabs
            .get(tab_index)
            .map(|t| t.id.clone())
            .ok_or(ItemsError::EmptyItemId)?;
        next.tabs.tabs[tab_index].screen_entries = entries;
        for effect in &effects {
            next.tabs = apply_workspace_event_with_transition(
                &next.tabs,
                TabWorkspaceEvent::TrackEffect {
                    tab_id: tab_id.clone(),
                    effect_id: effect.effect_id().clone(),
                },
            )?;
        }
        Ok(effects)
    }

    fn push_hierarchical(
        &self,
        mut next: ItemsState,
        route: ItemsRoute,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        self.apply_navigation_to_active_tab(
            &mut next,
            NavigationEvent::Push {
                route: route.clone(),
            },
        )?;
        let tab_index = self.active_tab_index(&next)?;
        let reconstructed = self.assign_screen_ids(vec![route.clone()])?;
        let entry = reconstructed
            .entries
            .into_iter()
            .next()
            .ok_or(ItemsError::EmptyItemId)?;
        let effect_id = self.load_screen_effect_id(&route, &entry.screen_id);
        let request = self.load_screen_request(effect_id.clone(), &route)?;
        let schedule = EffectSchedule {
            screen_id: Some(entry.screen_id.clone()),
            priority: EffectPriority::High,
            prerequisite_effect_ids: Vec::new(),
        };
        next.tabs.tabs[tab_index]
            .screen_entries
            .push(ScreenEntryState {
                screen_id: entry.screen_id.clone(),
                route: route.clone(),
                status: ScreenLoadStatus::Loading,
                active_effect_id: Some(effect_id.clone()),
                active_schedule: Some(schedule.clone()),
            });
        let tab_id = next.tabs.tabs[tab_index].id.clone();
        next.tabs = apply_workspace_event_with_transition(
            &next.tabs,
            TabWorkspaceEvent::TrackEffect {
                tab_id,
                effect_id: effect_id.clone(),
            },
        )?;
        sync_active_tab(&mut next);
        Ok(Transition::new(
            next,
            vec![ItemsEffect::LoadScreen {
                effect_id,
                screen_id: entry.screen_id,
                route,
                request,
                schedule,
            }],
        ))
    }

    fn open_deep_link(
        &self,
        mut next: ItemsState,
        url: &str,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let route = parse_items_deep_link(url)?;
        match route {
            ItemsRoute::List => {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::Select {
                        tab_id: home_tab_id(),
                    },
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsRoute::Detail { item_id } => {
                let tab_id = item_tab_id(&item_id)?;
                if next.tabs.tab(&tab_id).is_some() {
                    next.tabs = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::Select {
                            tab_id: tab_id.clone(),
                        },
                    )?;
                } else {
                    let title = self.title_for_item(&next, &item_id);
                    next.tabs = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::OpenDeepLink {
                            tab_id: tab_id.clone(),
                            title,
                            route: ItemsRoute::Detail {
                                item_id: item_id.clone(),
                            },
                            policy: DeepLinkTabPolicy::FocusExisting,
                            placement: TabPlacement::End,
                        },
                    )?;
                }
                sync_active_tab(&mut next);
                self.fetch_detail(next, &item_id)
            }
            _ => {
                let stack = aid_mvvm_router::resolve_deep_link_stack::<ItemsRoute>(url)?;
                let stack_routes = stack.routes.clone();
                let Some(destination) = stack_routes.last().cloned() else {
                    return Ok(Transition::state_only(next));
                };
                if let Some(idx) = find_route_tab_index(&next.tabs, &destination) {
                    let tab_id = next.tabs.tabs[idx].id.clone();
                    next.tabs = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::Select { tab_id },
                    )?;
                    sync_active_tab(&mut next);
                    return Ok(Transition::state_only(next));
                }
                let tab_id = hierarchy_tab_id(&destination)?;
                let title = title_for_route(&destination);
                let root = stack_routes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| destination.clone());
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::OpenDeepLink {
                        tab_id: tab_id.clone(),
                        title,
                        route: root,
                        policy: DeepLinkTabPolicy::FocusExisting,
                        placement: TabPlacement::End,
                    },
                )?;
                let idx = next
                    .tabs
                    .tabs
                    .iter()
                    .position(|t| t.id == tab_id)
                    .ok_or(ItemsError::EmptyItemId)?;
                let last_transition = next.tabs.tabs[idx].navigation.last_transition.clone();
                let nav_state = NavigationState::with_stack(NavigationStack::from_routes(
                    stack_routes.clone(),
                )?)?;
                next.tabs.tabs[idx].navigation =
                    super::routes::project_navigation_with_transition(&nav_state, last_transition);
                let effects =
                    self.schedule_reconstructed_stack(&mut next, idx, stack_routes, true)?;
                sync_active_tab(&mut next);
                Ok(Transition::new(next, effects))
            }
        }
    }

    fn handle_back_or_pop(
        &self,
        mut next: ItemsState,
        event: NavigationEvent<ItemsRoute>,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let captured = (|| -> Option<(usize, ItemsRoute, ScreenEntryState, usize)> {
            let idx = self.active_tab_index(&next).ok()?;
            let tab = &next.tabs.tabs[idx];
            let current = tab.navigation.current_route.clone();
            let top = tab.screen_entries.last().cloned()?;
            if top.route != current {
                return None;
            }
            Some((idx, current, top, tab.navigation.active_stack.len()))
        })();
        self.apply_navigation_to_active_tab(&mut next, event)?;
        if let Some((_, before_route, popped, before_len)) = captured {
            let Ok(idx) = self.active_tab_index(&next) else {
                sync_active_tab(&mut next);
                return Ok(Transition::state_only(next));
            };
            let tab = &next.tabs.tabs[idx];
            if tab.navigation.active_stack.len() >= before_len
                || tab.navigation.current_route == before_route
            {
                sync_active_tab(&mut next);
                return Ok(Transition::state_only(next));
            }
            let active_metadata: Vec<EffectMetadata> = tab
                .screen_entries
                .iter()
                .filter_map(|e| {
                    e.active_effect_id.clone().map(|id| {
                        EffectMetadata::from_schedule(
                            id,
                            e.active_schedule.clone().unwrap_or_default(),
                        )
                    })
                })
                .collect();
            next.tabs.tabs[idx]
                .screen_entries
                .retain(|e| e.screen_id != popped.screen_id);
            let visible_screen_id = next.tabs.tabs[idx]
                .screen_entries
                .last()
                .filter(|e| e.route == next.tabs.tabs[idx].navigation.current_route)
                .map(|e| e.screen_id.clone());
            let (cancelled, promotions) = aid_mvvm_core::reconcile_screen_effects_on_back(
                std::slice::from_ref(&popped.screen_id),
                visible_screen_id.as_ref(),
                &active_metadata,
            );
            for effect_id in cancelled {
                if let Ok(ws) = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::CompleteEffect { effect_id },
                ) {
                    next.tabs = ws;
                }
            }
            for promotion in &promotions {
                if let Some(entry) = next.tabs.tabs[idx]
                    .screen_entries
                    .iter_mut()
                    .find(|e| e.active_effect_id.as_ref() == Some(&promotion.effect_id))
                {
                    entry.active_schedule = Some(EffectSchedule {
                        screen_id: Some(entry.screen_id.clone()),
                        priority: EffectPriority::High,
                        prerequisite_effect_ids: Vec::new(),
                    });
                }
            }
            sync_active_tab(&mut next);
            return Ok(Transition::state_only(next).with_priority_changes(promotions));
        }
        sync_active_tab(&mut next);
        Ok(Transition::state_only(next))
    }

    fn handle_screen_result(
        &self,
        mut next: ItemsState,
        screen_id: aid_mvvm_core::ScreenId,
        status: ScreenLoadStatus,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let Some((tab_idx, entry_idx)) = next.tabs.tabs.iter().enumerate().find_map(|(ti, tab)| {
            tab.screen_entries
                .iter()
                .position(|e| e.screen_id == screen_id)
                .map(|ei| (ti, ei))
        }) else {
            return Ok(Transition::state_only(next));
        };
        let Some(effect_id) = next.tabs.tabs[tab_idx].screen_entries[entry_idx]
            .active_effect_id
            .clone()
        else {
            return Ok(Transition::state_only(next));
        };
        next.tabs.tabs[tab_idx].screen_entries[entry_idx].status = status;
        next.tabs.tabs[tab_idx].screen_entries[entry_idx].active_effect_id = None;
        next.tabs.tabs[tab_idx].screen_entries[entry_idx].active_schedule = None;
        for other in next.tabs.tabs[tab_idx].screen_entries.iter_mut() {
            if let Some(schedule) = &mut other.active_schedule {
                schedule
                    .prerequisite_effect_ids
                    .retain(|id| id != &effect_id);
            }
        }
        if let Ok(ws) = apply_workspace_event_with_transition(
            &next.tabs,
            TabWorkspaceEvent::CompleteEffect { effect_id },
        ) {
            next.tabs = ws;
        }
        sync_active_tab(&mut next);
        Ok(Transition::state_only(next))
    }

    pub fn initial_state(&self) -> ItemsState {
        ItemsState {
            list: ItemsListStatus::Idle,
            detail: ItemDetailStatus::Idle,
            active_list_effect_id: None,
            active_detail_effect_id: None,
            navigation: project_navigation(&initial_navigation()),
            tabs: initial_tab_workspace(),
            screen_entries: Vec::new(),
            transition_gallery_requested: None,
        }
    }

    fn next_effect_id(&self, prefix: &str) -> EffectId {
        let seq = self.next_effect_seq.fetch_add(1, Ordering::Relaxed);
        EffectId {
            value: format!("{prefix}-{seq}"),
        }
    }

    fn fetch_detail(
        &self,
        mut next: ItemsState,
        item_id: &str,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let effect_id = self.next_effect_id("fetch-item-detail");
        let path = format!("/items/{item_id}");
        let request = ApiRequest::new(effect_id.clone(), ApiMethod::Get, path)?
            .with_header("accept", "application/json")?;
        if let Ok(tab_id) = item_tab_id(item_id) {
            if let Some(tab) = next.tabs.tab(&tab_id)
                && !tab.outstanding_effects.contains(&effect_id)
            {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::TrackEffect {
                        tab_id: tab_id.clone(),
                        effect_id: effect_id.clone(),
                    },
                )?;
            }
            if let Some(index) = next.tabs.tabs.iter().position(|tab| tab.id == tab_id) {
                next.tabs.tabs[index].detail = ItemDetailStatus::Loading {
                    item_id: item_id.to_owned(),
                };
            }
        }
        sync_active_tab(&mut next);
        next.active_detail_effect_id = Some(effect_id.clone());
        Ok(Transition::new(
            next,
            vec![ItemsEffect::FetchDetail {
                effect_id,
                item_id: item_id.to_owned(),
                request,
            }],
        ))
    }

    fn apply_navigation_to_active_tab(
        &self,
        next: &mut ItemsState,
        event: NavigationEvent<ItemsRoute>,
    ) -> Result<(), ItemsError> {
        let active_id = next
            .tabs
            .active_tab
            .clone()
            .ok_or(RouterError::NoActiveTab)?;
        let index = next
            .tabs
            .tabs
            .iter()
            .position(|tab| tab.id == active_id)
            .ok_or_else(|| RouterError::UnknownTab {
                tab_id: active_id.value.clone(),
            })?;
        let prev_last_transition = latest_transition(
            &next.tabs.last_transition,
            &next.tabs.tabs[index].navigation.last_transition,
        );
        let mut next_seq = prev_last_transition
            .as_ref()
            .map_or(1, |t| t.sequence_id.saturating_add(1));
        let navigation = navigation_from_projection(&next.tabs.tabs[index].navigation)?;
        let reduction = aid_mvvm_router::reduce_navigation_command(
            &navigation,
            aid_mvvm_router::NavigationCommand {
                event,
                transition: None,
            },
            &aid_mvvm_router::NavigationTransitionDefaults::default(),
            &mut next_seq,
        )?;
        let effective = reduction.transition.or(prev_last_transition);
        next.tabs.tabs[index].navigation =
            super::routes::project_navigation_with_transition(&reduction.state, effective.clone());
        next.tabs.last_transition = effective;
        sync_active_tab(next);
        Ok(())
    }

    fn complete_previous_detail_effect(&self, next: &mut ItemsState) {
        if let Some(effect_id) = next.active_detail_effect_id.take()
            && let Ok(workspace) = apply_workspace_event_with_transition(
                &next.tabs,
                TabWorkspaceEvent::CompleteEffect { effect_id },
            )
        {
            next.tabs = workspace;
        }
    }

    fn clear_detail_effect_if_cancelled(&self, next: &mut ItemsState, cancelled: &[EffectId]) {
        if let Some(active_id) = &next.active_detail_effect_id
            && cancelled.contains(active_id)
        {
            next.active_detail_effect_id = None;
        }
    }

    fn title_for_item(&self, state: &ItemsState, item_id: &str) -> String {
        if let ItemsListStatus::Loaded { items } = &state.list
            && let Some(item) = items.iter().find(|item| item.id == item_id)
        {
            return item.title.clone();
        }
        item_id.to_owned()
    }

    fn restore_workspace(
        &self,
        mut next: ItemsState,
        json: &str,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let mut workspace: TabWorkspace<ItemsRoute> = TabWorkspace::from_json(json)?;
        let first_is_home = workspace
            .tabs
            .first()
            .is_some_and(|tab| tab.pinned && tab.id.value == super::tabs::HOME_TAB_ID);
        if !first_is_home {
            return Err(ItemsError::Router {
                source: RouterError::NoActiveTab,
            });
        }
        // Persisted JSON must not carry transient animation/effect state.
        // Clearing outstanding_effects here keeps the restore free of
        // transient state; the router's Restore handling via
        // apply_workspace_event_with_transition resolves this as
        // NavigationTransitionKind::Restore with NavigationTransition::None.
        for tab in &mut workspace.tabs {
            tab.outstanding_effects.clear();
        }
        next.tabs = apply_workspace_event_with_transition(
            &next.tabs,
            TabWorkspaceEvent::Restore { workspace },
        )?;
        sync_active_tab(&mut next);
        next.active_detail_effect_id = None;
        let mut effects: Vec<ItemsEffect> = Vec::new();
        let mut current = next;
        for tab in current.tabs.tabs.clone() {
            let detail_item_id = match &tab.navigation.current_route {
                ItemsRoute::Detail { item_id } => Some(item_id.clone()),
                _ => tab
                    .navigation
                    .active_stack
                    .first()
                    .and_then(|route| match route {
                        ItemsRoute::Detail { item_id } => Some(item_id.clone()),
                        _ => None,
                    }),
            };
            if let Some(item_id) = detail_item_id
                && !matches!(tab.detail, ItemDetailStatus::Loaded { .. })
            {
                let transition = self.fetch_detail(current, &item_id)?;
                effects.extend(transition.effects);
                current = transition.state;
            }
        }
        // Hierarchical restored tabs: active first, then others.
        let active_idx = current
            .tabs
            .active_tab
            .as_ref()
            .and_then(|id| current.tabs.tabs.iter().position(|t| &t.id == id));
        let mut order: Vec<usize> = Vec::new();
        if let Some(idx) = active_idx {
            order.push(idx);
        }
        for idx in 0..current.tabs.tabs.len() {
            if Some(idx) != active_idx {
                order.push(idx);
            }
        }
        for idx in order {
            let hierarchical: Vec<ItemsRoute> = current.tabs.tabs[idx]
                .navigation
                .active_stack
                .iter()
                .filter(|r| r.is_hierarchical())
                .cloned()
                .collect();
            if hierarchical.is_empty() {
                continue;
            }
            let high = Some(idx) == active_idx;
            let scheduled =
                self.schedule_reconstructed_stack(&mut current, idx, hierarchical, high)?;
            effects.extend(scheduled);
        }
        sync_active_tab(&mut current);
        Ok(Transition::new(current, effects))
    }
}

impl Reducer for ItemsReducer {
    type State = ItemsState;
    type Event = ItemsEvent;
    type Effect = ItemsEffect;
    type Error = ItemsError;

    fn reduce_with_cancellations(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<(Transition<Self::State, Self::Effect>, Vec<EffectId>), Self::Error> {
        let mut candidates: Vec<EffectId> = Vec::new();
        let push_unique = |candidates: &mut Vec<EffectId>, effect_id: &EffectId| {
            if !candidates.contains(effect_id) {
                candidates.push(effect_id.clone());
            }
        };
        match &event {
            ItemsEvent::CloseTab { tab_id } => {
                if let Some(tab) = state.tabs.tab(tab_id) {
                    for effect_id in &tab.outstanding_effects {
                        push_unique(&mut candidates, effect_id);
                    }
                }
            }
            ItemsEvent::CloseOtherTabs { tab_id } => {
                for tab in &state.tabs.tabs {
                    if &tab.id != tab_id && !tab.pinned {
                        for effect_id in &tab.outstanding_effects {
                            push_unique(&mut candidates, effect_id);
                        }
                    }
                }
            }
            ItemsEvent::RestoreTabs { .. } => {
                for tab in &state.tabs.tabs {
                    for effect_id in &tab.outstanding_effects {
                        push_unique(&mut candidates, effect_id);
                    }
                }
                if let Some(active_id) = &state.active_detail_effect_id {
                    push_unique(&mut candidates, active_id);
                }
            }
            ItemsEvent::ReplaceDeepLink { .. } => {
                if let Some(active) = state.tabs.active() {
                    for entry in &active.screen_entries {
                        if let Some(id) = &entry.active_effect_id {
                            push_unique(&mut candidates, id);
                        }
                    }
                }
            }
            ItemsEvent::Back => {
                if let Some(active) = state.tabs.active()
                    && let Some(top) = active.screen_entries.last()
                    && top.route == active.navigation.current_route
                    && let Some(id) = &top.active_effect_id
                {
                    push_unique(&mut candidates, id);
                }
            }
            ItemsEvent::Navigate { action } => {
                if matches!(
                    action,
                    super::routes::ItemsNavigationAction::Back
                        | super::routes::ItemsNavigationAction::Pop
                ) && let Some(active) = state.tabs.active()
                    && let Some(top) = active.screen_entries.last()
                    && top.route == active.navigation.current_route
                    && let Some(id) = &top.active_effect_id
                {
                    push_unique(&mut candidates, id);
                }
            }
            ItemsEvent::RetryScreen { screen_id } => {
                for tab in &state.tabs.tabs {
                    if let Some(entry) = tab
                        .screen_entries
                        .iter()
                        .find(|e| &e.screen_id == screen_id)
                        && let Some(id) = &entry.active_effect_id
                    {
                        push_unique(&mut candidates, id);
                    }
                }
            }
            _ => {}
        }
        let is_close = matches!(
            event,
            ItemsEvent::CloseTab { .. } | ItemsEvent::CloseOtherTabs { .. }
        );
        let transition = self.reduce(state, event.clone())?;
        let mut cancellations = candidates;
        if is_close {
            let removed_ids: Vec<TabId> = state
                .tabs
                .tabs
                .iter()
                .filter(|tab| transition.state.tabs.tab(&tab.id).is_none())
                .map(|tab| tab.id.clone())
                .collect();
            let mut removed_effects: Vec<EffectId> = Vec::new();
            for tab in &state.tabs.tabs {
                if removed_ids.contains(&tab.id) {
                    for effect_id in &tab.outstanding_effects {
                        if !removed_effects.contains(effect_id) {
                            removed_effects.push(effect_id.clone());
                        }
                    }
                }
            }
            cancellations.retain(|effect_id| removed_effects.contains(effect_id));
        }
        // Back/Pop only cancels when the stack actually shrank.
        if matches!(event, ItemsEvent::Back)
            || matches!(
                event,
                ItemsEvent::Navigate {
                    action: super::routes::ItemsNavigationAction::Back
                        | super::routes::ItemsNavigationAction::Pop
                }
            )
        {
            let shrank = state
                .tabs
                .active()
                .zip(transition.state.tabs.active())
                .is_some_and(|(before, after)| {
                    after.navigation.active_stack.len() < before.navigation.active_stack.len()
                });
            if !shrank {
                cancellations.clear();
            }
        }
        let emitted: Vec<EffectId> = transition
            .effects
            .iter()
            .map(|effect| effect.effect_id().clone())
            .collect();
        cancellations.retain(|effect_id| !emitted.contains(effect_id));
        Ok((transition, cancellations))
    }

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            ItemsEvent::LoadList => {
                let effect_id = self.next_effect_id("fetch-items-list");
                let path = format!("/items?limit={}", self.config.max_items);
                let request = ApiRequest::new(effect_id.clone(), ApiMethod::Get, path)?
                    .with_header("accept", "application/json")?;
                next.list = ItemsListStatus::Loading;
                next.active_list_effect_id = Some(effect_id.clone());
                Ok(Transition::new(
                    next,
                    vec![ItemsEffect::FetchList { effect_id, request }],
                ))
            }
            ItemsEvent::ListLoaded { mut items } => {
                items.truncate(self.config.max_items as usize);
                next.list = if items.is_empty() {
                    ItemsListStatus::Empty
                } else {
                    ItemsListStatus::Loaded { items }
                };
                next.active_list_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::ListLoadFailed { message } => {
                next.list = ItemsListStatus::Error { message };
                next.active_list_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenItem { item_id } => {
                if item_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                let tab_id = item_tab_id(&item_id)?;
                let title = self.title_for_item(&next, &item_id);
                if next.tabs.tab(&tab_id).is_some() {
                    next.tabs = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::Select {
                            tab_id: tab_id.clone(),
                        },
                    )?;
                } else {
                    next.tabs = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::Open {
                            tab_id: tab_id.clone(),
                            title,
                            root: ItemsRoute::Detail {
                                item_id: item_id.clone(),
                            },
                            placement: TabPlacement::End,
                        },
                    )?;
                }
                sync_active_tab(&mut next);
                self.fetch_detail(next, &item_id)
            }
            ItemsEvent::LoadDetail { item_id } => {
                if item_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                self.fetch_detail(next, &item_id)
            }
            ItemsEvent::DetailLoaded { item } => {
                let Some(index) = super::tabs::find_detail_tab_index(&next.tabs, &item.id) else {
                    return Ok(Transition::state_only(next));
                };
                let is_active = next.tabs.active_tab.as_ref() == Some(&next.tabs.tabs[index].id);
                next.tabs.tabs[index].detail = ItemDetailStatus::Loaded { item: item.clone() };
                if is_active {
                    next.detail = ItemDetailStatus::Loaded { item };
                }
                self.complete_previous_detail_effect(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::DetailLoadFailed { item_id, message } => {
                let Some(index) = super::tabs::find_detail_tab_index(&next.tabs, &item_id) else {
                    return Ok(Transition::state_only(next));
                };
                let is_active = next.tabs.active_tab.as_ref() == Some(&next.tabs.tabs[index].id);
                next.tabs.tabs[index].detail = ItemDetailStatus::Error {
                    item_id: item_id.clone(),
                    message: message.clone(),
                };
                if is_active {
                    next.detail = ItemDetailStatus::Error { item_id, message };
                }
                self.complete_previous_detail_effect(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::Navigate { action } => match action {
                ItemsNavigationAction::Back | ItemsNavigationAction::Pop => {
                    self.handle_back_or_pop(next, action_to_event(action))
                }
                action => {
                    self.apply_navigation_to_active_tab(&mut next, action_to_event(action))?;
                    Ok(Transition::state_only(next))
                }
            },
            ItemsEvent::Back => self.handle_back_or_pop(next, NavigationEvent::Back),
            ItemsEvent::OpenDeepLink { url } => self.open_deep_link(next, &url),
            ItemsEvent::ReplaceDeepLink { url } => {
                let stack = aid_mvvm_router::resolve_deep_link_stack::<ItemsRoute>(&url)?;
                let stack_routes = stack.routes.clone();
                let Some(destination) = stack_routes.last().cloned() else {
                    return Ok(Transition::state_only(next));
                };
                if !destination.is_hierarchical() {
                    return self.open_deep_link(next, &url);
                }
                let tab_index = self.active_tab_index(&next)?;
                let stale: Vec<EffectId> = next.tabs.tabs[tab_index]
                    .screen_entries
                    .iter()
                    .filter_map(|e| e.active_effect_id.clone())
                    .collect();
                for effect_id in stale {
                    if let Ok(ws) = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::CompleteEffect { effect_id },
                    ) {
                        next.tabs = ws;
                    }
                }
                let last_transition = next.tabs.tabs[tab_index].navigation.last_transition.clone();
                let nav_state = NavigationState::with_stack(NavigationStack::from_routes(
                    stack_routes.clone(),
                )?)?;
                next.tabs.tabs[tab_index].navigation =
                    super::routes::project_navigation_with_transition(&nav_state, last_transition);
                let effects =
                    self.schedule_reconstructed_stack(&mut next, tab_index, stack_routes, true)?;
                sync_active_tab(&mut next);
                Ok(Transition::new(next, effects))
            }
            ItemsEvent::SelectTab { tab_id } => {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::Select { tab_id },
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::CloseTab { tab_id } => {
                let cancelled: Vec<EffectId> = next
                    .tabs
                    .tab(&tab_id)
                    .map(|tab| tab.outstanding_effects.clone())
                    .unwrap_or_default();
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::Close { tab_id },
                )?;
                self.clear_detail_effect_if_cancelled(&mut next, &cancelled);
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::CloseOtherTabs { tab_id } => {
                let mut cancelled: Vec<EffectId> = Vec::new();
                for tab in &next.tabs.tabs {
                    if tab.id != tab_id && !tab.pinned {
                        for effect_id in &tab.outstanding_effects {
                            if !cancelled.contains(effect_id) {
                                cancelled.push(effect_id.clone());
                            }
                        }
                    }
                }
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::CloseOthers { tab_id },
                )?;
                self.clear_detail_effect_if_cancelled(&mut next, &cancelled);
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::RestoreTabs { json } => self.restore_workspace(next, &json),
            ItemsEvent::ReorderTab { tab_id, to_index } => {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::Reorder { tab_id, to_index },
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::SelectNextTab => {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::SelectNext,
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::SelectPreviousTab => {
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::SelectPrevious,
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenTransitionGallery => {
                next.transition_gallery_requested = Some(true);
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenCollections => self.push_hierarchical(next, ItemsRoute::Collections),
            ItemsEvent::OpenCollection { collection_id } => {
                if collection_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                self.push_hierarchical(next, ItemsRoute::CollectionItems { collection_id })
            }
            ItemsEvent::OpenCollectionItem {
                collection_id,
                item_id,
            } => {
                if collection_id.trim().is_empty() || item_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                self.push_hierarchical(
                    next,
                    ItemsRoute::CollectionItemDetail {
                        collection_id,
                        item_id,
                    },
                )
            }
            ItemsEvent::OpenCollectionItemDetail {
                collection_id,
                item_id,
                detail_id,
            } => {
                if collection_id.trim().is_empty()
                    || item_id.trim().is_empty()
                    || detail_id.trim().is_empty()
                {
                    return Err(ItemsError::EmptyItemId);
                }
                self.push_hierarchical(
                    next,
                    ItemsRoute::CollectionItemSubDetail {
                        collection_id,
                        item_id,
                        detail_id,
                    },
                )
            }
            ItemsEvent::ScreenLoaded { screen_id, content } => {
                self.handle_screen_result(next, screen_id, ScreenLoadStatus::Loaded { content })
            }
            ItemsEvent::ScreenEmpty { screen_id } => {
                self.handle_screen_result(next, screen_id, ScreenLoadStatus::Empty)
            }
            ItemsEvent::ScreenLoadFailed { screen_id, message } => {
                self.handle_screen_result(next, screen_id, ScreenLoadStatus::Error { message })
            }
            ItemsEvent::RetryScreen { screen_id } => {
                let Some((tab_idx, entry_idx)) =
                    next.tabs.tabs.iter().enumerate().find_map(|(ti, tab)| {
                        tab.screen_entries
                            .iter()
                            .position(|e| e.screen_id == screen_id)
                            .map(|ei| (ti, ei))
                    })
                else {
                    return Ok(Transition::state_only(next));
                };
                let tab_id = next.tabs.tabs[tab_idx].id.clone();
                if let Some(prev) = next.tabs.tabs[tab_idx].screen_entries[entry_idx]
                    .active_effect_id
                    .clone()
                    && let Ok(ws) = apply_workspace_event_with_transition(
                        &next.tabs,
                        TabWorkspaceEvent::CompleteEffect { effect_id: prev },
                    )
                {
                    next.tabs = ws;
                }
                let is_visible_top = next.tabs.active_tab.as_ref() == Some(&tab_id)
                    && next.tabs.tabs[tab_idx]
                        .screen_entries
                        .last()
                        .is_some_and(|e| e.screen_id == screen_id)
                    && next.tabs.tabs[tab_idx].screen_entries[entry_idx].route
                        == next.tabs.tabs[tab_idx].navigation.current_route;
                let route = next.tabs.tabs[tab_idx].screen_entries[entry_idx]
                    .route
                    .clone();
                let effect_id = self.load_screen_effect_id(&route, &screen_id);
                let request = self.load_screen_request(effect_id.clone(), &route)?;
                let schedule = EffectSchedule {
                    screen_id: Some(screen_id.clone()),
                    priority: if is_visible_top {
                        EffectPriority::High
                    } else {
                        EffectPriority::Background
                    },
                    prerequisite_effect_ids: Vec::new(),
                };
                next.tabs.tabs[tab_idx].screen_entries[entry_idx].status =
                    ScreenLoadStatus::Loading;
                next.tabs.tabs[tab_idx].screen_entries[entry_idx].active_effect_id =
                    Some(effect_id.clone());
                next.tabs.tabs[tab_idx].screen_entries[entry_idx].active_schedule =
                    Some(schedule.clone());
                next.tabs = apply_workspace_event_with_transition(
                    &next.tabs,
                    TabWorkspaceEvent::TrackEffect {
                        tab_id,
                        effect_id: effect_id.clone(),
                    },
                )?;
                sync_active_tab(&mut next);
                Ok(Transition::new(
                    next,
                    vec![ItemsEffect::LoadScreen {
                        effect_id,
                        screen_id,
                        route,
                        request,
                        schedule,
                    }],
                ))
            }
        }
    }
}

impl ResponseParser<ItemsEvent> for ItemsReducer {
    fn parse_response(&self, response: &ApiResponse) -> Result<ItemsEvent, CoreError> {
        if !response.is_success() {
            return Err(CoreError::ResponseParseFailed {
                message: format!("unexpected response status: {}", response.status),
            });
        }
        if response.effect_id.value.starts_with("load-screen-") {
            let rest = &response.effect_id.value["load-screen-".len()..];
            let Some(pos) = rest.find("-screen-") else {
                return Err(CoreError::ResponseParseFailed {
                    message: format!("unknown effect id: {}", response.effect_id.value),
                });
            };
            let kind = &rest[..pos];
            let after = &rest[pos + 1..]; // screen-<n>-<seq>
            let Some(last_dash) = after.rfind('-') else {
                return Err(CoreError::ResponseParseFailed {
                    message: format!("unknown effect id: {}", response.effect_id.value),
                });
            };
            let screen_id = aid_mvvm_core::ScreenId {
                value: after[..last_dash].to_owned(),
            };
            if !response.is_success() {
                return Ok(ItemsEvent::ScreenLoadFailed {
                    screen_id,
                    message: format!("HTTP {}", response.status),
                });
            }
            match kind {
                "collections" => {
                    let collections: Vec<CollectionSummary> = response.parse_json()?;
                    if collections.is_empty() {
                        Ok(ItemsEvent::ScreenEmpty { screen_id })
                    } else {
                        Ok(ItemsEvent::ScreenLoaded {
                            screen_id,
                            content: ScreenContent::Collections { collections },
                        })
                    }
                }
                "collection-items" => {
                    #[derive(Deserialize)]
                    struct Payload {
                        collection_id: String,
                        title: String,
                        items: Vec<super::state::ItemSummary>,
                    }
                    let payload: Payload = response.parse_json()?;
                    if payload.items.is_empty() {
                        Ok(ItemsEvent::ScreenEmpty { screen_id })
                    } else {
                        Ok(ItemsEvent::ScreenLoaded {
                            screen_id,
                            content: ScreenContent::CollectionItems {
                                collection_id: payload.collection_id,
                                title: payload.title,
                                items: payload.items,
                            },
                        })
                    }
                }
                "collection-item-detail" => {
                    #[derive(Deserialize)]
                    struct Payload {
                        collection_id: String,
                        item: ItemDetail,
                        sub_details: Vec<SubDetailSummary>,
                    }
                    let payload: Payload = response.parse_json()?;
                    Ok(ItemsEvent::ScreenLoaded {
                        screen_id,
                        content: ScreenContent::CollectionItemDetail {
                            collection_id: payload.collection_id,
                            item: payload.item,
                            sub_details: payload.sub_details,
                        },
                    })
                }
                "collection-item-subdetail" => {
                    #[derive(Deserialize)]
                    struct Payload {
                        collection_id: String,
                        item_id: String,
                        detail: SubDetail,
                    }
                    let payload: Payload = response.parse_json()?;
                    Ok(ItemsEvent::ScreenLoaded {
                        screen_id,
                        content: ScreenContent::CollectionItemSubDetail {
                            collection_id: payload.collection_id,
                            item_id: payload.item_id,
                            detail: payload.detail,
                        },
                    })
                }
                _ => Err(CoreError::ResponseParseFailed {
                    message: format!("unknown effect id: {}", response.effect_id.value),
                }),
            }
        } else if response.effect_id.value.starts_with("fetch-items-list-") {
            let items: Vec<super::state::ItemSummary> = response.parse_json()?;
            Ok(ItemsEvent::ListLoaded { items })
        } else if response.effect_id.value.starts_with("fetch-item-detail-") {
            let item: ItemDetail = response.parse_json()?;
            Ok(ItemsEvent::DetailLoaded { item })
        } else {
            Err(CoreError::ResponseParseFailed {
                message: format!("unknown effect id: {}", response.effect_id.value),
            })
        }
    }
}

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CoreError, EffectId, HasEffectId, Reducer, ResponseParser,
    Transition,
};
use aid_mvvm_router::{
    DeepLinkTabPolicy, NavigationEvent, RouterError, TabId, TabPlacement, TabWorkspace,
    TabWorkspaceEvent,
};

use super::effect::ItemsEffect;
use super::event::ItemsEvent;
use super::routes::{
    ItemsRoute, action_to_event, initial_navigation, navigation_from_projection,
    parse_items_deep_link, project_navigation,
};
use super::state::{ItemDetail, ItemDetailStatus, ItemsError, ItemsListStatus, ItemsState};
use super::tabs::{
    apply_workspace_event_with_transition, home_tab_id, initial_tab_workspace, item_tab_id,
    latest_transition, sync_active_tab,
};
use crate::config::SampleConfig;

#[derive(Debug, Clone)]
pub struct ItemsReducer {
    pub config: SampleConfig,
    next_effect_seq: Arc<AtomicU32>,
}

impl ItemsReducer {
    pub fn new(config: SampleConfig) -> Self {
        Self {
            config,
            next_effect_seq: Arc::new(AtomicU32::new(1)),
        }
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
            _ => {}
        }
        let is_close = matches!(
            event,
            ItemsEvent::CloseTab { .. } | ItemsEvent::CloseOtherTabs { .. }
        );
        let transition = self.reduce(state, event)?;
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
            ItemsEvent::Navigate { action } => {
                self.apply_navigation_to_active_tab(&mut next, action_to_event(action))?;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::Back => {
                self.apply_navigation_to_active_tab(&mut next, NavigationEvent::Back)?;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenDeepLink { url } => {
                let route = parse_items_deep_link(&url)?;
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
                    _ => Ok(Transition::state_only(next)),
                }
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
            ItemsEvent::OpenCollections
            | ItemsEvent::OpenCollection { .. }
            | ItemsEvent::OpenCollectionItem { .. }
            | ItemsEvent::OpenCollectionItemDetail { .. }
            | ItemsEvent::ScreenLoaded { .. }
            | ItemsEvent::ScreenEmpty { .. }
            | ItemsEvent::ScreenLoadFailed { .. }
            | ItemsEvent::RetryScreen { .. } => Ok(Transition::state_only(next)),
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
        if response.effect_id.value.starts_with("fetch-items-list-") {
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

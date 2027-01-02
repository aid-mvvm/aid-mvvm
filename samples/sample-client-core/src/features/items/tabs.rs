use aid_mvvm_core::EffectId;
use aid_mvvm_router::{
    DocumentTab, NavigationState, ResolvedNavigationTransition, TabId, TabWorkspace,
    TabWorkspaceCommand, TabWorkspaceEvent, reduce_tab_workspace_command,
};

use super::routes::{
    ItemsNavigationState, ItemsRoute, navigation_from_projection, project_navigation,
    project_navigation_with_transition,
};
use super::state::{ItemDetailStatus, ItemsError, ItemsState};

pub const HOME_TAB_ID: &str = "home";

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemsDocumentTab {
    pub id: TabId,
    pub title: String,
    pub pinned: bool,
    pub navigation: ItemsNavigationState,
    pub outstanding_effects: Vec<EffectId>,
    pub detail: ItemDetailStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screen_entries: Vec<super::state::ScreenEntryState>,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemsTabWorkspace {
    pub tabs: Vec<ItemsDocumentTab>,
    pub active_tab: Option<TabId>,
    #[serde(default)]
    pub last_transition: Option<ResolvedNavigationTransition>,
}

impl ItemsDocumentTab {
    pub fn new(id: TabId, title: String, navigation: ItemsNavigationState) -> Self {
        Self {
            id,
            title,
            pinned: false,
            navigation,
            outstanding_effects: Vec::new(),
            detail: ItemDetailStatus::Idle,
            screen_entries: Vec::new(),
        }
    }
}

impl ItemsTabWorkspace {
    pub fn empty() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
            last_transition: None,
        }
    }

    pub fn active(&self) -> Option<&ItemsDocumentTab> {
        let active_id = self.active_tab.as_ref()?;
        self.tabs.iter().find(|tab| tab.id == *active_id)
    }

    pub fn tab(&self, id: &TabId) -> Option<&ItemsDocumentTab> {
        self.tabs.iter().find(|tab| tab.id == *id)
    }
}

pub fn item_tab_id(item_id: &str) -> Result<TabId, ItemsError> {
    if item_id.trim().is_empty() {
        return Err(ItemsError::EmptyItemId);
    }
    let tab_id = TabId::new(format!("item:{item_id}"))?;
    if !tab_id.is_valid() {
        return Err(ItemsError::EmptyItemId);
    }
    Ok(tab_id)
}

pub fn home_tab_id() -> TabId {
    TabId {
        value: HOME_TAB_ID.to_owned(),
    }
}

pub fn initial_tab_workspace() -> ItemsTabWorkspace {
    let tab_id = home_tab_id();
    let navigation = project_navigation(&NavigationState::with_root(ItemsRoute::List));
    let mut tab = ItemsDocumentTab::new(tab_id.clone(), "Items".to_owned(), navigation);
    tab.pinned = true;
    ItemsTabWorkspace {
        tabs: vec![tab],
        active_tab: Some(tab_id),
        last_transition: None,
    }
}

pub fn detail_map(workspace: &ItemsTabWorkspace) -> Vec<(TabId, ItemDetailStatus)> {
    workspace
        .tabs
        .iter()
        .map(|tab| (tab.id.clone(), tab.detail.clone()))
        .collect()
}

pub fn to_router_workspace(
    workspace: &ItemsTabWorkspace,
) -> Result<TabWorkspace<ItemsRoute>, ItemsError> {
    let mut tabs = Vec::with_capacity(workspace.tabs.len());
    for tab in &workspace.tabs {
        let navigation = navigation_from_projection(&tab.navigation)?;
        tabs.push(DocumentTab {
            id: tab.id.clone(),
            title: tab.title.clone(),
            pinned: tab.pinned,
            navigation,
            outstanding_effects: tab.outstanding_effects.clone(),
        });
    }
    Ok(TabWorkspace {
        tabs,
        active_tab: workspace.active_tab.clone(),
    })
}

pub fn from_router_workspace(
    workspace: TabWorkspace<ItemsRoute>,
    previous: &ItemsTabWorkspace,
) -> ItemsTabWorkspace {
    let details = detail_map(previous);
    let tabs = workspace
        .tabs
        .into_iter()
        .map(|tab| {
            let detail = details
                .iter()
                .find(|(id, _)| *id == tab.id)
                .map(|(_, detail)| detail.clone())
                .unwrap_or(ItemDetailStatus::Idle);
            ItemsDocumentTab {
                id: tab.id.clone(),
                title: tab.title,
                pinned: tab.pinned,
                navigation: project_navigation_with_transition(
                    &tab.navigation,
                    previous
                        .tabs
                        .iter()
                        .find(|prev| prev.id == tab.id)
                        .and_then(|prev| prev.navigation.last_transition.clone()),
                ),
                outstanding_effects: tab.outstanding_effects,
                detail,
                screen_entries: previous
                    .tabs
                    .iter()
                    .find(|prev| prev.id == tab.id)
                    .map(|prev| prev.screen_entries.clone())
                    .unwrap_or_default(),
            }
        })
        .collect();
    ItemsTabWorkspace {
        tabs,
        active_tab: workspace.active_tab,
        last_transition: previous.last_transition.clone(),
    }
}

pub fn workspace_from_projection(
    workspace: TabWorkspace<ItemsRoute>,
    previous: &ItemsTabWorkspace,
) -> ItemsTabWorkspace {
    from_router_workspace(workspace, previous)
}

pub fn projection_from_workspace(
    workspace: &ItemsTabWorkspace,
) -> Result<TabWorkspace<ItemsRoute>, ItemsError> {
    to_router_workspace(workspace)
}

pub fn latest_transition(
    a: &Option<ResolvedNavigationTransition>,
    b: &Option<ResolvedNavigationTransition>,
) -> Option<ResolvedNavigationTransition> {
    match (a, b) {
        (Some(x), Some(y)) => {
            if x.sequence_id >= y.sequence_id {
                Some(x.clone())
            } else {
                Some(y.clone())
            }
        }
        (Some(x), None) => Some(x.clone()),
        (None, Some(y)) => Some(y.clone()),
        (None, None) => None,
    }
}

pub fn sync_active_navigation(state: &mut ItemsState) {
    if let Some(active) = state.tabs.active() {
        let latest = latest_transition(
            &state.tabs.last_transition,
            &active.navigation.last_transition,
        );
        state.navigation = active.navigation.clone();
        state.navigation.last_transition = latest;
    }
}

pub fn sync_active_detail(state: &mut ItemsState) {
    if let Some(active) = state.tabs.active() {
        state.detail = active.detail.clone();
    }
}

pub fn sync_active_screen_entries(state: &mut ItemsState) {
    if let Some(active) = state.tabs.active() {
        state.screen_entries = active.screen_entries.clone();
    } else {
        state.screen_entries = Vec::new();
    }
}

pub fn sync_active_tab(state: &mut ItemsState) {
    sync_active_navigation(state);
    sync_active_detail(state);
    sync_active_screen_entries(state);
}

pub fn hierarchy_tab_id(route: &ItemsRoute) -> Result<TabId, ItemsError> {
    let value = match route {
        ItemsRoute::Collections => "collections".to_owned(),
        ItemsRoute::CollectionItems { collection_id } => {
            format!("collections-{collection_id}")
        }
        ItemsRoute::CollectionItemDetail {
            collection_id,
            item_id,
        } => format!("collections-{collection_id}-{item_id}"),
        ItemsRoute::CollectionItemSubDetail {
            collection_id,
            item_id,
            detail_id,
        } => format!("collections-{collection_id}-{item_id}-{detail_id}"),
        _ => return Err(ItemsError::EmptyItemId),
    };
    Ok(TabId::new(value)?)
}

pub fn find_route_tab_index(workspace: &ItemsTabWorkspace, route: &ItemsRoute) -> Option<usize> {
    workspace
        .tabs
        .iter()
        .position(|tab| tab.navigation.current_route == *route)
}

pub fn title_for_route(route: &ItemsRoute) -> String {
    match route {
        ItemsRoute::Collections => "Collections".to_owned(),
        ItemsRoute::CollectionItems { collection_id } => collection_id.clone(),
        ItemsRoute::CollectionItemDetail { item_id, .. } => item_id.clone(),
        ItemsRoute::CollectionItemSubDetail { detail_id, .. } => detail_id.clone(),
        ItemsRoute::List => "Items".to_owned(),
        ItemsRoute::Detail { item_id } => item_id.clone(),
    }
}

pub fn apply_workspace_event(
    workspace: &ItemsTabWorkspace,
    event: TabWorkspaceEvent<ItemsRoute>,
) -> Result<ItemsTabWorkspace, ItemsError> {
    apply_workspace_event_with_transition(workspace, event)
}

pub fn apply_workspace_event_with_transition(
    workspace: &ItemsTabWorkspace,
    event: TabWorkspaceEvent<ItemsRoute>,
) -> Result<ItemsTabWorkspace, ItemsError> {
    let prev_last_transition = workspace.last_transition.clone();
    let mut next_seq = prev_last_transition
        .as_ref()
        .map_or(1, |t| t.sequence_id.saturating_add(1));
    let router_workspace = to_router_workspace(workspace)?;
    let reduction = reduce_tab_workspace_command(
        &router_workspace,
        TabWorkspaceCommand::new(event),
        &aid_mvvm_router::NavigationTransitionDefaults::default(),
        &mut next_seq,
    )?;
    let mut next = from_router_workspace(reduction.state, workspace);
    let effective = reduction.transition.or(prev_last_transition);
    next.last_transition = effective.clone();
    if let Some(active_id) = next.active_tab.clone()
        && let Some(tab) = next.tabs.iter_mut().find(|tab| tab.id == active_id)
    {
        tab.navigation.last_transition = effective;
    }
    Ok(next)
}

pub fn find_detail_tab_index(workspace: &ItemsTabWorkspace, item_id: &str) -> Option<usize> {
    let target = ItemsRoute::Detail {
        item_id: item_id.to_owned(),
    };
    workspace.tabs.iter().position(|tab| {
        tab.navigation.current_route == target
            || tab
                .navigation
                .active_stack
                .first()
                .is_some_and(|root| *root == target)
    })
}

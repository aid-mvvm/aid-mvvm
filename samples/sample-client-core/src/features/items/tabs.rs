use aid_mvvm_core::EffectId;
use aid_mvvm_router::{
    DocumentTab, NavigationState, TabId, TabWorkspace, TabWorkspaceEvent, reduce_tab_workspace,
};

use super::routes::{
    ItemsNavigationState, ItemsRoute, navigation_from_projection, project_navigation,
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
}

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemsTabWorkspace {
    pub tabs: Vec<ItemsDocumentTab>,
    pub active_tab: Option<TabId>,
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
        }
    }
}

impl ItemsTabWorkspace {
    pub fn empty() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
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
                id: tab.id,
                title: tab.title,
                pinned: tab.pinned,
                navigation: project_navigation(&tab.navigation),
                outstanding_effects: tab.outstanding_effects,
                detail,
            }
        })
        .collect();
    ItemsTabWorkspace {
        tabs,
        active_tab: workspace.active_tab,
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

pub fn sync_active_navigation(state: &mut ItemsState) {
    if let Some(active) = state.tabs.active() {
        state.navigation = active.navigation.clone();
    }
}

pub fn sync_active_detail(state: &mut ItemsState) {
    if let Some(active) = state.tabs.active() {
        state.detail = active.detail.clone();
    }
}

pub fn sync_active_tab(state: &mut ItemsState) {
    sync_active_navigation(state);
    sync_active_detail(state);
}

pub fn apply_workspace_event(
    workspace: &ItemsTabWorkspace,
    event: TabWorkspaceEvent<ItemsRoute>,
) -> Result<ItemsTabWorkspace, ItemsError> {
    let router_workspace = to_router_workspace(workspace)?;
    let (next, _effects) = reduce_tab_workspace(&router_workspace, event)?;
    Ok(from_router_workspace(next, workspace))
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

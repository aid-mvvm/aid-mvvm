use std::marker::PhantomData;

use aid_mvvm_core::{EffectId, HasEffectId, Reducer, Transition};
use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::event::NavigationEvent;
use crate::reducer::reduce_navigation;
use crate::route::SerializedRoute;
use crate::state::{
    ModalEntry, ModalPresentation, NavigationRoot, NavigationStack, NavigationState, TabId,
    TabStack,
};

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TabPlacement {
    End,
    AfterActive,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeepLinkTabPolicy {
    FocusExisting,
    OpenNew,
    ReplaceActive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub struct DocumentTab<R> {
    pub id: TabId,
    pub title: String,
    pub pinned: bool,
    pub navigation: NavigationState<R>,
    #[serde(default)]
    pub outstanding_effects: Vec<EffectId>,
}

impl<R> DocumentTab<R> {
    pub fn new(id: TabId, title: String, navigation: NavigationState<R>) -> Self {
        Self {
            id,
            title,
            pinned: false,
            navigation,
            outstanding_effects: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "R: serde::Serialize",
    deserialize = "R: serde::Deserialize<'de>"
))]
pub struct TabWorkspace<R> {
    pub tabs: Vec<DocumentTab<R>>,
    pub active_tab: Option<TabId>,
}

impl<R> TabWorkspace<R> {
    pub fn empty() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    pub fn with_pinned_home(tab_id: TabId, title: String, root: R) -> Self {
        let mut tab = DocumentTab::new(tab_id.clone(), title, NavigationState::with_root(root));
        tab.pinned = true;
        Self {
            tabs: vec![tab],
            active_tab: Some(tab_id),
        }
    }

    pub fn tabs(&self) -> &[DocumentTab<R>] {
        &self.tabs
    }

    pub fn active_tab(&self) -> Option<&TabId> {
        self.active_tab.as_ref()
    }

    pub fn active(&self) -> Option<&DocumentTab<R>> {
        let active_id = self.active_tab.as_ref()?;
        self.tabs.iter().find(|tab| tab.id == *active_id)
    }

    pub fn tab(&self, id: &TabId) -> Option<&DocumentTab<R>> {
        self.tabs.iter().find(|tab| tab.id == *id)
    }

    pub fn active_navigation(&self) -> Result<&NavigationState<R>, RouterError> {
        match self.active() {
            Some(tab) => Ok(&tab.navigation),
            None => Err(RouterError::NoActiveTab),
        }
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        let mut seen_ids: Vec<&str> = Vec::new();
        let mut pinned_count = 0usize;
        let mut seen_effects: Vec<&str> = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            if !tab.id.is_valid() {
                return Err(RouterError::EmptyTabId);
            }
            if seen_ids.contains(&tab.id.as_str()) {
                return Err(RouterError::DuplicateTabId {
                    tab_id: tab.id.value.clone(),
                });
            }
            seen_ids.push(tab.id.as_str());
            if tab.pinned {
                pinned_count += 1;
                if index != 0 {
                    return Err(RouterError::InvalidTabIndex {
                        index: index as u32,
                        tab_count: self.tabs.len() as u32,
                    });
                }
            }
            tab.navigation.validate()?;
            for effect_id in &tab.outstanding_effects {
                if effect_id.as_str().trim().is_empty() {
                    return Err(RouterError::EmptyEffectId);
                }
                if seen_effects.contains(&effect_id.as_str()) {
                    return Err(RouterError::DuplicateEffectId {
                        effect_id: effect_id.as_str().to_owned(),
                    });
                }
                seen_effects.push(effect_id.as_str());
            }
        }
        if pinned_count > 1 {
            return Err(RouterError::InvalidTabIndex {
                index: 1,
                tab_count: self.tabs.len() as u32,
            });
        }
        if self.tabs.is_empty() {
            if self.active_tab.is_some() {
                return Err(RouterError::NoActiveTab);
            }
        } else {
            match &self.active_tab {
                None => return Err(RouterError::NoActiveTab),
                Some(active_id) => {
                    if !active_id.is_valid() {
                        return Err(RouterError::EmptyTabId);
                    }
                    if !self.tabs.iter().any(|tab| tab.id == *active_id) {
                        return Err(RouterError::UnknownTab {
                            tab_id: active_id.value.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

impl<R: Serialize> TabWorkspace<R> {
    pub fn to_json(&self) -> Result<String, RouterError> {
        serde_json::to_string(self).map_err(|err| RouterError::TabWorkspaceJson {
            message: err.to_string(),
        })
    }
}

impl<R: serde::de::DeserializeOwned> TabWorkspace<R> {
    pub fn from_json(json: &str) -> Result<Self, RouterError> {
        let workspace: Self =
            serde_json::from_str(json).map_err(|err| RouterError::TabWorkspaceJson {
                message: err.to_string(),
            })?;
        workspace.validate()?;
        Ok(workspace)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub enum TabWorkspaceEvent<R> {
    Open {
        tab_id: TabId,
        title: String,
        root: R,
        placement: TabPlacement,
    },
    Select {
        tab_id: TabId,
    },
    Close {
        tab_id: TabId,
    },
    CloseOthers {
        tab_id: TabId,
    },
    Reorder {
        tab_id: TabId,
        to_index: u32,
    },
    SelectNext,
    SelectPrevious,
    Navigate {
        event: NavigationEvent<R>,
    },
    OpenDeepLink {
        tab_id: TabId,
        title: String,
        route: R,
        policy: DeepLinkTabPolicy,
        placement: TabPlacement,
    },
    OpenDeepLinkStack {
        tab_id: TabId,
        title: String,
        routes: Vec<R>,
        policy: DeepLinkTabPolicy,
        placement: TabPlacement,
    },
    TrackEffect {
        tab_id: TabId,
        effect_id: EffectId,
    },
    CompleteEffect {
        effect_id: EffectId,
    },
    Restore {
        workspace: TabWorkspace<R>,
    },
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TabWorkspaceEffect {
    Cancel { effect_id: EffectId },
}

impl HasEffectId for TabWorkspaceEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            TabWorkspaceEffect::Cancel { effect_id } => effect_id,
        }
    }
}

fn default_serialized_modal_presentation() -> ModalPresentation {
    ModalPresentation::Sheet
}

fn default_serialized_modals() -> Vec<SerializedModalEntry> {
    Vec::new()
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedNavigationStack {
    pub routes: Vec<SerializedRoute>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedTabStack {
    pub id: TabId,
    pub stack: SerializedNavigationStack,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedModalEntry {
    pub stack: SerializedNavigationStack,
    #[serde(default = "default_serialized_modal_presentation")]
    pub presentation: ModalPresentation,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SerializedNavigationRoot {
    Stack {
        stack: SerializedNavigationStack,
    },
    Tabs {
        active_tab: TabId,
        tabs: Vec<SerializedTabStack>,
    },
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedNavigationState {
    pub root: SerializedNavigationRoot,
    #[serde(default = "default_serialized_modals")]
    pub modals: Vec<SerializedModalEntry>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SerializedNavigationEvent {
    Push {
        route: SerializedRoute,
    },
    Back,
    Pop,
    PopToRoot,
    PopToDepth {
        depth: u32,
    },
    Replace {
        route: SerializedRoute,
    },
    Reset {
        root: SerializedRoute,
    },
    ReplaceStack {
        routes: Vec<SerializedRoute>,
    },
    PresentModal {
        route: SerializedRoute,
        #[serde(default = "default_serialized_modal_presentation")]
        presentation: ModalPresentation,
    },
    DismissModal,
    DismissAllModals,
    SwitchTab {
        tab_id: TabId,
    },
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedDocumentTab {
    pub id: TabId,
    pub title: String,
    pub pinned: bool,
    pub navigation: SerializedNavigationState,
    #[serde(default)]
    pub outstanding_effects: Vec<EffectId>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedTabWorkspace {
    pub tabs: Vec<SerializedDocumentTab>,
    pub active_tab: Option<TabId>,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SerializedTabWorkspaceEvent {
    Open {
        tab_id: TabId,
        title: String,
        root: SerializedRoute,
        placement: TabPlacement,
    },
    Select {
        tab_id: TabId,
    },
    Close {
        tab_id: TabId,
    },
    CloseOthers {
        tab_id: TabId,
    },
    Reorder {
        tab_id: TabId,
        to_index: u32,
    },
    SelectNext,
    SelectPrevious,
    Navigate {
        event: SerializedNavigationEvent,
    },
    OpenDeepLink {
        tab_id: TabId,
        title: String,
        route: SerializedRoute,
        policy: DeepLinkTabPolicy,
        placement: TabPlacement,
    },
    OpenDeepLinkStack {
        tab_id: TabId,
        title: String,
        routes: Vec<SerializedRoute>,
        policy: DeepLinkTabPolicy,
        placement: TabPlacement,
    },
    TrackEffect {
        tab_id: TabId,
        effect_id: EffectId,
    },
    CompleteEffect {
        effect_id: EffectId,
    },
    Restore {
        workspace: SerializedTabWorkspace,
    },
}

impl From<NavigationStack<SerializedRoute>> for SerializedNavigationStack {
    fn from(stack: NavigationStack<SerializedRoute>) -> Self {
        Self {
            routes: stack.routes,
        }
    }
}

impl From<SerializedNavigationStack> for NavigationStack<SerializedRoute> {
    fn from(stack: SerializedNavigationStack) -> Self {
        Self {
            routes: stack.routes,
        }
    }
}

impl From<TabStack<SerializedRoute>> for SerializedTabStack {
    fn from(tab: TabStack<SerializedRoute>) -> Self {
        Self {
            id: tab.id,
            stack: tab.stack.into(),
        }
    }
}

impl From<SerializedTabStack> for TabStack<SerializedRoute> {
    fn from(tab: SerializedTabStack) -> Self {
        Self {
            id: tab.id,
            stack: tab.stack.into(),
        }
    }
}

impl From<ModalEntry<SerializedRoute>> for SerializedModalEntry {
    fn from(modal: ModalEntry<SerializedRoute>) -> Self {
        Self {
            stack: modal.stack.into(),
            presentation: modal.presentation,
        }
    }
}

impl From<SerializedModalEntry> for ModalEntry<SerializedRoute> {
    fn from(modal: SerializedModalEntry) -> Self {
        Self {
            stack: modal.stack.into(),
            presentation: modal.presentation,
        }
    }
}

impl From<NavigationRoot<SerializedRoute>> for SerializedNavigationRoot {
    fn from(root: NavigationRoot<SerializedRoute>) -> Self {
        match root {
            NavigationRoot::Stack { stack } => Self::Stack {
                stack: stack.into(),
            },
            NavigationRoot::Tabs { active_tab, tabs } => Self::Tabs {
                active_tab,
                tabs: tabs.into_iter().map(Into::into).collect(),
            },
        }
    }
}

impl From<SerializedNavigationRoot> for NavigationRoot<SerializedRoute> {
    fn from(root: SerializedNavigationRoot) -> Self {
        match root {
            SerializedNavigationRoot::Stack { stack } => Self::Stack {
                stack: stack.into(),
            },
            SerializedNavigationRoot::Tabs { active_tab, tabs } => Self::Tabs {
                active_tab,
                tabs: tabs.into_iter().map(Into::into).collect(),
            },
        }
    }
}

impl From<NavigationState<SerializedRoute>> for SerializedNavigationState {
    fn from(state: NavigationState<SerializedRoute>) -> Self {
        Self {
            root: state.root.into(),
            modals: state.modals.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<SerializedNavigationState> for NavigationState<SerializedRoute> {
    fn from(state: SerializedNavigationState) -> Self {
        Self {
            root: state.root.into(),
            modals: state.modals.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<NavigationEvent<SerializedRoute>> for SerializedNavigationEvent {
    fn from(event: NavigationEvent<SerializedRoute>) -> Self {
        match event {
            NavigationEvent::Push { route } => Self::Push { route },
            NavigationEvent::Back => Self::Back,
            NavigationEvent::Pop => Self::Pop,
            NavigationEvent::PopToRoot => Self::PopToRoot,
            NavigationEvent::PopToDepth { depth } => Self::PopToDepth { depth },
            NavigationEvent::Replace { route } => Self::Replace { route },
            NavigationEvent::Reset { root } => Self::Reset { root },
            NavigationEvent::ReplaceStack { routes } => Self::ReplaceStack { routes },
            NavigationEvent::PresentModal {
                route,
                presentation,
            } => Self::PresentModal {
                route,
                presentation,
            },
            NavigationEvent::DismissModal => Self::DismissModal,
            NavigationEvent::DismissAllModals => Self::DismissAllModals,
            NavigationEvent::SwitchTab { tab_id } => Self::SwitchTab { tab_id },
        }
    }
}

impl From<SerializedNavigationEvent> for NavigationEvent<SerializedRoute> {
    fn from(event: SerializedNavigationEvent) -> Self {
        match event {
            SerializedNavigationEvent::Push { route } => Self::Push { route },
            SerializedNavigationEvent::Back => Self::Back,
            SerializedNavigationEvent::Pop => Self::Pop,
            SerializedNavigationEvent::PopToRoot => Self::PopToRoot,
            SerializedNavigationEvent::PopToDepth { depth } => Self::PopToDepth { depth },
            SerializedNavigationEvent::Replace { route } => Self::Replace { route },
            SerializedNavigationEvent::Reset { root } => Self::Reset { root },
            SerializedNavigationEvent::ReplaceStack { routes } => Self::ReplaceStack { routes },
            SerializedNavigationEvent::PresentModal {
                route,
                presentation,
            } => Self::PresentModal {
                route,
                presentation,
            },
            SerializedNavigationEvent::DismissModal => Self::DismissModal,
            SerializedNavigationEvent::DismissAllModals => Self::DismissAllModals,
            SerializedNavigationEvent::SwitchTab { tab_id } => Self::SwitchTab { tab_id },
        }
    }
}

impl From<DocumentTab<SerializedRoute>> for SerializedDocumentTab {
    fn from(tab: DocumentTab<SerializedRoute>) -> Self {
        Self {
            id: tab.id,
            title: tab.title,
            pinned: tab.pinned,
            navigation: tab.navigation.into(),
            outstanding_effects: tab.outstanding_effects,
        }
    }
}

impl From<SerializedDocumentTab> for DocumentTab<SerializedRoute> {
    fn from(tab: SerializedDocumentTab) -> Self {
        Self {
            id: tab.id,
            title: tab.title,
            pinned: tab.pinned,
            navigation: tab.navigation.into(),
            outstanding_effects: tab.outstanding_effects,
        }
    }
}

impl From<TabWorkspace<SerializedRoute>> for SerializedTabWorkspace {
    fn from(workspace: TabWorkspace<SerializedRoute>) -> Self {
        Self {
            tabs: workspace.tabs.into_iter().map(Into::into).collect(),
            active_tab: workspace.active_tab,
        }
    }
}

impl From<SerializedTabWorkspace> for TabWorkspace<SerializedRoute> {
    fn from(workspace: SerializedTabWorkspace) -> Self {
        Self {
            tabs: workspace.tabs.into_iter().map(Into::into).collect(),
            active_tab: workspace.active_tab,
        }
    }
}

impl From<TabWorkspaceEvent<SerializedRoute>> for SerializedTabWorkspaceEvent {
    fn from(event: TabWorkspaceEvent<SerializedRoute>) -> Self {
        match event {
            TabWorkspaceEvent::Open {
                tab_id,
                title,
                root,
                placement,
            } => Self::Open {
                tab_id,
                title,
                root,
                placement,
            },
            TabWorkspaceEvent::Select { tab_id } => Self::Select { tab_id },
            TabWorkspaceEvent::Close { tab_id } => Self::Close { tab_id },
            TabWorkspaceEvent::CloseOthers { tab_id } => Self::CloseOthers { tab_id },
            TabWorkspaceEvent::Reorder { tab_id, to_index } => Self::Reorder { tab_id, to_index },
            TabWorkspaceEvent::SelectNext => Self::SelectNext,
            TabWorkspaceEvent::SelectPrevious => Self::SelectPrevious,
            TabWorkspaceEvent::Navigate { event } => Self::Navigate {
                event: event.into(),
            },
            TabWorkspaceEvent::OpenDeepLink {
                tab_id,
                title,
                route,
                policy,
                placement,
            } => Self::OpenDeepLink {
                tab_id,
                title,
                route,
                policy,
                placement,
            },
            TabWorkspaceEvent::OpenDeepLinkStack {
                tab_id,
                title,
                routes,
                policy,
                placement,
            } => Self::OpenDeepLinkStack {
                tab_id,
                title,
                routes,
                policy,
                placement,
            },
            TabWorkspaceEvent::TrackEffect { tab_id, effect_id } => {
                Self::TrackEffect { tab_id, effect_id }
            }
            TabWorkspaceEvent::CompleteEffect { effect_id } => Self::CompleteEffect { effect_id },
            TabWorkspaceEvent::Restore { workspace } => Self::Restore {
                workspace: workspace.into(),
            },
        }
    }
}

impl From<SerializedTabWorkspaceEvent> for TabWorkspaceEvent<SerializedRoute> {
    fn from(event: SerializedTabWorkspaceEvent) -> Self {
        match event {
            SerializedTabWorkspaceEvent::Open {
                tab_id,
                title,
                root,
                placement,
            } => Self::Open {
                tab_id,
                title,
                root,
                placement,
            },
            SerializedTabWorkspaceEvent::Select { tab_id } => Self::Select { tab_id },
            SerializedTabWorkspaceEvent::Close { tab_id } => Self::Close { tab_id },
            SerializedTabWorkspaceEvent::CloseOthers { tab_id } => Self::CloseOthers { tab_id },
            SerializedTabWorkspaceEvent::Reorder { tab_id, to_index } => {
                Self::Reorder { tab_id, to_index }
            }
            SerializedTabWorkspaceEvent::SelectNext => Self::SelectNext,
            SerializedTabWorkspaceEvent::SelectPrevious => Self::SelectPrevious,
            SerializedTabWorkspaceEvent::Navigate { event } => Self::Navigate {
                event: event.into(),
            },
            SerializedTabWorkspaceEvent::OpenDeepLink {
                tab_id,
                title,
                route,
                policy,
                placement,
            } => Self::OpenDeepLink {
                tab_id,
                title,
                route,
                policy,
                placement,
            },
            SerializedTabWorkspaceEvent::OpenDeepLinkStack {
                tab_id,
                title,
                routes,
                policy,
                placement,
            } => Self::OpenDeepLinkStack {
                tab_id,
                title,
                routes,
                policy,
                placement,
            },
            SerializedTabWorkspaceEvent::TrackEffect { tab_id, effect_id } => {
                Self::TrackEffect { tab_id, effect_id }
            }
            SerializedTabWorkspaceEvent::CompleteEffect { effect_id } => {
                Self::CompleteEffect { effect_id }
            }
            SerializedTabWorkspaceEvent::Restore { workspace } => Self::Restore {
                workspace: workspace.into(),
            },
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedTabWorkspaceTransition {
    pub state: SerializedTabWorkspace,
    pub effects: Vec<TabWorkspaceEffect>,
}

#[cfg_attr(all(feature = "uniffi", not(target_arch = "wasm32")), uniffi::export)]
pub fn reduce_serialized_tab_workspace(
    state: SerializedTabWorkspace,
    event: SerializedTabWorkspaceEvent,
) -> Result<SerializedTabWorkspaceTransition, RouterError> {
    let generic_state: TabWorkspace<SerializedRoute> = state.into();
    let generic_event: TabWorkspaceEvent<SerializedRoute> = event.into();
    let (next, effects) = reduce_tab_workspace(&generic_state, generic_event)?;
    Ok(SerializedTabWorkspaceTransition {
        state: next.into(),
        effects,
    })
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[cfg_attr(
    all(feature = "wasm", target_arch = "wasm32"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn reduce_serialized_tab_workspace_json(
    state_json: &str,
    event_json: &str,
) -> Result<String, String> {
    let state: SerializedTabWorkspace =
        serde_json::from_str(state_json).map_err(|err| err.to_string())?;
    let event: SerializedTabWorkspaceEvent =
        serde_json::from_str(event_json).map_err(|err| err.to_string())?;
    let transition =
        reduce_serialized_tab_workspace(state, event).map_err(|err| err.to_string())?;
    serde_json::to_string(&transition).map_err(|err| err.to_string())
}

fn open_new_tab<R: Clone>(
    state: &mut TabWorkspace<R>,
    tab_id: TabId,
    title: String,
    root: R,
    placement: TabPlacement,
) -> Result<(), RouterError> {
    if !tab_id.is_valid() {
        return Err(RouterError::EmptyTabId);
    }
    if state.tabs.iter().any(|tab| tab.id == tab_id) {
        return Err(RouterError::DuplicateTabId {
            tab_id: tab_id.value.clone(),
        });
    }
    let tab = DocumentTab::new(tab_id.clone(), title, NavigationState::with_root(root));
    match placement {
        TabPlacement::End => {
            state.tabs.push(tab);
        }
        TabPlacement::AfterActive => {
            let insert_at = match &state.active_tab {
                Some(active_id) => state
                    .tabs
                    .iter()
                    .position(|tab| tab.id == *active_id)
                    .map(|index| index + 1)
                    .unwrap_or(state.tabs.len()),
                None => state.tabs.len(),
            };
            state.tabs.insert(insert_at, tab);
        }
    }
    state.active_tab = Some(tab_id);
    Ok(())
}

fn open_new_tab_with_navigation<R: Clone>(
    state: &mut TabWorkspace<R>,
    tab_id: TabId,
    title: String,
    navigation: NavigationState<R>,
    placement: TabPlacement,
) -> Result<(), RouterError> {
    if !tab_id.is_valid() {
        return Err(RouterError::EmptyTabId);
    }
    if state.tabs.iter().any(|tab| tab.id == tab_id) {
        return Err(RouterError::DuplicateTabId {
            tab_id: tab_id.value.clone(),
        });
    }
    let tab = DocumentTab {
        id: tab_id.clone(),
        title,
        pinned: false,
        navigation,
        outstanding_effects: Vec::new(),
    };
    match placement {
        TabPlacement::End => {
            state.tabs.push(tab);
        }
        TabPlacement::AfterActive => {
            let insert_at = match &state.active_tab {
                Some(active_id) => state
                    .tabs
                    .iter()
                    .position(|tab| tab.id == *active_id)
                    .map(|index| index + 1)
                    .unwrap_or(state.tabs.len()),
                None => state.tabs.len(),
            };
            state.tabs.insert(insert_at, tab);
        }
    }
    state.active_tab = Some(tab_id);
    Ok(())
}

fn find_tab_index<R>(state: &TabWorkspace<R>, tab_id: &TabId) -> Result<usize, RouterError> {
    state
        .tabs
        .iter()
        .position(|tab| tab.id == *tab_id)
        .ok_or_else(|| RouterError::UnknownTab {
            tab_id: tab_id.value.clone(),
        })
}

pub fn reduce_tab_workspace<R: Clone + PartialEq>(
    state: &TabWorkspace<R>,
    event: TabWorkspaceEvent<R>,
) -> Result<(TabWorkspace<R>, Vec<TabWorkspaceEffect>), RouterError> {
    state.validate()?;
    let mut next = state.clone();
    let mut effects: Vec<TabWorkspaceEffect> = Vec::new();
    match event {
        TabWorkspaceEvent::Open {
            tab_id,
            title,
            root,
            placement,
        } => {
            open_new_tab(&mut next, tab_id, title, root, placement)?;
        }
        TabWorkspaceEvent::Select { tab_id } => {
            find_tab_index(&next, &tab_id)?;
            next.active_tab = Some(tab_id);
        }
        TabWorkspaceEvent::Close { tab_id } => {
            let index = find_tab_index(&next, &tab_id)?;
            if next.tabs[index].pinned {
                return Err(RouterError::CannotClosePinnedTab);
            }
            let was_active = next.active_tab.as_ref() == Some(&tab_id);
            let closed = next.tabs.remove(index);
            for effect_id in &closed.outstanding_effects {
                effects.push(TabWorkspaceEffect::Cancel {
                    effect_id: effect_id.clone(),
                });
            }
            if was_active {
                if index < next.tabs.len() {
                    next.active_tab = Some(next.tabs[index].id.clone());
                } else if index > 0 {
                    next.active_tab = Some(next.tabs[index - 1].id.clone());
                } else {
                    next.active_tab = None;
                }
            }
        }
        TabWorkspaceEvent::CloseOthers { tab_id } => {
            find_tab_index(&next, &tab_id)?;
            let mut kept: Vec<DocumentTab<R>> = Vec::new();
            for tab in next.tabs.into_iter() {
                if tab.id == tab_id || tab.pinned {
                    kept.push(tab);
                } else {
                    for effect_id in &tab.outstanding_effects {
                        effects.push(TabWorkspaceEffect::Cancel {
                            effect_id: effect_id.clone(),
                        });
                    }
                }
            }
            next.tabs = kept;
            next.active_tab = Some(tab_id);
        }
        TabWorkspaceEvent::Reorder { tab_id, to_index } => {
            let from_index = find_tab_index(&next, &tab_id)?;
            if next.tabs[from_index].pinned {
                return Err(RouterError::CannotReorderPinnedTab);
            }
            if to_index as usize >= next.tabs.len() {
                return Err(RouterError::InvalidTabIndex {
                    index: to_index,
                    tab_count: next.tabs.len() as u32,
                });
            }
            if to_index == 0 && next.tabs.iter().any(|tab| tab.pinned) {
                return Err(RouterError::InvalidTabIndex {
                    index: to_index,
                    tab_count: next.tabs.len() as u32,
                });
            }
            let tab = next.tabs.remove(from_index);
            next.tabs.insert(to_index as usize, tab);
        }
        TabWorkspaceEvent::SelectNext => {
            if next.tabs.is_empty() {
                return Err(RouterError::NoActiveTab);
            }
            if next.tabs.len() > 1 {
                let current = match &next.active_tab {
                    Some(active_id) => next
                        .tabs
                        .iter()
                        .position(|tab| tab.id == *active_id)
                        .unwrap_or(0),
                    None => return Err(RouterError::NoActiveTab),
                };
                let next_index = (current + 1) % next.tabs.len();
                next.active_tab = Some(next.tabs[next_index].id.clone());
            }
        }
        TabWorkspaceEvent::SelectPrevious => {
            if next.tabs.is_empty() {
                return Err(RouterError::NoActiveTab);
            }
            if next.tabs.len() > 1 {
                let current = match &next.active_tab {
                    Some(active_id) => next
                        .tabs
                        .iter()
                        .position(|tab| tab.id == *active_id)
                        .unwrap_or(0),
                    None => return Err(RouterError::NoActiveTab),
                };
                let next_index = if current == 0 {
                    next.tabs.len() - 1
                } else {
                    current - 1
                };
                next.active_tab = Some(next.tabs[next_index].id.clone());
            }
        }
        TabWorkspaceEvent::Navigate { event } => {
            let active_id = match &next.active_tab {
                Some(id) => id.clone(),
                None => return Err(RouterError::NoActiveTab),
            };
            let index = find_tab_index(&next, &active_id)?;
            let navigation = reduce_navigation(&next.tabs[index].navigation, event)?;
            next.tabs[index].navigation = navigation;
        }
        TabWorkspaceEvent::OpenDeepLink {
            tab_id,
            title,
            route,
            policy,
            placement,
        } => {
            let mut focused = false;
            if policy == DeepLinkTabPolicy::FocusExisting {
                if let Some(active_id) = &next.active_tab
                    && let Some(active_tab) = next.tab(active_id)
                    && let Ok(active_route) = active_tab.navigation.active_route()
                    && *active_route == route
                {
                    focused = true;
                }
                if !focused {
                    for tab in &next.tabs {
                        if let Ok(active_route) = tab.navigation.active_route()
                            && *active_route == route
                        {
                            next.active_tab = Some(tab.id.clone());
                            focused = true;
                            break;
                        }
                    }
                }
            }
            if !focused {
                open_new_tab(&mut next, tab_id, title, route, placement)?;
            }
        }
        TabWorkspaceEvent::OpenDeepLinkStack {
            tab_id,
            title,
            routes,
            policy,
            placement,
        } => {
            if !tab_id.is_valid() {
                return Err(RouterError::EmptyTabId);
            }
            let stack = NavigationStack::from_routes(routes)?;
            let navigation = NavigationState::with_stack(stack)?;
            match policy {
                DeepLinkTabPolicy::FocusExisting => {
                    match next.tabs.iter().position(|tab| tab.id == tab_id) {
                        Some(_) => {
                            next.active_tab = Some(tab_id);
                        }
                        None => {
                            open_new_tab_with_navigation(
                                &mut next, tab_id, title, navigation, placement,
                            )?;
                        }
                    }
                }
                DeepLinkTabPolicy::OpenNew => {
                    open_new_tab_with_navigation(&mut next, tab_id, title, navigation, placement)?;
                }
                DeepLinkTabPolicy::ReplaceActive => match next.active_tab.clone() {
                    Some(active_id) => match next.tabs.iter().position(|tab| tab.id == active_id) {
                        Some(index) => {
                            let outstanding =
                                std::mem::take(&mut next.tabs[index].outstanding_effects);
                            for effect_id in outstanding {
                                effects.push(TabWorkspaceEffect::Cancel { effect_id });
                            }
                            next.tabs[index].navigation = navigation;
                            next.tabs[index].title = title;
                        }
                        None => {
                            open_new_tab_with_navigation(
                                &mut next, tab_id, title, navigation, placement,
                            )?;
                        }
                    },
                    None => {
                        open_new_tab_with_navigation(
                            &mut next, tab_id, title, navigation, placement,
                        )?;
                    }
                },
            }
        }
        TabWorkspaceEvent::TrackEffect { tab_id, effect_id } => {
            if effect_id.as_str().trim().is_empty() {
                return Err(RouterError::EmptyEffectId);
            }
            let index = find_tab_index(&next, &tab_id)?;
            if next
                .tabs
                .iter()
                .any(|tab| tab.outstanding_effects.contains(&effect_id))
            {
                return Err(RouterError::DuplicateEffectId {
                    effect_id: effect_id.as_str().to_owned(),
                });
            }
            next.tabs[index].outstanding_effects.push(effect_id);
        }
        TabWorkspaceEvent::CompleteEffect { effect_id } => {
            for tab in &mut next.tabs {
                if let Some(position) = tab
                    .outstanding_effects
                    .iter()
                    .position(|held| *held == effect_id)
                {
                    tab.outstanding_effects.remove(position);
                    break;
                }
            }
        }
        TabWorkspaceEvent::Restore { workspace } => {
            workspace.validate()?;
            next = workspace;
        }
    }
    Ok((next, effects))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabWorkspaceReducer<R> {
    _marker: PhantomData<fn() -> R>,
}

impl<R> TabWorkspaceReducer<R> {
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<R> Default for TabWorkspaceReducer<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: Clone + PartialEq> Reducer for TabWorkspaceReducer<R> {
    type State = TabWorkspace<R>;
    type Event = TabWorkspaceEvent<R>;
    type Effect = TabWorkspaceEffect;
    type Error = RouterError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let (next, effects) = reduce_tab_workspace(state, event)?;
        Ok(Transition::new(next, effects))
    }
}

use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::route::{Route, SerializedRoute};
use crate::transition::MAX_SHEET_DETENT_FRACTION_BPS;

pub(crate) fn default_modal_presentation() -> ModalPresentation {
    ModalPresentation::Sheet
}

fn default_modals<R>() -> Vec<ModalEntry<R>> {
    Vec::new()
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId {
    pub value: String,
}

impl TabId {
    pub fn new(value: impl Into<String>) -> Result<Self, RouterError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(RouterError::EmptyTabId);
        }
        Ok(Self { value })
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }

    pub fn is_valid(&self) -> bool {
        !self.value.trim().is_empty()
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SheetDetent {
    Medium,
    Large,
    Fraction { basis_points: u16 },
    FixedHeight { points: u32 },
}

impl SheetDetent {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::Medium | Self::Large => Ok(()),
            Self::Fraction { basis_points } => {
                if !(1..=MAX_SHEET_DETENT_FRACTION_BPS).contains(basis_points) {
                    return Err(RouterError::InvalidSheetDetent {
                        message: format!(
                            "basis_points {basis_points} must be in 1..={MAX_SHEET_DETENT_FRACTION_BPS}"
                        ),
                    });
                }
                Ok(())
            }
            Self::FixedHeight { points } => {
                if *points == 0 {
                    return Err(RouterError::InvalidSheetDetent {
                        message: "points must be greater than 0".to_owned(),
                    });
                }
                Ok(())
            }
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PopoverFallback {
    #[default]
    Sheet,
    FullScreen,
    Alert,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModalPresentation {
    #[default]
    Sheet,
    FullScreen,
    ConfiguredSheet {
        detents: Vec<SheetDetent>,
        interactive_dismiss: bool,
    },
    Popover {
        anchor_key: String,
        #[serde(default)]
        adaptive_fallback: PopoverFallback,
    },
    Alert,
}

impl ModalPresentation {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::Sheet | Self::FullScreen | Self::Alert => Ok(()),
            Self::ConfiguredSheet { detents, .. } => {
                if detents.is_empty() {
                    return Err(RouterError::EmptySheetDetents);
                }
                for detent in detents {
                    detent.validate()?;
                }
                Ok(())
            }
            Self::Popover { anchor_key, .. } => {
                if anchor_key.trim().is_empty() {
                    return Err(RouterError::EmptyPopoverAnchorKey);
                }
                Ok(())
            }
        }
    }

    pub fn configured_sheet(
        detents: Vec<SheetDetent>,
        interactive_dismiss: bool,
    ) -> Result<Self, RouterError> {
        let presentation = Self::ConfiguredSheet {
            detents,
            interactive_dismiss,
        };
        presentation.validate()?;
        Ok(presentation)
    }

    pub fn popover(
        anchor_key: String,
        adaptive_fallback: PopoverFallback,
    ) -> Result<Self, RouterError> {
        let presentation = Self::Popover {
            anchor_key,
            adaptive_fallback,
        };
        presentation.validate()?;
        Ok(presentation)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationStack<R> {
    pub routes: Vec<R>,
}

impl<R> NavigationStack<R> {
    pub fn new(root: R) -> Self {
        Self { routes: vec![root] }
    }

    pub fn from_routes(routes: Vec<R>) -> Result<Self, RouterError> {
        if routes.is_empty() {
            return Err(RouterError::EmptyStack);
        }
        Ok(Self { routes })
    }

    pub fn root(&self) -> Result<&R, RouterError> {
        self.routes.first().ok_or(RouterError::EmptyStack)
    }

    pub fn top(&self) -> Result<&R, RouterError> {
        self.routes.last().ok_or(RouterError::EmptyStack)
    }

    pub fn routes(&self) -> &[R] {
        &self.routes
    }

    pub fn depth(&self) -> usize {
        self.routes.len()
    }

    pub fn is_at_root(&self) -> bool {
        self.routes.len() <= 1
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        if self.routes.is_empty() {
            return Err(RouterError::EmptyStack);
        }
        Ok(())
    }

    pub(crate) fn push(&mut self, route: R) {
        self.routes.push(route);
    }

    pub(crate) fn pop(&mut self) -> Result<(), RouterError> {
        if self.routes.len() <= 1 {
            return Err(RouterError::CannotPopRoot);
        }
        match self.routes.pop() {
            Some(_) => Ok(()),
            None => Err(RouterError::CannotPopRoot),
        }
    }

    pub(crate) fn pop_to_root(&mut self) {
        if !self.routes.is_empty() {
            self.routes.truncate(1);
        }
    }

    pub(crate) fn pop_to_depth(&mut self, depth: u32) -> Result<(), RouterError> {
        if depth == 0 || depth as usize > self.routes.len() {
            return Err(RouterError::InvalidDepth {
                depth,
                current_depth: self.routes.len() as u32,
            });
        }
        self.routes.truncate(depth as usize);
        Ok(())
    }

    pub(crate) fn replace_top(&mut self, route: R) -> Result<(), RouterError> {
        match self.routes.last_mut() {
            Some(top) => {
                *top = route;
                Ok(())
            }
            None => Err(RouterError::EmptyStack),
        }
    }

    pub(crate) fn reset(&mut self, root: R) {
        self.routes = vec![root];
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabStack<R> {
    pub id: TabId,
    pub stack: NavigationStack<R>,
}

impl<R> TabStack<R> {
    pub fn new(id: TabId, stack: NavigationStack<R>) -> Self {
        Self { id, stack }
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        if !self.id.is_valid() {
            return Err(RouterError::EmptyTabId);
        }
        self.stack.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub struct ModalEntry<R> {
    pub stack: NavigationStack<R>,
    #[serde(default = "default_modal_presentation")]
    pub presentation: ModalPresentation,
}

impl<R> ModalEntry<R> {
    pub fn new(route: R, presentation: ModalPresentation) -> Self {
        Self {
            stack: NavigationStack::new(route),
            presentation,
        }
    }

    pub fn sheet(route: R) -> Self {
        Self {
            stack: NavigationStack::new(route),
            presentation: ModalPresentation::Sheet,
        }
    }

    pub fn full_screen(route: R) -> Self {
        Self {
            stack: NavigationStack::new(route),
            presentation: ModalPresentation::FullScreen,
        }
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        self.stack.validate()?;
        self.presentation.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationRoot<R> {
    Stack {
        stack: NavigationStack<R>,
    },
    Tabs {
        active_tab: TabId,
        tabs: Vec<TabStack<R>>,
    },
}

impl<R> NavigationRoot<R> {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::Stack { stack } => stack.validate(),
            Self::Tabs { active_tab, tabs } => {
                if tabs.is_empty() {
                    return Err(RouterError::EmptyTabs);
                }
                if !active_tab.is_valid() {
                    return Err(RouterError::EmptyTabId);
                }
                let mut seen: Vec<&str> = Vec::new();
                for tab in tabs {
                    if !tab.id.is_valid() {
                        return Err(RouterError::EmptyTabId);
                    }
                    if seen.contains(&tab.id.as_str()) {
                        return Err(RouterError::DuplicateTabId {
                            tab_id: tab.id.value.clone(),
                        });
                    }
                    seen.push(tab.id.as_str());
                    tab.stack.validate()?;
                }
                if !tabs.iter().any(|tab| tab.id == *active_tab) {
                    return Err(RouterError::UnknownTab {
                        tab_id: active_tab.value.clone(),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(deserialize = "R: serde::Deserialize<'de>"))]
pub struct NavigationState<R> {
    pub root: NavigationRoot<R>,
    #[serde(default = "default_modals")]
    pub modals: Vec<ModalEntry<R>>,
}

impl<R> NavigationState<R> {
    pub fn with_root(root: R) -> Self {
        Self {
            root: NavigationRoot::Stack {
                stack: NavigationStack::new(root),
            },
            modals: Vec::new(),
        }
    }

    pub fn with_stack(stack: NavigationStack<R>) -> Result<Self, RouterError> {
        stack.validate()?;
        Ok(Self {
            root: NavigationRoot::Stack { stack },
            modals: Vec::new(),
        })
    }

    pub fn with_tabs(tabs: Vec<(TabId, R)>, active_tab: TabId) -> Result<Self, RouterError> {
        if tabs.is_empty() {
            return Err(RouterError::EmptyTabs);
        }
        if !active_tab.is_valid() {
            return Err(RouterError::EmptyTabId);
        }
        let mut seen: Vec<String> = Vec::new();
        for (tab_id, _) in &tabs {
            if !tab_id.is_valid() {
                return Err(RouterError::EmptyTabId);
            }
            if seen.iter().any(|seen_id| seen_id == &tab_id.value) {
                return Err(RouterError::DuplicateTabId {
                    tab_id: tab_id.value.clone(),
                });
            }
            seen.push(tab_id.value.clone());
        }
        if !tabs.iter().any(|(tab_id, _)| *tab_id == active_tab) {
            return Err(RouterError::UnknownTab {
                tab_id: active_tab.value.clone(),
            });
        }
        let tab_stacks = tabs
            .into_iter()
            .map(|(id, root)| TabStack::new(id, NavigationStack::new(root)))
            .collect();
        Ok(Self {
            root: NavigationRoot::Tabs {
                active_tab,
                tabs: tab_stacks,
            },
            modals: Vec::new(),
        })
    }

    pub fn active_stack(&self) -> Result<&NavigationStack<R>, RouterError> {
        match &self.root {
            NavigationRoot::Stack { stack } => Ok(stack),
            NavigationRoot::Tabs { active_tab, tabs } => tabs
                .iter()
                .find(|tab| tab.id == *active_tab)
                .map(|tab| &tab.stack)
                .ok_or_else(|| RouterError::UnknownTab {
                    tab_id: active_tab.value.clone(),
                }),
        }
    }

    pub(crate) fn active_stack_mut(&mut self) -> Result<&mut NavigationStack<R>, RouterError> {
        match &mut self.root {
            NavigationRoot::Stack { stack } => Ok(stack),
            NavigationRoot::Tabs { active_tab, tabs } => {
                let active_tab_value = active_tab.value.clone();
                tabs.iter_mut()
                    .find(|tab| tab.id.value == active_tab_value)
                    .map(|tab| &mut tab.stack)
                    .ok_or(RouterError::UnknownTab {
                        tab_id: active_tab_value,
                    })
            }
        }
    }

    pub fn active_stack_top(&self) -> Result<&R, RouterError> {
        self.active_stack()?.top()
    }

    pub fn active_route(&self) -> Result<&R, RouterError> {
        match self.top_modal() {
            Some(modal) => modal.stack.top(),
            None => self.active_stack_top(),
        }
    }

    pub fn active_tab(&self) -> Option<&TabId> {
        match &self.root {
            NavigationRoot::Stack { .. } => None,
            NavigationRoot::Tabs { active_tab, .. } => Some(active_tab),
        }
    }

    pub fn tabs(&self) -> Option<&[TabStack<R>]> {
        match &self.root {
            NavigationRoot::Stack { .. } => None,
            NavigationRoot::Tabs { tabs, .. } => Some(tabs.as_slice()),
        }
    }

    pub fn modals(&self) -> &[ModalEntry<R>] {
        &self.modals
    }

    pub fn top_modal(&self) -> Option<&ModalEntry<R>> {
        self.modals.last()
    }

    pub fn validate(&self) -> Result<(), RouterError> {
        self.root.validate()?;
        for modal in &self.modals {
            modal.validate()?;
        }
        Ok(())
    }

    pub fn to_serialized(&self) -> NavigationState<SerializedRoute>
    where
        R: Route,
    {
        let root = match &self.root {
            NavigationRoot::Stack { stack } => NavigationRoot::Stack {
                stack: NavigationStack {
                    routes: stack
                        .routes
                        .iter()
                        .map(|route| route.to_serialized())
                        .collect(),
                },
            },
            NavigationRoot::Tabs { active_tab, tabs } => NavigationRoot::Tabs {
                active_tab: active_tab.clone(),
                tabs: tabs
                    .iter()
                    .map(|tab| TabStack {
                        id: tab.id.clone(),
                        stack: NavigationStack {
                            routes: tab
                                .stack
                                .routes
                                .iter()
                                .map(|route| route.to_serialized())
                                .collect(),
                        },
                    })
                    .collect(),
            },
        };
        NavigationState {
            root,
            modals: self
                .modals
                .iter()
                .map(|modal| ModalEntry {
                    stack: NavigationStack {
                        routes: modal
                            .stack
                            .routes
                            .iter()
                            .map(|route| route.to_serialized())
                            .collect(),
                    },
                    presentation: modal.presentation.clone(),
                })
                .collect(),
        }
    }
}

impl NavigationState<SerializedRoute> {
    pub fn to_typed<R: Route>(&self) -> Result<NavigationState<R>, RouterError> {
        self.validate()?;
        let root = match &self.root {
            NavigationRoot::Stack { stack } => {
                let mut routes = Vec::new();
                for serialized in &stack.routes {
                    serialized.validate()?;
                    routes.push(R::from_serialized(serialized)?);
                }
                NavigationRoot::Stack {
                    stack: NavigationStack::from_routes(routes)?,
                }
            }
            NavigationRoot::Tabs { active_tab, tabs } => {
                let mut tab_stacks = Vec::new();
                for tab in tabs {
                    let mut routes = Vec::new();
                    for serialized in &tab.stack.routes {
                        serialized.validate()?;
                        routes.push(R::from_serialized(serialized)?);
                    }
                    tab_stacks.push(TabStack {
                        id: tab.id.clone(),
                        stack: NavigationStack::from_routes(routes)?,
                    });
                }
                NavigationRoot::Tabs {
                    active_tab: active_tab.clone(),
                    tabs: tab_stacks,
                }
            }
        };
        let mut modals = Vec::new();
        for modal in &self.modals {
            if modal.stack.routes.is_empty() {
                return Err(RouterError::EmptyStack);
            }
            let mut routes = Vec::new();
            for serialized in &modal.stack.routes {
                serialized.validate()?;
                routes.push(R::from_serialized(serialized)?);
            }
            modals.push(ModalEntry {
                stack: NavigationStack::from_routes(routes)?,
                presentation: modal.presentation.clone(),
            });
        }
        let state: NavigationState<R> = NavigationState { root, modals };
        state.validate()?;
        Ok(state)
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppRoute {
    Home,
    Items,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppNavigationAction {
    Push(AppRoute),
    Pop,
    Back,
    PopToRoot,
    Reset(AppRoute),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
pub struct NavigationState {
    pub stack: Vec<AppRoute>,
}

impl NavigationState {
    pub fn new(root: AppRoute) -> Self {
        Self { stack: vec![root] }
    }
    pub fn current(&self) -> Option<&AppRoute> {
        self.stack.last()
    }
    pub fn apply(&mut self, action: AppNavigationAction) {
        match action {
            AppNavigationAction::Push(route) => self.stack.push(route),
            AppNavigationAction::Pop | AppNavigationAction::Back => {
                if self.stack.len() > 1 {
                    self.stack.pop();
                }
            }
            AppNavigationAction::PopToRoot => {
                if let Some(first) = self.stack.first().cloned() {
                    self.stack = vec![first];
                }
            }
            AppNavigationAction::Reset(route) => self.stack = vec![route],
        }
    }
}

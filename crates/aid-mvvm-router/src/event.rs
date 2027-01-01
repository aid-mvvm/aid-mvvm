use serde::{Deserialize, Serialize};

use crate::state::{ModalPresentation, TabId, default_modal_presentation};
use crate::transition::NavigationTransition;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationEvent<R> {
    /// Push a route onto the topmost modal stack if a modal is open, otherwise onto the active stack.
    Push { route: R },
    /// Go back: pop inside the top modal's stack if it is deeper than its root, otherwise dismiss the top modal; if no modal is open, pop the active stack.
    Back,
    /// Pop the top route of the topmost modal stack if a modal is open, otherwise of the active stack.
    Pop,
    /// Pop to the root of the topmost modal stack if a modal is open, otherwise of the active stack.
    PopToRoot,
    /// Truncate the topmost modal stack if a modal is open, otherwise the active stack, to exactly `depth` routes.
    PopToDepth { depth: u32 },
    /// Replace the top route of the topmost modal stack if a modal is open, otherwise of the active stack.
    Replace { route: R },
    /// Reset the underlying active stack to `root` and clear all modals; in tabbed navigation only the active tab is reset, leaving other tabs unchanged.
    Reset { root: R },
    /// Atomically replace the active stack with `routes` and clear all modals.
    ReplaceStack { routes: Vec<R> },
    /// Present a new modal whose stack is rooted at `route`.
    PresentModal {
        route: R,
        #[serde(default = "default_modal_presentation")]
        presentation: ModalPresentation,
    },
    /// Dismiss the topmost modal.
    DismissModal,
    /// Dismiss all open modals.
    DismissAllModals,
    /// Switch to `tab_id` and clear all open modals so the selected tab is visible.
    SwitchTab { tab_id: TabId },
}

impl<R> NavigationEvent<R> {
    pub fn with_transition(self, transition: NavigationTransition) -> NavigationCommand<R> {
        NavigationCommand::with_transition(self, transition)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationCommand<R> {
    pub event: NavigationEvent<R>,
    #[serde(default)]
    pub transition: Option<NavigationTransition>,
}

impl<R> NavigationCommand<R> {
    pub fn new(event: NavigationEvent<R>) -> Self {
        Self {
            event,
            transition: None,
        }
    }

    pub fn with_transition(event: NavigationEvent<R>, transition: NavigationTransition) -> Self {
        Self {
            event,
            transition: Some(transition),
        }
    }
}

impl<R> From<NavigationEvent<R>> for NavigationCommand<R> {
    fn from(event: NavigationEvent<R>) -> Self {
        Self::new(event)
    }
}

use serde::{Deserialize, Serialize};

use crate::state::{ModalPresentation, TabId};

fn default_modal_presentation() -> ModalPresentation {
    ModalPresentation::Sheet
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationEvent<R> {
    Push {
        route: R,
    },
    Back,
    Pop,
    PopToRoot,
    Replace {
        route: R,
    },
    Reset {
        root: R,
    },
    PresentModal {
        route: R,
        #[serde(default = "default_modal_presentation")]
        presentation: ModalPresentation,
    },
    DismissModal,
    DismissAllModals,
    SwitchTab {
        tab_id: TabId,
    },
}

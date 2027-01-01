use aid_mvvm_router::TabId;
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryEvent {
    OpenGallery,
    CloseGallery,
    Push { route: super::routes::GalleryRoute },
    Pop,
    Back,
    PopToRoot,
    SlideLeading,
    SlideTrailing,
    SlideUp,
    SlideDown,
    Fade,
    Scale,
    Sheet,
    FullScreen,
    Popover,
    Alert,
    DismissModal,
    DismissAllModals,
    SwitchTab { tab_id: TabId },
    OpenDocumentTab,
    CloseDocumentTab { tab_id: TabId },
    ReorderDocumentTab { tab_id: TabId, to_index: u32 },
    SelectDocumentTab { tab_id: TabId },
    Replace { route: super::routes::GalleryRoute },
    Reset { root: super::routes::GalleryRoute },
    ZoomWithSource,
    ZoomWithoutSource,
    DeepLink { url: String },
    Restore { json: String },
    CustomRegistered,
    CustomUnregistered,
    PerRouteOverride,
    PerCommandOverride,
    ReturnToMenu,
}

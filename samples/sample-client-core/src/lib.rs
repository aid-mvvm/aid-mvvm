#[cfg(not(target_arch = "wasm32"))]
uniffi::setup_scaffolding!();

pub mod api_example;
pub mod bindings;
pub mod config;
pub mod conformance;
pub mod demo_tour;
pub mod engine;
pub mod features;
pub mod items_conformance;
pub mod navigation;
pub mod reducer;
pub mod types;

pub use config::SampleConfig;
pub use engine::SampleClientCore;
pub use features::gallery::{
    GALLERY_HOME_TAB_ID, GalleryClientCore, GalleryDispatchOutcome, GalleryDocumentTab,
    GalleryEffect, GalleryError, GalleryEvent, GalleryLastAction, GalleryModalEntry,
    GalleryNavigationState, GalleryReducer, GalleryRoute, GallerySnapshot, GalleryState,
    GalleryTabWorkspace, gallery_home_tab_id,
    initial_tab_workspace as gallery_initial_tab_workspace,
};
pub use features::items::{
    CollectionSummary, HOME_TAB_ID, ItemDetail, ItemDetailStatus, ItemSummary, ItemsClientCore,
    ItemsDispatchOutcome, ItemsDocumentTab, ItemsEffect, ItemsError, ItemsEvent, ItemsListStatus,
    ItemsModalEntry, ItemsNavigationAction, ItemsNavigationState, ItemsReducer, ItemsRoute,
    ItemsSnapshot, ItemsState, ItemsTabWorkspace, ScreenContent, ScreenEntryState,
    ScreenLoadStatus, SubDetail, SubDetailSummary, bundled_hierarchy_response, detail_map,
    from_router_workspace, home_tab_id, initial_tab_workspace, item_tab_id,
    projection_from_workspace, sync_active_navigation, to_router_workspace,
    workspace_from_projection,
};
pub use reducer::SampleReducer;
pub use types::{
    AppDispatchOutcome, AppModalEntry, AppNavigationAction, AppNavigationState, AppSnapshot,
    CatalogItem, SampleEffect, SampleError, SampleEvent, SampleRoute, SampleState,
};

#[cfg(target_arch = "wasm32")]
pub use bindings::wasm_facade::{GalleryApp, ItemsApp, SampleApp};

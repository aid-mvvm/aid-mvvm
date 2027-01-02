use aid_mvvm_router::TabId;
use serde::{Deserialize, Serialize};

use super::routes::ItemsNavigationAction;
use super::state::{ItemDetail, ItemSummary};

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemsEvent {
    LoadList,
    ListLoaded {
        items: Vec<ItemSummary>,
    },
    ListLoadFailed {
        message: String,
    },
    OpenItem {
        item_id: String,
    },
    LoadDetail {
        item_id: String,
    },
    DetailLoaded {
        item: ItemDetail,
    },
    DetailLoadFailed {
        item_id: String,
        message: String,
    },
    Navigate {
        action: ItemsNavigationAction,
    },
    Back,
    OpenDeepLink {
        url: String,
    },
    ReplaceDeepLink {
        url: String,
    },
    SelectTab {
        tab_id: TabId,
    },
    CloseTab {
        tab_id: TabId,
    },
    CloseOtherTabs {
        tab_id: TabId,
    },
    ReorderTab {
        tab_id: TabId,
        to_index: u32,
    },
    SelectNextTab,
    SelectPreviousTab,
    RestoreTabs {
        json: String,
    },
    OpenTransitionGallery,
    OpenCollections,
    OpenCollection {
        collection_id: String,
    },
    OpenCollectionItem {
        collection_id: String,
        item_id: String,
    },
    OpenCollectionItemDetail {
        collection_id: String,
        item_id: String,
        detail_id: String,
    },
    ScreenLoaded {
        screen_id: aid_mvvm_core::ScreenId,
        content: super::state::ScreenContent,
    },
    ScreenEmpty {
        screen_id: aid_mvvm_core::ScreenId,
    },
    ScreenLoadFailed {
        screen_id: aid_mvvm_core::ScreenId,
        message: String,
    },
    RetryScreen {
        screen_id: aid_mvvm_core::ScreenId,
    },
}

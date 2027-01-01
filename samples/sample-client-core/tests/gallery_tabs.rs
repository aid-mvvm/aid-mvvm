#![allow(clippy::expect_used)]

use aid_mvvm_router::{NavigationTransitionKind, TabId, TransitionDirection};
use sample_client_core::{
    GalleryClientCore, GalleryEvent, GalleryRoute, GalleryState, SampleConfig,
};

fn config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn core() -> GalleryClientCore {
    GalleryClientCore::new(config()).expect("gallery core")
}

fn dispatch(core: &GalleryClientCore, event: GalleryEvent) -> GalleryState {
    core.dispatch(event).expect("dispatch").snapshot.state
}

fn tab_id(value: &str) -> TabId {
    TabId {
        value: value.to_owned(),
    }
}

fn transition(state: &GalleryState) -> &aid_mvvm_router::ResolvedNavigationTransition {
    state
        .navigation
        .last_transition
        .as_ref()
        .expect("last_transition")
}

#[test]
fn switch_tab_selects_home_tab() {
    let core = core();
    // Open a document tab first so switching away from it to the home tab
    // is a real tab change (the gallery starts with only the pinned home
    // tab, and selecting the already-active tab is rejected as a no-op).
    let opened = dispatch(&core, GalleryEvent::OpenDocumentTab);
    assert_eq!(opened.tabs.active_tab, Some(tab_id("gallery:doc:1")));
    assert_eq!(
        transition(&opened).kind,
        NavigationTransitionKind::DocumentTabOpen
    );
    assert_eq!(transition(&opened).direction, TransitionDirection::Forward);

    let state = dispatch(
        &core,
        GalleryEvent::SwitchTab {
            tab_id: tab_id("gallery:menu"),
        },
    );
    assert_eq!(state.tabs.active_tab, Some(tab_id("gallery:menu")));
    assert_eq!(
        transition(&state).kind,
        NavigationTransitionKind::DocumentTabSelect
    );
    assert_eq!(transition(&state).direction, TransitionDirection::Neutral);
}

#[test]
fn open_close_reorder_and_select_document_tabs() {
    let core = core();
    let opened = dispatch(&core, GalleryEvent::OpenDocumentTab);
    assert_eq!(opened.tabs.tabs.len(), 2);
    assert_eq!(opened.tabs.active_tab, Some(tab_id("gallery:doc:1")));
    assert_eq!(
        opened.tabs.tabs[1].navigation.current_route,
        GalleryRoute::DocumentTabsDemo
    );
    assert_eq!(
        transition(&opened).kind,
        NavigationTransitionKind::DocumentTabOpen
    );
    assert_eq!(transition(&opened).direction, TransitionDirection::Forward);

    let opened_second = dispatch(&core, GalleryEvent::OpenDocumentTab);
    assert_eq!(opened_second.tabs.tabs.len(), 3);
    assert_eq!(opened_second.tabs.active_tab, Some(tab_id("gallery:doc:2")));
    assert_eq!(
        transition(&opened_second).kind,
        NavigationTransitionKind::DocumentTabOpen
    );
    assert_eq!(
        transition(&opened_second).direction,
        TransitionDirection::Forward
    );

    // Reorder to a non-zero index: index 0 is the pinned home tab and is
    // rejected, so move the second document tab to index 1.
    let reordered = dispatch(
        &core,
        GalleryEvent::ReorderDocumentTab {
            tab_id: tab_id("gallery:doc:2"),
            to_index: 1,
        },
    );
    assert_eq!(
        reordered
            .tabs
            .tabs
            .iter()
            .map(|tab| tab.id.clone())
            .collect::<Vec<_>>(),
        vec![
            tab_id("gallery:menu"),
            tab_id("gallery:doc:2"),
            tab_id("gallery:doc:1"),
        ]
    );
    assert_eq!(
        transition(&reordered).kind,
        NavigationTransitionKind::DocumentTabReorder
    );
    assert_eq!(
        transition(&reordered).direction,
        TransitionDirection::Neutral
    );

    let selected = dispatch(
        &core,
        GalleryEvent::SelectDocumentTab {
            tab_id: tab_id("gallery:menu"),
        },
    );
    assert_eq!(selected.tabs.active_tab, Some(tab_id("gallery:menu")));
    assert_eq!(
        transition(&selected).kind,
        NavigationTransitionKind::DocumentTabSelect
    );
    assert_eq!(
        transition(&selected).direction,
        TransitionDirection::Neutral
    );

    // Closing an inactive document tab keeps the active (home) tab.
    let closed = dispatch(
        &core,
        GalleryEvent::CloseDocumentTab {
            tab_id: tab_id("gallery:doc:1"),
        },
    );
    assert_eq!(closed.tabs.tabs.len(), 2);
    assert_eq!(closed.tabs.active_tab, Some(tab_id("gallery:menu")));
    assert_eq!(
        closed
            .tabs
            .tabs
            .iter()
            .map(|tab| tab.id.clone())
            .collect::<Vec<_>>(),
        vec![tab_id("gallery:menu"), tab_id("gallery:doc:2")]
    );
    assert_eq!(
        transition(&closed).kind,
        NavigationTransitionKind::DocumentTabClose
    );
    assert_eq!(transition(&closed).direction, TransitionDirection::Reverse);
}

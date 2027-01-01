#![allow(clippy::expect_used)]

use sample_client_core::{ItemsClientCore, ItemsEvent, SampleConfig};

fn config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

#[test]
fn open_transition_gallery_sets_flag_and_leaves_navigation_and_tabs_unchanged() {
    let core = ItemsClientCore::new(config()).expect("items core");
    let before = core.snapshot().state;
    assert_eq!(before.transition_gallery_requested, None);

    let outcome = core
        .dispatch(ItemsEvent::OpenTransitionGallery)
        .expect("dispatch");
    let after = outcome.snapshot.state;
    assert_eq!(after.transition_gallery_requested, Some(true));
    assert_eq!(after.navigation, before.navigation);
    assert_eq!(after.tabs, before.tabs);
}

#[test]
fn existing_items_events_leave_transition_gallery_requested_unset() {
    let core = ItemsClientCore::new(config()).expect("items core");
    let loaded = core.dispatch(ItemsEvent::LoadList).expect("load list");
    assert_eq!(loaded.snapshot.state.transition_gallery_requested, None);

    let loaded = core
        .dispatch(ItemsEvent::ListLoaded { items: Vec::new() })
        .expect("list loaded");
    assert_eq!(loaded.snapshot.state.transition_gallery_requested, None);
}

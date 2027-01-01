use sample_client_core::SampleConfig;
use sample_client_core::features::gallery::{GalleryClientCore, GalleryEvent};

fn test_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.invalid".to_string(),
        environment: "test".to_string(),
        max_items: 100,
    }
}

#[test]
fn gallery_client_core_dispatches_events_and_reports_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    let core = GalleryClientCore::new(test_config())?;
    assert!(!core.snapshot().state.open);

    let opened = core.dispatch(GalleryEvent::OpenGallery)?;
    assert!(opened.snapshot.state.open);
    assert_eq!(
        opened.snapshot.state.last_action,
        Some(sample_client_core::features::gallery::GalleryLastAction::OpenGallery)
    );

    let closed = core.dispatch(GalleryEvent::CloseGallery)?;
    assert!(!closed.snapshot.state.open);
    assert_eq!(
        closed.snapshot.state.last_action,
        Some(sample_client_core::features::gallery::GalleryLastAction::CloseGallery)
    );

    assert_eq!(core.navigation_state(), closed.snapshot.state.navigation);
    // `close()` cancels outstanding effects; whether it returns any depends
    // on the current state, so do not assert on its contents or on the
    // closed flag here.
    let _ = core.close();
    Ok(())
}

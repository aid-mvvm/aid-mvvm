#![allow(clippy::expect_used)]

use aid_mvvm_router::{
    ModalPresentation, NavigationTransition, NavigationTransitionKind, PopoverFallback,
    SheetDetent, SlideDirection, TransitionDirection,
};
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

fn transition(state: &GalleryState) -> &aid_mvvm_router::ResolvedNavigationTransition {
    state
        .navigation
        .last_transition
        .as_ref()
        .expect("last_transition")
}

fn assert_push(state: &GalleryState, direction: TransitionDirection) {
    assert_eq!(transition(state).kind, NavigationTransitionKind::Push);
    assert_eq!(transition(state).direction, direction);
}

#[test]
fn slide_directions() {
    let core = core();
    for (event, direction) in [
        (GalleryEvent::SlideLeading, SlideDirection::Leading),
        (GalleryEvent::SlideTrailing, SlideDirection::Trailing),
        (GalleryEvent::SlideUp, SlideDirection::Up),
        (GalleryEvent::SlideDown, SlideDirection::Down),
    ] {
        let state = dispatch(&core, event);
        assert_push(&state, TransitionDirection::Forward);
        assert!(matches!(
            transition(&state).transition,
            NavigationTransition::Slide { direction: d, .. } if d == direction
        ));
        assert!(matches!(
            state.navigation.current_route,
            GalleryRoute::SlideDemo { direction: d } if d == direction
        ));
    }
}

#[test]
fn fade_and_scale() {
    let core = core();
    let faded = dispatch(&core, GalleryEvent::Fade);
    assert_eq!(faded.navigation.current_route, GalleryRoute::FadeDemo);
    assert_push(&faded, TransitionDirection::Forward);
    assert!(matches!(
        transition(&faded).transition,
        NavigationTransition::Fade { .. }
    ));

    let scaled = dispatch(&core, GalleryEvent::Scale);
    assert_eq!(scaled.navigation.current_route, GalleryRoute::ScaleDemo);
    assert_push(&scaled, TransitionDirection::Forward);
    assert!(matches!(
        transition(&scaled).transition,
        NavigationTransition::Scale { .. }
    ));
}

#[test]
fn zoom_with_and_without_source() {
    let core = core();
    let with_source = dispatch(&core, GalleryEvent::ZoomWithSource);
    assert_eq!(
        with_source.navigation.current_route,
        GalleryRoute::ZoomDemo { with_source: true }
    );
    assert_push(&with_source, TransitionDirection::Forward);
    assert!(matches!(
        &transition(&with_source).transition,
        NavigationTransition::Zoom { element_key, .. } if element_key.as_str() == "hero"
    ));

    let without_source = dispatch(&core, GalleryEvent::ZoomWithoutSource);
    assert_eq!(
        without_source.navigation.current_route,
        GalleryRoute::ZoomDemo { with_source: false }
    );
    assert_push(&without_source, TransitionDirection::Forward);
    assert!(matches!(
        &transition(&without_source).transition,
        NavigationTransition::Zoom { element_key, .. } if element_key.as_str() == "missing-hero"
    ));
}

#[test]
fn custom_registered_and_unregistered() {
    let core = core();
    let registered = dispatch(&core, GalleryEvent::CustomRegistered);
    assert_eq!(registered.custom_registered, Some(true));
    assert_eq!(
        registered.navigation.current_route,
        GalleryRoute::CustomDemo { registered: true }
    );
    assert_push(&registered, TransitionDirection::Forward);
    assert!(matches!(
        &transition(&registered).transition,
        NavigationTransition::Custom { name, .. } if name.as_str() == "hero_zoom"
    ));

    let unregistered = dispatch(&core, GalleryEvent::CustomUnregistered);
    assert_eq!(unregistered.custom_registered, Some(false));
    assert_eq!(
        unregistered.navigation.current_route,
        GalleryRoute::CustomDemo { registered: false }
    );
    assert_push(&unregistered, TransitionDirection::Forward);
    assert!(matches!(
        &transition(&unregistered).transition,
        NavigationTransition::Custom { name, .. } if name.as_str() == "hero_zoom"
    ));
}

#[test]
fn modal_presentations_and_dismissal() {
    let core = core();
    let sheet = dispatch(&core, GalleryEvent::Sheet);
    assert_eq!(sheet.navigation.modals.len(), 1);
    assert_eq!(
        sheet.navigation.modals[0].stack,
        vec![GalleryRoute::SheetDemo]
    );
    assert_eq!(
        sheet.navigation.modals[0].presentation,
        ModalPresentation::ConfiguredSheet {
            detents: vec![SheetDetent::Medium, SheetDetent::Large],
            interactive_dismiss: true,
        }
    );
    assert_eq!(
        transition(&sheet).kind,
        NavigationTransitionKind::PresentModal
    );
    assert_eq!(transition(&sheet).direction, TransitionDirection::Forward);

    let full_screen = dispatch(&core, GalleryEvent::FullScreen);
    assert_eq!(
        full_screen
            .navigation
            .modals
            .last()
            .expect("modal")
            .presentation,
        ModalPresentation::FullScreen
    );

    let popover = dispatch(&core, GalleryEvent::Popover);
    assert_eq!(
        popover
            .navigation
            .modals
            .last()
            .expect("modal")
            .presentation,
        ModalPresentation::Popover {
            anchor_key: "gallery-anchor".to_owned(),
            adaptive_fallback: PopoverFallback::Sheet,
        }
    );

    let alert = dispatch(&core, GalleryEvent::Alert);
    assert_eq!(
        alert.navigation.modals.last().expect("modal").presentation,
        ModalPresentation::Alert
    );
    assert_eq!(alert.navigation.modals.len(), 4);

    let dismissed = dispatch(&core, GalleryEvent::DismissModal);
    assert_eq!(dismissed.navigation.modals.len(), 3);
    assert_eq!(
        transition(&dismissed).kind,
        NavigationTransitionKind::DismissModal
    );
    assert_eq!(
        transition(&dismissed).direction,
        TransitionDirection::Reverse
    );

    let all_dismissed = dispatch(&core, GalleryEvent::DismissAllModals);
    assert!(all_dismissed.navigation.modals.is_empty());
    assert_eq!(
        transition(&all_dismissed).kind,
        NavigationTransitionKind::DismissAllModals
    );
    assert_eq!(
        transition(&all_dismissed).direction,
        TransitionDirection::Reverse
    );
}

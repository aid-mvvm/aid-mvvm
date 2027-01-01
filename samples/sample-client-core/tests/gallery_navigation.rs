#![allow(clippy::expect_used)]

use aid_mvvm_router::{NavigationTransitionKind, TransitionDirection};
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

fn assert_transition(
    state: &GalleryState,
    kind: NavigationTransitionKind,
    direction: TransitionDirection,
) {
    let t = transition(state);
    assert_eq!(t.kind, kind, "transition kind");
    assert_eq!(t.direction, direction, "transition direction");
}

#[test]
fn open_and_close_gallery_reset_to_menu() {
    let core = core();
    // The gallery starts on the menu, so resetting to the menu is a no-op:
    // per docs/transitions.md, no-op events emit no new transition and do
    // not advance the sequence id, so `last_transition` stays `None`.
    let opened = dispatch(&core, GalleryEvent::OpenGallery);
    assert!(opened.open);
    assert_eq!(opened.navigation.current_route, GalleryRoute::Menu);
    assert_eq!(opened.navigation.active_stack, vec![GalleryRoute::Menu]);
    assert_eq!(opened.navigation.last_transition, None);

    let closed = dispatch(&core, GalleryEvent::CloseGallery);
    assert!(!closed.open);
    assert_eq!(closed.navigation.current_route, GalleryRoute::Menu);
    assert_eq!(closed.navigation.active_stack, vec![GalleryRoute::Menu]);
    assert_eq!(closed.navigation.last_transition, None);
}

#[test]
fn push_pop_back_and_pop_to_root() {
    let core = core();
    let pushed = dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::Detail {
                id: "detail-1".to_owned(),
            },
        },
    );
    assert_eq!(
        pushed.navigation.current_route,
        GalleryRoute::Detail {
            id: "detail-1".to_owned()
        }
    );
    assert_transition(
        &pushed,
        NavigationTransitionKind::Push,
        TransitionDirection::Forward,
    );
    // Detail's route default is a leading slide.
    assert!(matches!(
        transition(&pushed).transition,
        aid_mvvm_router::NavigationTransition::Slide {
            direction: aid_mvvm_router::SlideDirection::Leading,
            ..
        }
    ));

    let popped = dispatch(&core, GalleryEvent::Pop);
    assert_eq!(popped.navigation.current_route, GalleryRoute::Menu);
    assert_transition(
        &popped,
        NavigationTransitionKind::Pop,
        TransitionDirection::Reverse,
    );
    assert!(matches!(
        transition(&popped).transition,
        aid_mvvm_router::NavigationTransition::Slide {
            direction: aid_mvvm_router::SlideDirection::Trailing,
            ..
        }
    ));

    let pushed = dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::Detail {
                id: "detail-2".to_owned(),
            },
        },
    );
    assert_eq!(pushed.navigation.active_stack.len(), 2);
    let back = dispatch(&core, GalleryEvent::Back);
    assert_eq!(back.navigation.current_route, GalleryRoute::Menu);
    assert_transition(
        &back,
        NavigationTransitionKind::Pop,
        TransitionDirection::Reverse,
    );

    dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::FadeDemo,
        },
    );
    dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::ScaleDemo,
        },
    );
    let root = dispatch(&core, GalleryEvent::PopToRoot);
    assert_eq!(root.navigation.active_stack, vec![GalleryRoute::Menu]);
    assert_transition(
        &root,
        NavigationTransitionKind::PopToRoot,
        TransitionDirection::Reverse,
    );
}

#[test]
fn replace_reset_and_return_to_menu() {
    let core = core();
    dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::FadeDemo,
        },
    );
    let replaced = dispatch(
        &core,
        GalleryEvent::Replace {
            route: GalleryRoute::TabsDemo,
        },
    );
    assert_eq!(replaced.navigation.current_route, GalleryRoute::TabsDemo);
    assert_eq!(
        replaced.navigation.active_stack,
        vec![GalleryRoute::Menu, GalleryRoute::TabsDemo]
    );
    assert_transition(
        &replaced,
        NavigationTransitionKind::Replace,
        TransitionDirection::Neutral,
    );

    let reset = dispatch(
        &core,
        GalleryEvent::Reset {
            root: GalleryRoute::Menu,
        },
    );
    assert_eq!(reset.navigation.active_stack, vec![GalleryRoute::Menu]);
    assert_transition(
        &reset,
        NavigationTransitionKind::Reset,
        TransitionDirection::Neutral,
    );

    dispatch(
        &core,
        GalleryEvent::Push {
            route: GalleryRoute::ScaleDemo,
        },
    );
    let returned = dispatch(&core, GalleryEvent::ReturnToMenu);
    assert_eq!(returned.navigation.active_stack, vec![GalleryRoute::Menu]);
    assert_transition(
        &returned,
        NavigationTransitionKind::Reset,
        TransitionDirection::Neutral,
    );
}

#[test]
fn deep_link_and_restore() {
    let core = core();
    let linked = dispatch(
        &core,
        GalleryEvent::DeepLink {
            url: "/gallery/detail?id=deep-1".to_owned(),
        },
    );
    assert_eq!(
        linked.navigation.current_route,
        GalleryRoute::Detail {
            id: "deep-1".to_owned()
        }
    );
    assert_transition(
        &linked,
        NavigationTransitionKind::DeepLink,
        TransitionDirection::Neutral,
    );
    assert_eq!(
        serde_json::to_value(&transition(&linked).transition).expect("json"),
        serde_json::json!({"kind": "none"})
    );

    let json = serde_json::to_string(&core.navigation_state()).expect("serialize navigation");
    let restored = dispatch(&core, GalleryEvent::Restore { json });
    assert_transition(
        &restored,
        NavigationTransitionKind::Restore,
        TransitionDirection::Neutral,
    );
    assert_eq!(
        serde_json::to_value(&transition(&restored).transition).expect("json"),
        serde_json::json!({"kind": "none"})
    );
}

#[test]
fn per_route_override_uses_route_default_and_per_command_override_wins() {
    let core = core();
    // FadeDemo's route default is fade; no per-command override is given.
    let per_route = dispatch(&core, GalleryEvent::PerRouteOverride);
    assert_eq!(per_route.navigation.current_route, GalleryRoute::FadeDemo);
    assert_transition(
        &per_route,
        NavigationTransitionKind::Push,
        TransitionDirection::Forward,
    );
    assert!(matches!(
        transition(&per_route).transition,
        aid_mvvm_router::NavigationTransition::Fade { .. }
    ));

    // Detail's route default is a leading slide, but the per-command
    // override (fade) must win.
    let per_command = dispatch(&core, GalleryEvent::PerCommandOverride);
    assert_eq!(
        per_command.navigation.current_route,
        GalleryRoute::Detail {
            id: "override".to_owned()
        }
    );
    assert_transition(
        &per_command,
        NavigationTransitionKind::Push,
        TransitionDirection::Forward,
    );
    assert!(matches!(
        transition(&per_command).transition,
        aid_mvvm_router::NavigationTransition::Fade { .. }
    ));
}

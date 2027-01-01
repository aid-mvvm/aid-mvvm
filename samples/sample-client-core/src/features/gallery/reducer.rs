use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use aid_mvvm_core::{Reducer, Transition};
use aid_mvvm_router::{
    BuiltInTransition, DocumentTab, ModalEntry, ModalPresentation, NavigationCommand,
    NavigationEvent, NavigationState, NavigationTransition, NavigationTransitionDefaults,
    NavigationTransitionKind, PopoverFallback, ResolvedNavigationTransition, Route, RouterError,
    SheetDetent, SlideDirection, TabId, TabPlacement, TabWorkspace, TabWorkspaceCommand,
    TabWorkspaceEvent, TransitionDirection, TransitionTiming, reduce_navigation_command,
    reduce_tab_workspace_command,
};

use super::effect::GalleryEffect;
use super::event::GalleryEvent;
use super::routes::GalleryRoute;
use super::state::{
    GalleryDocumentTab, GalleryError, GalleryLastAction, GalleryModalEntry, GalleryNavigationState,
    GalleryState, GalleryTabWorkspace,
};

pub const GALLERY_HOME_TAB_ID: &str = "gallery:menu";

pub fn gallery_home_tab_id() -> TabId {
    TabId {
        value: GALLERY_HOME_TAB_ID.to_owned(),
    }
}

pub fn initial_navigation() -> NavigationState<GalleryRoute> {
    NavigationState::with_root(GalleryRoute::Menu)
}

pub fn project_navigation(state: &NavigationState<GalleryRoute>) -> GalleryNavigationState {
    project_navigation_with_transition(state, None)
}

pub fn project_navigation_with_transition(
    state: &NavigationState<GalleryRoute>,
    last_transition: Option<ResolvedNavigationTransition>,
) -> GalleryNavigationState {
    let active_stack = state
        .active_stack()
        .map(|stack| stack.routes.clone())
        .unwrap_or_default();
    let current_route = state.active_route().cloned().unwrap_or(GalleryRoute::Menu);
    GalleryNavigationState {
        active_stack,
        modals: state
            .modals()
            .iter()
            .map(|modal| GalleryModalEntry {
                stack: modal.stack.routes.clone(),
                presentation: modal.presentation.clone(),
            })
            .collect(),
        serialized_current: current_route.to_serialized(),
        current_route,
        last_transition,
    }
}

pub fn navigation_from_projection(
    projection: &GalleryNavigationState,
) -> Result<NavigationState<GalleryRoute>, GalleryError> {
    let stack = aid_mvvm_router::NavigationStack::from_routes(projection.active_stack.clone())?;
    let mut state = NavigationState::with_stack(stack)?;
    let mut modals = Vec::with_capacity(projection.modals.len());
    for modal in &projection.modals {
        modals.push(ModalEntry {
            stack: aid_mvvm_router::NavigationStack::from_routes(modal.stack.clone())?,
            presentation: modal.presentation.clone(),
        });
    }
    state.modals = modals;
    Ok(state)
}

pub fn initial_tab_workspace() -> GalleryTabWorkspace {
    let tab_id = gallery_home_tab_id();
    let navigation = project_navigation(&NavigationState::with_root(GalleryRoute::Menu));
    GalleryTabWorkspace {
        tabs: vec![GalleryDocumentTab {
            id: tab_id.clone(),
            title: "Gallery".to_owned(),
            pinned: true,
            navigation,
            outstanding_effects: Vec::new(),
        }],
        active_tab: Some(tab_id),
        last_transition: None,
    }
}

fn to_router_workspace(
    workspace: &GalleryTabWorkspace,
) -> Result<TabWorkspace<GalleryRoute>, GalleryError> {
    let mut tabs = Vec::with_capacity(workspace.tabs.len());
    for tab in &workspace.tabs {
        tabs.push(DocumentTab {
            id: tab.id.clone(),
            title: tab.title.clone(),
            pinned: tab.pinned,
            navigation: navigation_from_projection(&tab.navigation)?,
            outstanding_effects: tab.outstanding_effects.clone(),
        });
    }
    Ok(TabWorkspace {
        tabs,
        active_tab: workspace.active_tab.clone(),
    })
}

fn from_router_workspace(
    workspace: TabWorkspace<GalleryRoute>,
    previous: &GalleryTabWorkspace,
) -> GalleryTabWorkspace {
    let tabs = workspace
        .tabs
        .into_iter()
        .map(|tab| {
            let previous_navigation = previous
                .tabs
                .iter()
                .find(|prev| prev.id == tab.id)
                .map(|prev| prev.navigation.clone());
            GalleryDocumentTab {
                id: tab.id.clone(),
                title: tab.title,
                pinned: tab.pinned,
                navigation: project_navigation_with_transition(
                    &tab.navigation,
                    previous_navigation.and_then(|nav| nav.last_transition),
                ),
                outstanding_effects: tab.outstanding_effects,
            }
        })
        .collect();
    GalleryTabWorkspace {
        tabs,
        active_tab: workspace.active_tab,
        last_transition: previous.last_transition.clone(),
    }
}

fn next_sequence(prev: &Option<ResolvedNavigationTransition>) -> u64 {
    prev.as_ref().map_or(1, |t| t.sequence_id.saturating_add(1))
}

fn slide(direction: SlideDirection) -> NavigationTransition {
    NavigationTransition::Slide {
        direction,
        timing: TransitionTiming::PlatformDefault,
    }
}

fn fade() -> NavigationTransition {
    NavigationTransition::Fade {
        timing: TransitionTiming::PlatformDefault,
    }
}

fn custom() -> NavigationTransition {
    NavigationTransition::Custom {
        name: "hero_zoom".to_owned(),
        fallback: BuiltInTransition::Fade,
        timing: TransitionTiming::PlatformDefault,
    }
}

#[derive(Debug, Clone)]
pub struct GalleryReducer {
    next_tab_seq: Arc<AtomicU32>,
}

impl GalleryReducer {
    pub fn new() -> Self {
        Self {
            next_tab_seq: Arc::new(AtomicU32::new(1)),
        }
    }

    pub fn initial_state(&self) -> GalleryState {
        GalleryState {
            navigation: project_navigation(&initial_navigation()),
            tabs: initial_tab_workspace(),
            last_action: None,
            custom_registered: None,
            open: false,
        }
    }

    fn record(&self, next: &mut GalleryState, action: GalleryLastAction) {
        next.last_action = Some(action);
    }

    fn apply_navigation(
        &self,
        next: &mut GalleryState,
        event: NavigationEvent<GalleryRoute>,
        override_transition: Option<NavigationTransition>,
    ) -> Result<(), GalleryError> {
        let prev_last_transition = next.navigation.last_transition.clone();
        let mut next_seq = next_sequence(&prev_last_transition);
        let navigation = navigation_from_projection(&next.navigation)?;
        let command = match override_transition {
            Some(transition) => NavigationCommand::with_transition(event, transition),
            None => NavigationCommand::new(event),
        };
        let reduction = reduce_navigation_command(
            &navigation,
            command,
            &NavigationTransitionDefaults::default(),
            &mut next_seq,
        )?;
        let effective = reduction.transition.or(prev_last_transition);
        next.navigation = project_navigation_with_transition(&reduction.state, effective.clone());
        next.tabs.last_transition = effective;
        Ok(())
    }

    fn apply_workspace_event(
        &self,
        next: &mut GalleryState,
        event: TabWorkspaceEvent<GalleryRoute>,
    ) -> Result<(), GalleryError> {
        let prev_last_transition = next.tabs.last_transition.clone();
        let mut next_seq = next_sequence(&prev_last_transition);
        let router_workspace = to_router_workspace(&next.tabs)?;
        let reduction = reduce_tab_workspace_command(
            &router_workspace,
            TabWorkspaceCommand::new(event),
            &NavigationTransitionDefaults::default(),
            &mut next_seq,
        )?;
        let mut next_tabs = from_router_workspace(reduction.state, &next.tabs);
        let effective = reduction.transition.or(prev_last_transition);
        next_tabs.last_transition = effective.clone();
        if let Some(active_id) = next_tabs.active_tab.clone()
            && let Some(tab) = next_tabs.tabs.iter_mut().find(|tab| tab.id == active_id)
        {
            tab.navigation.last_transition = effective.clone();
        }
        next.tabs = next_tabs;
        next.navigation.last_transition = effective;
        Ok(())
    }

    fn apply_deep_link(&self, next: &mut GalleryState, url: &str) -> Result<(), GalleryError> {
        let route = aid_mvvm_router::parse_deep_link::<GalleryRoute>(url)?;
        let sequence_id = next_sequence(&next.navigation.last_transition);
        let state = NavigationState::with_root(route);
        let transition = ResolvedNavigationTransition {
            sequence_id,
            kind: NavigationTransitionKind::DeepLink,
            transition: NavigationTransition::None,
            direction: TransitionDirection::Neutral,
            modal_presentation: None,
        };
        next.navigation = project_navigation_with_transition(&state, Some(transition.clone()));
        next.tabs.last_transition = Some(transition);
        Ok(())
    }

    fn apply_restore(&self, next: &mut GalleryState, json: &str) -> Result<(), GalleryError> {
        let parsed: GalleryNavigationState =
            serde_json::from_str(json).map_err(|err| GalleryError::Router {
                source: RouterError::RouteDeserializationFailed {
                    message: err.to_string(),
                },
            })?;
        // Validate the restored projection can be rebuilt before accepting it.
        let _ = navigation_from_projection(&parsed)?;
        let sequence_id = next_sequence(&next.navigation.last_transition);
        let mut navigation = parsed;
        let transition = ResolvedNavigationTransition {
            sequence_id,
            kind: NavigationTransitionKind::Restore,
            transition: NavigationTransition::None,
            direction: TransitionDirection::Neutral,
            modal_presentation: None,
        };
        navigation.last_transition = Some(transition.clone());
        next.navigation = navigation;
        next.tabs.last_transition = Some(transition);
        Ok(())
    }
}

impl Default for GalleryReducer {
    fn default() -> Self {
        Self::new()
    }
}

impl Reducer for GalleryReducer {
    type State = GalleryState;
    type Event = GalleryEvent;
    type Effect = GalleryEffect;
    type Error = GalleryError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            GalleryEvent::OpenGallery => {
                next.open = true;
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Reset {
                        root: GalleryRoute::Menu,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::OpenGallery);
            }
            GalleryEvent::CloseGallery => {
                next.open = false;
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Reset {
                        root: GalleryRoute::Menu,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::CloseGallery);
            }
            GalleryEvent::Push { route } => {
                self.apply_navigation(&mut next, NavigationEvent::Push { route }, None)?;
                self.record(&mut next, GalleryLastAction::Push);
            }
            GalleryEvent::Pop => {
                self.apply_navigation(&mut next, NavigationEvent::Pop, None)?;
                self.record(&mut next, GalleryLastAction::Pop);
            }
            GalleryEvent::Back => {
                self.apply_navigation(&mut next, NavigationEvent::Back, None)?;
                self.record(&mut next, GalleryLastAction::Back);
            }
            GalleryEvent::PopToRoot => {
                self.apply_navigation(&mut next, NavigationEvent::PopToRoot, None)?;
                self.record(&mut next, GalleryLastAction::PopToRoot);
            }
            GalleryEvent::SlideLeading => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::SlideDemo {
                            direction: SlideDirection::Leading,
                        },
                    },
                    Some(slide(SlideDirection::Leading)),
                )?;
                self.record(&mut next, GalleryLastAction::SlideLeading);
            }
            GalleryEvent::SlideTrailing => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::SlideDemo {
                            direction: SlideDirection::Trailing,
                        },
                    },
                    Some(slide(SlideDirection::Trailing)),
                )?;
                self.record(&mut next, GalleryLastAction::SlideTrailing);
            }
            GalleryEvent::SlideUp => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::SlideDemo {
                            direction: SlideDirection::Up,
                        },
                    },
                    Some(slide(SlideDirection::Up)),
                )?;
                self.record(&mut next, GalleryLastAction::SlideUp);
            }
            GalleryEvent::SlideDown => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::SlideDemo {
                            direction: SlideDirection::Down,
                        },
                    },
                    Some(slide(SlideDirection::Down)),
                )?;
                self.record(&mut next, GalleryLastAction::SlideDown);
            }
            GalleryEvent::Fade => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::FadeDemo,
                    },
                    Some(fade()),
                )?;
                self.record(&mut next, GalleryLastAction::Fade);
            }
            GalleryEvent::Scale => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::ScaleDemo,
                    },
                    Some(NavigationTransition::Scale {
                        timing: TransitionTiming::PlatformDefault,
                    }),
                )?;
                self.record(&mut next, GalleryLastAction::Scale);
            }
            GalleryEvent::Sheet => {
                let presentation = ModalPresentation::ConfiguredSheet {
                    detents: vec![SheetDetent::Medium, SheetDetent::Large],
                    interactive_dismiss: true,
                };
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::PresentModal {
                        route: GalleryRoute::SheetDemo,
                        presentation,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::Sheet);
            }
            GalleryEvent::FullScreen => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::PresentModal {
                        route: GalleryRoute::FullScreenDemo,
                        presentation: ModalPresentation::FullScreen,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::FullScreen);
            }
            GalleryEvent::Popover => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::PresentModal {
                        route: GalleryRoute::PopoverDemo,
                        presentation: ModalPresentation::Popover {
                            anchor_key: "gallery-anchor".to_owned(),
                            adaptive_fallback: PopoverFallback::Sheet,
                        },
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::Popover);
            }
            GalleryEvent::Alert => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::PresentModal {
                        route: GalleryRoute::AlertDemo,
                        presentation: ModalPresentation::Alert,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::Alert);
            }
            GalleryEvent::DismissModal => {
                self.apply_navigation(&mut next, NavigationEvent::DismissModal, None)?;
                self.record(&mut next, GalleryLastAction::DismissModal);
            }
            GalleryEvent::DismissAllModals => {
                self.apply_navigation(&mut next, NavigationEvent::DismissAllModals, None)?;
                self.record(&mut next, GalleryLastAction::DismissAllModals);
            }
            GalleryEvent::SwitchTab { tab_id } => {
                self.apply_workspace_event(&mut next, TabWorkspaceEvent::Select { tab_id })?;
                self.record(&mut next, GalleryLastAction::SwitchTab);
            }
            GalleryEvent::OpenDocumentTab => {
                let seq = self.next_tab_seq.fetch_add(1, Ordering::Relaxed);
                let tab_id = TabId {
                    value: format!("gallery:doc:{seq}"),
                };
                self.apply_workspace_event(
                    &mut next,
                    TabWorkspaceEvent::Open {
                        tab_id,
                        title: "Gallery document".to_owned(),
                        root: GalleryRoute::DocumentTabsDemo,
                        placement: TabPlacement::End,
                    },
                )?;
                self.record(&mut next, GalleryLastAction::OpenDocumentTab);
            }
            GalleryEvent::CloseDocumentTab { tab_id } => {
                self.apply_workspace_event(&mut next, TabWorkspaceEvent::Close { tab_id })?;
                self.record(&mut next, GalleryLastAction::CloseDocumentTab);
            }
            GalleryEvent::ReorderDocumentTab { tab_id, to_index } => {
                self.apply_workspace_event(
                    &mut next,
                    TabWorkspaceEvent::Reorder { tab_id, to_index },
                )?;
                self.record(&mut next, GalleryLastAction::ReorderDocumentTab);
            }
            GalleryEvent::SelectDocumentTab { tab_id } => {
                self.apply_workspace_event(&mut next, TabWorkspaceEvent::Select { tab_id })?;
                self.record(&mut next, GalleryLastAction::SelectDocumentTab);
            }
            GalleryEvent::Replace { route } => {
                self.apply_navigation(&mut next, NavigationEvent::Replace { route }, None)?;
                self.record(&mut next, GalleryLastAction::Replace);
            }
            GalleryEvent::Reset { root } => {
                self.apply_navigation(&mut next, NavigationEvent::Reset { root }, None)?;
                self.record(&mut next, GalleryLastAction::Reset);
            }
            GalleryEvent::ZoomWithSource => {
                // Non-empty key with a source present: platform uses the shared element.
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::ZoomDemo { with_source: true },
                    },
                    Some(NavigationTransition::Zoom {
                        element_key: "hero".to_owned(),
                        timing: TransitionTiming::PlatformDefault,
                    }),
                )?;
                self.record(&mut next, GalleryLastAction::ZoomWithSource);
            }
            GalleryEvent::ZoomWithoutSource => {
                // Non-empty key but no source element present: the shared fixture
                // models this as still resolving to `zoom`; the platform falls
                // back rather than failing navigation.
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::ZoomDemo { with_source: false },
                    },
                    Some(NavigationTransition::Zoom {
                        element_key: "missing-hero".to_owned(),
                        timing: TransitionTiming::PlatformDefault,
                    }),
                )?;
                self.record(&mut next, GalleryLastAction::ZoomWithoutSource);
            }
            GalleryEvent::DeepLink { url } => {
                self.apply_deep_link(&mut next, &url)?;
                self.record(&mut next, GalleryLastAction::DeepLink);
            }
            GalleryEvent::Restore { json } => {
                self.apply_restore(&mut next, &json)?;
                self.record(&mut next, GalleryLastAction::Restore);
            }
            GalleryEvent::CustomRegistered => {
                next.custom_registered = Some(true);
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::CustomDemo { registered: true },
                    },
                    Some(custom()),
                )?;
                self.record(&mut next, GalleryLastAction::CustomRegistered);
            }
            GalleryEvent::CustomUnregistered => {
                next.custom_registered = Some(false);
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::CustomDemo { registered: false },
                    },
                    Some(custom()),
                )?;
                self.record(&mut next, GalleryLastAction::CustomUnregistered);
            }
            GalleryEvent::PerRouteOverride => {
                // No per-command override: `FadeDemo::default_transition` supplies fade.
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::FadeDemo,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::PerRouteOverride);
            }
            GalleryEvent::PerCommandOverride => {
                // Per-command override beats the route default for `Detail`.
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Push {
                        route: GalleryRoute::Detail {
                            id: "override".to_owned(),
                        },
                    },
                    Some(fade()),
                )?;
                self.record(&mut next, GalleryLastAction::PerCommandOverride);
            }
            GalleryEvent::ReturnToMenu => {
                self.apply_navigation(
                    &mut next,
                    NavigationEvent::Reset {
                        root: GalleryRoute::Menu,
                    },
                    None,
                )?;
                self.record(&mut next, GalleryLastAction::ReturnToMenu);
            }
        }
        Ok(Transition::state_only(next))
    }
}

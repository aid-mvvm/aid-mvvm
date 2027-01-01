use aid_mvvm_router::{
    BuiltInTransition, NavigationTransition, NavigationTransitionKind, Route, RouterError,
    SerializedRoute, SlideDirection, TransitionTiming,
};
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryRoute {
    Menu,
    Detail { id: String },
    SlideDemo { direction: SlideDirection },
    FadeDemo,
    ScaleDemo,
    ZoomDemo { with_source: bool },
    SheetDemo,
    FullScreenDemo,
    PopoverDemo,
    AlertDemo,
    TabsDemo,
    DocumentTabsDemo,
    CustomDemo { registered: bool },
    OverrideDemo,
}

fn slide_direction_to_str(direction: SlideDirection) -> &'static str {
    match direction {
        SlideDirection::Leading => "leading",
        SlideDirection::Trailing => "trailing",
        SlideDirection::Up => "up",
        SlideDirection::Down => "down",
    }
}

fn slide_direction_from_str(value: &str) -> Result<SlideDirection, RouterError> {
    match value {
        "leading" => Ok(SlideDirection::Leading),
        "trailing" => Ok(SlideDirection::Trailing),
        "up" => Ok(SlideDirection::Up),
        "down" => Ok(SlideDirection::Down),
        _ => Err(RouterError::RouteDeserializationFailed {
            message: format!("unknown slide direction: {value}"),
        }),
    }
}

fn bool_param(serialized: &SerializedRoute, key: &str) -> Result<bool, RouterError> {
    match serialized.param(key) {
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(other) => Err(RouterError::RouteDeserializationFailed {
            message: format!("parameter '{key}' must be 'true' or 'false', got '{other}'"),
        }),
        None => Err(RouterError::RouteDeserializationFailed {
            message: format!("route requires a '{key}' parameter"),
        }),
    }
}

impl Route for GalleryRoute {
    fn default_transition(&self, kind: NavigationTransitionKind) -> Option<NavigationTransition> {
        match (self, kind) {
            (Self::FadeDemo, NavigationTransitionKind::Push) => Some(NavigationTransition::Fade {
                timing: TransitionTiming::PlatformDefault,
            }),
            (Self::ScaleDemo, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Scale {
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            (Self::SlideDemo { direction }, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Slide {
                    direction: *direction,
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            (Self::ZoomDemo { .. }, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Zoom {
                    element_key: "hero".to_owned(),
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            (Self::CustomDemo { .. }, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Custom {
                    name: "hero_zoom".to_owned(),
                    fallback: BuiltInTransition::Fade,
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            (Self::OverrideDemo, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Fade {
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            (Self::Detail { .. }, NavigationTransitionKind::Push) => {
                Some(NavigationTransition::Slide {
                    direction: SlideDirection::Leading,
                    timing: TransitionTiming::PlatformDefault,
                })
            }
            _ => None,
        }
    }

    fn to_serialized(&self) -> SerializedRoute {
        let route = match self {
            Self::Menu => SerializedRoute::from_path("/gallery"),
            Self::Detail { .. } => SerializedRoute::from_path("/gallery/detail"),
            Self::SlideDemo { .. } => SerializedRoute::from_path("/gallery/slide"),
            Self::FadeDemo => SerializedRoute::from_path("/gallery/fade"),
            Self::ScaleDemo => SerializedRoute::from_path("/gallery/scale"),
            Self::ZoomDemo { .. } => SerializedRoute::from_path("/gallery/zoom"),
            Self::SheetDemo => SerializedRoute::from_path("/gallery/sheet"),
            Self::FullScreenDemo => SerializedRoute::from_path("/gallery/full-screen"),
            Self::PopoverDemo => SerializedRoute::from_path("/gallery/popover"),
            Self::AlertDemo => SerializedRoute::from_path("/gallery/alert"),
            Self::TabsDemo => SerializedRoute::from_path("/gallery/tabs"),
            Self::DocumentTabsDemo => SerializedRoute::from_path("/gallery/document-tabs"),
            Self::CustomDemo { .. } => SerializedRoute::from_path("/gallery/custom"),
            Self::OverrideDemo => SerializedRoute::from_path("/gallery/override"),
        };
        if let Ok(route) = route {
            match self {
                Self::Detail { id } => {
                    if let Ok(route) = route.clone().with_param("id", id.clone()) {
                        return route;
                    }
                }
                Self::SlideDemo { direction } => {
                    if let Ok(route) = route
                        .clone()
                        .with_param("direction", slide_direction_to_str(*direction))
                    {
                        return route;
                    }
                }
                Self::ZoomDemo { with_source } => {
                    if let Ok(route) = route
                        .clone()
                        .with_param("with_source", with_source.to_string())
                    {
                        return route;
                    }
                }
                Self::CustomDemo { registered } => {
                    if let Ok(route) = route
                        .clone()
                        .with_param("registered", registered.to_string())
                    {
                        return route;
                    }
                }
                _ => {}
            }
            return route;
        }
        // Fallback for the (unreachable in practice) invalid-path case.
        SerializedRoute {
            path: "/gallery".to_owned(),
            params: Vec::new(),
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        serialized.validate()?;
        match serialized.path.as_str() {
            "/gallery" => Ok(Self::Menu),
            "/gallery/detail" => {
                let Some(id) = serialized.param("id") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "gallery detail route requires an 'id' parameter".to_owned(),
                    });
                };
                if id.trim().is_empty() {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "gallery detail route requires a non-empty 'id' parameter"
                            .to_owned(),
                    });
                }
                Ok(Self::Detail { id: id.to_owned() })
            }
            "/gallery/slide" => {
                let Some(value) = serialized.param("direction") else {
                    return Err(RouterError::RouteDeserializationFailed {
                        message: "gallery slide route requires a 'direction' parameter".to_owned(),
                    });
                };
                Ok(Self::SlideDemo {
                    direction: slide_direction_from_str(value)?,
                })
            }
            "/gallery/fade" => Ok(Self::FadeDemo),
            "/gallery/scale" => Ok(Self::ScaleDemo),
            "/gallery/zoom" => Ok(Self::ZoomDemo {
                with_source: bool_param(serialized, "with_source")?,
            }),
            "/gallery/sheet" => Ok(Self::SheetDemo),
            "/gallery/full-screen" => Ok(Self::FullScreenDemo),
            "/gallery/popover" => Ok(Self::PopoverDemo),
            "/gallery/alert" => Ok(Self::AlertDemo),
            "/gallery/tabs" => Ok(Self::TabsDemo),
            "/gallery/document-tabs" => Ok(Self::DocumentTabsDemo),
            "/gallery/custom" => Ok(Self::CustomDemo {
                registered: bool_param(serialized, "registered")?,
            }),
            "/gallery/override" => Ok(Self::OverrideDemo),
            _ => Err(RouterError::UnknownRoute {
                path: serialized.path.clone(),
            }),
        }
    }
}

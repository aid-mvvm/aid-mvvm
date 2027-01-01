use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::state::ModalPresentation;

pub const MAX_TRANSITION_DURATION_MS: u32 = 5_000;
pub const MAX_SPRING_DAMPING_RATIO_BPS: u16 = 20_000;
pub const MAX_SHEET_DETENT_FRACTION_BPS: u16 = 10_000;
pub const REDUCED_MOTION_MAX_DURATION_MS: u32 = 150;

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlideDirection {
    Leading,
    Trailing,
    Up,
    Down,
}

impl SlideDirection {
    pub fn reversed(self) -> Self {
        match self {
            Self::Leading => Self::Trailing,
            Self::Trailing => Self::Leading,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransitionEasing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransitionTiming {
    #[default]
    PlatformDefault,
    Duration {
        duration_ms: u32,
        easing: TransitionEasing,
    },
    Spring {
        response_ms: u32,
        damping_ratio_bps: u16,
    },
}

impl TransitionTiming {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::PlatformDefault => Ok(()),
            Self::Duration { duration_ms, .. } => {
                if !(1..=MAX_TRANSITION_DURATION_MS).contains(duration_ms) {
                    return Err(RouterError::InvalidTransitionTiming {
                        message: format!(
                            "duration_ms {duration_ms} must be in 1..={MAX_TRANSITION_DURATION_MS}"
                        ),
                    });
                }
                Ok(())
            }
            Self::Spring {
                response_ms,
                damping_ratio_bps,
            } => {
                if !(1..=MAX_TRANSITION_DURATION_MS).contains(response_ms) {
                    return Err(RouterError::InvalidTransitionTiming {
                        message: format!(
                            "response_ms {response_ms} must be in 1..={MAX_TRANSITION_DURATION_MS}"
                        ),
                    });
                }
                if !(1..=MAX_SPRING_DAMPING_RATIO_BPS).contains(damping_ratio_bps) {
                    return Err(RouterError::InvalidTransitionTiming {
                        message: format!(
                            "damping_ratio_bps {damping_ratio_bps} must be in 1..={MAX_SPRING_DAMPING_RATIO_BPS}"
                        ),
                    });
                }
                Ok(())
            }
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BuiltInTransition {
    #[default]
    PlatformDefault,
    None,
    Slide {
        direction: SlideDirection,
    },
    Fade,
    Scale,
    Zoom {
        element_key: String,
    },
}

impl BuiltInTransition {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::Zoom { element_key } => {
                if element_key.trim().is_empty() {
                    return Err(RouterError::EmptyTransitionElementKey);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn reversed(&self) -> Self {
        match self {
            Self::Slide { direction } => Self::Slide {
                direction: direction.reversed(),
            },
            other => other.clone(),
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationTransition {
    #[default]
    PlatformDefault,
    None,
    Slide {
        direction: SlideDirection,
        #[serde(default)]
        timing: TransitionTiming,
    },
    Fade {
        #[serde(default)]
        timing: TransitionTiming,
    },
    Scale {
        #[serde(default)]
        timing: TransitionTiming,
    },
    Zoom {
        element_key: String,
        #[serde(default)]
        timing: TransitionTiming,
    },
    Custom {
        name: String,
        fallback: BuiltInTransition,
        #[serde(default)]
        timing: TransitionTiming,
    },
}

impl NavigationTransition {
    pub fn validate(&self) -> Result<(), RouterError> {
        match self {
            Self::PlatformDefault | Self::None => Ok(()),
            Self::Slide { timing, .. } => timing.validate(),
            Self::Fade { timing } | Self::Scale { timing } => timing.validate(),
            Self::Zoom {
                element_key,
                timing,
            } => {
                if element_key.trim().is_empty() {
                    return Err(RouterError::EmptyTransitionElementKey);
                }
                timing.validate()
            }
            Self::Custom {
                name,
                fallback,
                timing,
            } => {
                if name.trim().is_empty() {
                    return Err(RouterError::EmptyCustomTransitionName);
                }
                fallback.validate()?;
                timing.validate()
            }
        }
    }

    pub fn reversed(&self) -> Self {
        match self {
            Self::Slide { direction, timing } => Self::Slide {
                direction: direction.reversed(),
                timing: timing.clone(),
            },
            Self::Custom {
                name,
                fallback,
                timing,
            } => Self::Custom {
                name: name.clone(),
                fallback: fallback.reversed(),
                timing: timing.clone(),
            },
            other => other.clone(),
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NavigationTransitionKind {
    Push,
    Pop,
    PopToRoot,
    PopToDepth,
    Replace,
    Reset,
    PresentModal,
    DismissModal,
    DismissAllModals,
    SwitchTab,
    DocumentTabOpen,
    DocumentTabClose,
    DocumentTabReorder,
    DocumentTabSelect,
    DeepLink,
    Restore,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransitionDirection {
    Forward,
    Reverse,
    Neutral,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationTransitionDefaults {
    #[serde(default)]
    pub push: Option<NavigationTransition>,
    #[serde(default)]
    pub pop: Option<NavigationTransition>,
    #[serde(default)]
    pub pop_to_root: Option<NavigationTransition>,
    #[serde(default)]
    pub pop_to_depth: Option<NavigationTransition>,
    #[serde(default)]
    pub replace: Option<NavigationTransition>,
    #[serde(default)]
    pub reset: Option<NavigationTransition>,
    #[serde(default)]
    pub present_modal: Option<NavigationTransition>,
    #[serde(default)]
    pub dismiss_modal: Option<NavigationTransition>,
    #[serde(default)]
    pub dismiss_all_modals: Option<NavigationTransition>,
    #[serde(default)]
    pub switch_tab: Option<NavigationTransition>,
    #[serde(default)]
    pub document_tab_open: Option<NavigationTransition>,
    #[serde(default)]
    pub document_tab_close: Option<NavigationTransition>,
    #[serde(default)]
    pub document_tab_reorder: Option<NavigationTransition>,
    #[serde(default)]
    pub document_tab_select: Option<NavigationTransition>,
}

impl NavigationTransitionDefaults {
    pub fn validate(&self) -> Result<(), RouterError> {
        for transition in [
            &self.push,
            &self.pop,
            &self.pop_to_root,
            &self.pop_to_depth,
            &self.replace,
            &self.reset,
            &self.present_modal,
            &self.dismiss_modal,
            &self.dismiss_all_modals,
            &self.switch_tab,
            &self.document_tab_open,
            &self.document_tab_close,
            &self.document_tab_reorder,
            &self.document_tab_select,
        ]
        .into_iter()
        .flatten()
        {
            transition.validate()?;
        }
        Ok(())
    }

    pub fn for_kind(&self, kind: NavigationTransitionKind) -> Option<&NavigationTransition> {
        match kind {
            NavigationTransitionKind::Push => self.push.as_ref(),
            NavigationTransitionKind::Pop => self.pop.as_ref(),
            NavigationTransitionKind::PopToRoot => self.pop_to_root.as_ref(),
            NavigationTransitionKind::PopToDepth => self.pop_to_depth.as_ref(),
            NavigationTransitionKind::Replace => self.replace.as_ref(),
            NavigationTransitionKind::Reset => self.reset.as_ref(),
            NavigationTransitionKind::PresentModal => self.present_modal.as_ref(),
            NavigationTransitionKind::DismissModal => self.dismiss_modal.as_ref(),
            NavigationTransitionKind::DismissAllModals => self.dismiss_all_modals.as_ref(),
            NavigationTransitionKind::SwitchTab => self.switch_tab.as_ref(),
            NavigationTransitionKind::DocumentTabOpen => self.document_tab_open.as_ref(),
            NavigationTransitionKind::DocumentTabClose => self.document_tab_close.as_ref(),
            NavigationTransitionKind::DocumentTabReorder => self.document_tab_reorder.as_ref(),
            NavigationTransitionKind::DocumentTabSelect => self.document_tab_select.as_ref(),
            NavigationTransitionKind::DeepLink | NavigationTransitionKind::Restore => None,
        }
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedNavigationTransition {
    pub sequence_id: u64,
    pub kind: NavigationTransitionKind,
    pub transition: NavigationTransition,
    pub direction: TransitionDirection,
    #[serde(default)]
    pub modal_presentation: Option<ModalPresentation>,
}

fn reduced_motion_timing(timing: &TransitionTiming) -> TransitionTiming {
    match timing {
        TransitionTiming::Duration {
            duration_ms,
            easing,
        } => {
            if *duration_ms <= REDUCED_MOTION_MAX_DURATION_MS {
                TransitionTiming::Duration {
                    duration_ms: *duration_ms,
                    easing: *easing,
                }
            } else {
                TransitionTiming::Duration {
                    duration_ms: REDUCED_MOTION_MAX_DURATION_MS,
                    easing: TransitionEasing::EaseInOut,
                }
            }
        }
        _ => TransitionTiming::Duration {
            duration_ms: REDUCED_MOTION_MAX_DURATION_MS,
            easing: TransitionEasing::EaseInOut,
        },
    }
}

#[cfg_attr(all(feature = "uniffi", not(target_arch = "wasm32")), uniffi::export)]
pub fn resolve_reduced_motion(
    transition: NavigationTransition,
    reduced_motion: bool,
) -> Result<NavigationTransition, RouterError> {
    transition.validate()?;
    if !reduced_motion {
        return Ok(transition);
    }
    if matches!(transition, NavigationTransition::None) {
        return Ok(NavigationTransition::None);
    }
    let timing = match &transition {
        NavigationTransition::PlatformDefault => TransitionTiming::PlatformDefault,
        NavigationTransition::Slide { timing, .. }
        | NavigationTransition::Fade { timing }
        | NavigationTransition::Scale { timing }
        | NavigationTransition::Zoom { timing, .. }
        | NavigationTransition::Custom { timing, .. } => timing.clone(),
        NavigationTransition::None => unreachable!(),
    };
    Ok(NavigationTransition::Fade {
        timing: reduced_motion_timing(&timing),
    })
}

#[cfg_attr(all(feature = "uniffi", not(target_arch = "wasm32")), uniffi::export)]
pub fn resolve_transition_for_reduced_motion(
    mut resolved: ResolvedNavigationTransition,
    reduced_motion: bool,
) -> Result<ResolvedNavigationTransition, RouterError> {
    resolved.transition = resolve_reduced_motion(resolved.transition, reduced_motion)?;
    Ok(resolved)
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[cfg_attr(
    all(feature = "wasm", target_arch = "wasm32"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn resolve_reduced_motion_json(
    transition_json: &str,
    reduced_motion: bool,
) -> Result<String, String> {
    let transition: NavigationTransition =
        serde_json::from_str(transition_json).map_err(|err| err.to_string())?;
    let resolved =
        resolve_reduced_motion(transition, reduced_motion).map_err(|err| err.to_string())?;
    serde_json::to_string(&resolved).map_err(|err| err.to_string())
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[cfg_attr(
    all(feature = "wasm", target_arch = "wasm32"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn resolve_transition_for_reduced_motion_json(
    resolved_json: &str,
    reduced_motion: bool,
) -> Result<String, String> {
    let resolved: ResolvedNavigationTransition =
        serde_json::from_str(resolved_json).map_err(|err| err.to_string())?;
    let resolved = resolve_transition_for_reduced_motion(resolved, reduced_motion)
        .map_err(|err| err.to_string())?;
    serde_json::to_string(&resolved).map_err(|err| err.to_string())
}

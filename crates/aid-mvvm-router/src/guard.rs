use serde::{Deserialize, Serialize};

use crate::coordinator::CoordinatorId;
use crate::error::RouterError;
use crate::route::{Route, SerializedRoute};
use crate::state::NavigationState;

pub const DEFAULT_MAX_GUARD_REDIRECTS: u32 = 8;

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Error)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GuardError {
    #[error("navigation denied by guard: {reason}")]
    Denied { reason: String },
    #[error("navigation guard redirect limit exceeded (max {max_redirects})")]
    RedirectLoop { max_redirects: u32 },
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GuardDecision {
    Allow,
    Deny { reason: String },
    Redirect { destination: SerializedRoute },
}

impl GuardDecision {
    pub fn to_typed<R: Route>(&self) -> Result<NavigationGuardDecision<R>, RouterError> {
        match self {
            Self::Allow => Ok(NavigationGuardDecision::Allow),
            Self::Deny { reason } => Ok(NavigationGuardDecision::Deny {
                reason: reason.clone(),
            }),
            Self::Redirect { destination } => {
                destination.validate()?;
                let typed = R::from_serialized(destination)?;
                Ok(NavigationGuardDecision::Redirect { destination: typed })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationGuardDecision<R> {
    Allow,
    Deny { reason: String },
    Redirect { destination: R },
}

impl<R: Route> NavigationGuardDecision<R> {
    pub fn to_serialized(&self) -> GuardDecision {
        match self {
            Self::Allow => GuardDecision::Allow,
            Self::Deny { reason } => GuardDecision::Deny {
                reason: reason.clone(),
            },
            Self::Redirect { destination } => GuardDecision::Redirect {
                destination: destination.to_serialized(),
            },
        }
    }
}

pub trait NavigationGuard<R> {
    fn evaluate(
        &self,
        coordinator_id: &CoordinatorId,
        route: &R,
        state: &NavigationState<R>,
    ) -> NavigationGuardDecision<R>;
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AllowAllGuard;

impl<R> NavigationGuard<R> for AllowAllGuard {
    fn evaluate(
        &self,
        _coordinator_id: &CoordinatorId,
        _route: &R,
        _state: &NavigationState<R>,
    ) -> NavigationGuardDecision<R> {
        NavigationGuardDecision::Allow
    }
}

pub fn evaluate_guards<R: Clone + PartialEq>(
    coordinator_id: &CoordinatorId,
    route: R,
    state: &NavigationState<R>,
    guards: &[&dyn NavigationGuard<R>],
    max_redirects: u32,
) -> Result<R, GuardError> {
    let mut current = route;
    let mut visited: Vec<R> = vec![current.clone()];
    let mut redirects: u32 = 0;
    loop {
        let mut redirected = false;
        for guard in guards {
            match guard.evaluate(coordinator_id, &current, state) {
                NavigationGuardDecision::Allow => continue,
                NavigationGuardDecision::Deny { reason } => {
                    return Err(GuardError::Denied { reason });
                }
                NavigationGuardDecision::Redirect { destination } => {
                    redirects = redirects.saturating_add(1);
                    if visited.contains(&destination) || redirects > max_redirects {
                        return Err(GuardError::RedirectLoop { max_redirects });
                    }
                    visited.push(destination.clone());
                    current = destination;
                    redirected = true;
                    break;
                }
            }
        }
        if !redirected {
            return Ok(current);
        }
    }
}

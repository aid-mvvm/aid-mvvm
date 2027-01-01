use serde::{Deserialize, Serialize};

use crate::coordinator::{CoordinatorError, CoordinatorId};
use crate::deep_link::resolve_route_stack_with_limit;
use crate::error::RouterError;
use crate::route::{Route, SerializedRoute};
use crate::state::{NavigationStack, NavigationState};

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
    #[error("navigation guard redirect loop or redirect limit hit (max {max_redirects})")]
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

pub fn evaluate_stack_guards<R: Route>(
    coordinator_id: &CoordinatorId,
    destination: R,
    state: &NavigationState<R>,
    guards: &[&dyn NavigationGuard<R>],
    max_redirects: u32,
    max_depth: u32,
) -> Result<NavigationStack<R>, CoordinatorError> {
    let mut current_destination = destination.clone();
    let mut visited_destinations: Vec<R> = vec![destination];
    let mut redirects: u32 = 0;
    loop {
        let stack = resolve_route_stack_with_limit(current_destination.clone(), max_depth)?;
        let mut redirected = false;
        'outer: for route in &stack.routes {
            for guard in guards {
                match guard.evaluate(coordinator_id, route, state) {
                    NavigationGuardDecision::Allow => continue,
                    NavigationGuardDecision::Deny { reason } => {
                        return Err(CoordinatorError::Guard {
                            error: GuardError::Denied { reason },
                        });
                    }
                    NavigationGuardDecision::Redirect {
                        destination: next_dest,
                    } => {
                        redirects = redirects.saturating_add(1);
                        if visited_destinations.contains(&next_dest) || redirects > max_redirects {
                            return Err(CoordinatorError::Guard {
                                error: GuardError::RedirectLoop { max_redirects },
                            });
                        }
                        visited_destinations.push(next_dest.clone());
                        current_destination = next_dest;
                        redirected = true;
                        break 'outer;
                    }
                }
            }
        }
        if !redirected {
            return Ok(stack);
        }
    }
}

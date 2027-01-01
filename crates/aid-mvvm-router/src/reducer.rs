use std::marker::PhantomData;

use aid_mvvm_core::{HasEffectId, Reducer, Transition};
use serde::{Deserialize, Serialize};

use crate::error::RouterError;
use crate::event::NavigationEvent;
use crate::state::{ModalEntry, NavigationRoot, NavigationStack, NavigationState};

fn targeted_stack_mut<R>(
    state: &mut NavigationState<R>,
) -> Result<&mut NavigationStack<R>, RouterError> {
    if state.modals.is_empty() {
        state.active_stack_mut()
    } else {
        match state.modals.last_mut() {
            Some(modal) => Ok(&mut modal.stack),
            None => Err(RouterError::NoModalToDismiss),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouterEffect {}

impl HasEffectId for RouterEffect {
    fn effect_id(&self) -> &aid_mvvm_core::EffectId {
        match *self {}
    }
}

pub fn reduce_navigation<R: Clone>(
    state: &NavigationState<R>,
    event: NavigationEvent<R>,
) -> Result<NavigationState<R>, RouterError> {
    state.validate()?;
    let mut next = state.clone();
    match event {
        NavigationEvent::Push { route } => {
            targeted_stack_mut(&mut next)?.push(route);
        }
        NavigationEvent::Back => {
            if next.modals.is_empty() {
                next.active_stack_mut()?.pop()?;
            } else {
                let pop_inside = next
                    .modals
                    .last()
                    .map(|modal| modal.stack.depth() > 1)
                    .unwrap_or(false);
                if pop_inside {
                    if let Some(modal) = next.modals.last_mut() {
                        modal.stack.pop()?;
                    }
                } else {
                    next.modals.pop();
                }
            }
        }
        NavigationEvent::Pop => {
            targeted_stack_mut(&mut next)?.pop()?;
        }
        NavigationEvent::PopToRoot => {
            targeted_stack_mut(&mut next)?.pop_to_root();
        }
        NavigationEvent::PopToDepth { depth } => {
            targeted_stack_mut(&mut next)?.pop_to_depth(depth)?;
        }
        NavigationEvent::Replace { route } => {
            targeted_stack_mut(&mut next)?.replace_top(route)?;
        }
        NavigationEvent::Reset { root } => {
            next.active_stack_mut()?.reset(root);
            next.modals.clear();
        }
        NavigationEvent::ReplaceStack { routes } => {
            let stack = NavigationStack::from_routes(routes)?;
            *next.active_stack_mut()? = stack;
            next.modals.clear();
        }
        NavigationEvent::PresentModal {
            route,
            presentation,
        } => {
            presentation.validate()?;
            next.modals.push(ModalEntry::new(route, presentation));
        }
        NavigationEvent::DismissModal => {
            if next.modals.is_empty() {
                return Err(RouterError::NoModalToDismiss);
            }
            next.modals.pop();
        }
        NavigationEvent::DismissAllModals => {
            if next.modals.is_empty() {
                return Err(RouterError::NoModalToDismiss);
            }
            next.modals.clear();
        }
        NavigationEvent::SwitchTab { tab_id } => {
            if !tab_id.is_valid() {
                return Err(RouterError::EmptyTabId);
            }
            match &mut next.root {
                NavigationRoot::Stack { .. } => {
                    return Err(RouterError::TabsNotConfigured);
                }
                NavigationRoot::Tabs { active_tab, tabs } => {
                    if !tabs.iter().any(|tab| tab.id == tab_id) {
                        return Err(RouterError::UnknownTab {
                            tab_id: tab_id.value,
                        });
                    }
                    *active_tab = tab_id;
                }
            }
            next.modals.clear();
        }
    }
    Ok(next)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouterReducer<R> {
    _marker: PhantomData<fn() -> R>,
}

impl<R> RouterReducer<R> {
    pub fn new() -> Self {
        Self {
            _marker: PhantomData,
        }
    }
}

impl<R> Default for RouterReducer<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: Clone + PartialEq> Reducer for RouterReducer<R> {
    type State = NavigationState<R>;
    type Event = NavigationEvent<R>;
    type Effect = RouterEffect;
    type Error = RouterError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        reduce_navigation(state, event).map(Transition::state_only)
    }
}

use crate::effect::{EffectId, EffectPriorityChange, HasEffectId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition<State, Effect> {
    pub state: State,
    pub effects: Vec<Effect>,
    pub cancelled_effects: Vec<EffectId>,
    pub priority_changes: Vec<EffectPriorityChange>,
}

impl<State, Effect> Transition<State, Effect> {
    pub fn new(state: State, effects: Vec<Effect>) -> Self {
        Self {
            state,
            effects,
            cancelled_effects: Vec::new(),
            priority_changes: Vec::new(),
        }
    }

    pub fn state_only(state: State) -> Self {
        Self {
            state,
            effects: Vec::new(),
            cancelled_effects: Vec::new(),
            priority_changes: Vec::new(),
        }
    }

    pub fn with_cancelled_effects(mut self, ids: Vec<EffectId>) -> Self {
        self.cancelled_effects = ids;
        self
    }

    pub fn cancel_effect(mut self, id: EffectId) -> Self {
        self.cancelled_effects.push(id);
        self
    }

    pub fn with_priority_changes(mut self, changes: Vec<EffectPriorityChange>) -> Self {
        self.priority_changes = changes;
        self
    }

    pub fn change_effect_priority(mut self, change: EffectPriorityChange) -> Self {
        self.priority_changes.push(change);
        self
    }
}

pub type ReduceWithCancellationsResult<State, Effect, Error> =
    Result<(Transition<State, Effect>, Vec<crate::effect::EffectId>), Error>;

pub trait Reducer {
    type State: Clone + PartialEq;
    type Event;
    type Effect: HasEffectId;
    type Error;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error>;

    fn reduce_with_cancellations(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> ReduceWithCancellationsResult<Self::State, Self::Effect, Self::Error> {
        Ok((self.reduce(state, event)?, Vec::new()))
    }
}

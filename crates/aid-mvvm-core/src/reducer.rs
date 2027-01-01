use crate::effect::HasEffectId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition<State, Effect> {
    pub state: State,
    pub effects: Vec<Effect>,
}

impl<State, Effect> Transition<State, Effect> {
    pub fn new(state: State, effects: Vec<Effect>) -> Self {
        Self { state, effects }
    }

    pub fn state_only(state: State) -> Self {
        Self {
            state,
            effects: Vec::new(),
        }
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

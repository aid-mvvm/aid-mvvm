pub mod effect;
pub mod event;
pub mod reducer;
pub mod routes;
pub mod state;

#[cfg(test)]
pub mod tests;

pub use effect::__FEATURE_PASCAL__Effect;
pub use event::__FEATURE_PASCAL__Event;
pub use reducer::update;
pub use routes::__FEATURE_PASCAL__Route;
pub use state::__FEATURE_PASCAL__State;

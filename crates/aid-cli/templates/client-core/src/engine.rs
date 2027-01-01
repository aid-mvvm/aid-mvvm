use aid_mvvm_core::{ApiMethod, ApiRequest, EffectId, HasEffectId, Reducer, Store, Transition};
use serde::{Deserialize, Serialize};

use crate::config::{AppConfig, AppError};
use crate::navigation::{AppNavigationAction, AppRoute, NavigationState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Record))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
pub struct AppState {
    pub navigation: NavigationState,
    pub items: Vec<String>,
    pub loading: bool,
    pub active_effect_id: Option<EffectId>,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppEvent {
    LoadItems,
    ItemsLoaded { effect_id: EffectId, items: Vec<String> },
    Navigate { action: AppNavigationAction },
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppEffect {
    FetchItems { effect_id: EffectId, request: ApiRequest },
}

impl HasEffectId for AppEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            AppEffect::FetchItems { effect_id, .. } => effect_id,
        }
    }
}

pub fn update(state: AppState, event: AppEvent) -> Transition<AppState, AppEffect> {
    let mut state = state;
    let mut effects = Vec::new();
    match event {
        AppEvent::LoadItems => {
            if state.loading || state.closed {
                return Transition::new(state, effects);
            }
            if let Ok(effect_id) = EffectId::new("fetch-items") {
                let request = ApiRequest {
                    effect_id: effect_id.clone(),
                    method: ApiMethod::Get,
                    path: "/items".to_string(),
                    headers: Vec::new(),
                    body: None,
                };
                state.loading = true;
                state.active_effect_id = Some(effect_id.clone());
                effects.push(AppEffect::FetchItems { effect_id, request });
            }
        }
        AppEvent::ItemsLoaded { effect_id, items } => {
            if state.active_effect_id.as_ref() != Some(&effect_id) {
                return Transition::new(state, effects);
            }
            state.items = items;
            state.loading = false;
            state.active_effect_id = None;
        }
        AppEvent::Navigate { action } => state.navigation.apply(action),
        AppEvent::Close => {
            state.closed = true;
            state.loading = false;
            state.active_effect_id = None;
        }
    }
    Transition::new(state, effects)
}

#[derive(Debug, Clone, Default)]
pub struct AppReducer;

impl Reducer for AppReducer {
    type State = AppState;
    type Event = AppEvent;
    type Effect = AppEffect;
    type Error = AppError;
    fn reduce(&self, state: &Self::State, event: Self::Event) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        Ok(update(state.clone(), event))
    }
}

pub struct ClientCore {
    store: Store<AppReducer>,
    config: AppConfig,
}

impl ClientCore {
    pub fn new(config: AppConfig) -> Result<Self, AppError> {
        config.validate()?;
        let initial = AppState {
            navigation: NavigationState::new(AppRoute::Home),
            items: Vec::new(),
            loading: false,
            active_effect_id: None,
            closed: false,
        };
        Ok(Self { store: Store::new(AppReducer, initial), config })
    }
    pub fn config(&self) -> AppConfig { self.config.clone() }
    pub fn active_effect_ids(&self) -> Vec<EffectId> { self.store.active_effect_ids() }
    pub fn dispatch(&self, event: AppEvent) -> Vec<EffectId> {
        match self.store.dispatch(event) {
            Ok(outcome) => outcome
                .effects
                .into_iter()
                .map(|e| e.effect_id().clone())
                .collect(),
            Err(_) => Vec::new(),
        }
    }
    pub fn close(&self) -> Vec<EffectId> {
        self.store
            .close_screen()
            .cancelled_effects
            .into_iter()
            .map(|e| e.effect_id.clone())
            .collect()
    }
}

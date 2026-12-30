use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CoreError, EffectId, Reducer, ResponseParser, Transition,
};
use aid_mvvm_router::reduce_navigation;

use crate::config::SampleConfig;
use crate::navigation::{
    action_to_event, initial_navigation, navigation_from_projection, parse_app_deep_link,
    project_navigation,
};
use crate::types::{
    AppNavigationState, CatalogItem, SampleEffect, SampleError, SampleEvent, SampleState,
};

#[derive(Debug, Clone)]
pub struct SampleReducer {
    pub config: SampleConfig,
    next_effect_seq: Arc<AtomicU32>,
}

impl SampleReducer {
    pub fn new(config: SampleConfig) -> Self {
        Self {
            config,
            next_effect_seq: Arc::new(AtomicU32::new(1)),
        }
    }

    pub fn initial_state(&self) -> SampleState {
        SampleState {
            environment: self.config.environment.clone(),
            items: Vec::new(),
            selected_item_id: None,
            loading: false,
            last_error: None,
            navigation: project_navigation(&initial_navigation()),
        }
    }

    fn next_effect_id(&self, prefix: &str) -> EffectId {
        let seq = self.next_effect_seq.fetch_add(1, Ordering::Relaxed);
        EffectId {
            value: format!("{prefix}-{seq}"),
        }
    }
}

impl Reducer for SampleReducer {
    type State = SampleState;
    type Event = SampleEvent;
    type Effect = SampleEffect;
    type Error = SampleError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            SampleEvent::LoadItems => {
                let effect_id = self.next_effect_id("fetch-items");
                let path = format!("/items?limit={}", self.config.max_items);
                let request = ApiRequest::new(effect_id.clone(), ApiMethod::Get, path)?
                    .with_header("accept", "application/json")?;
                next.loading = true;
                next.last_error = None;
                Ok(Transition::new(
                    next,
                    vec![SampleEffect::FetchItems { effect_id, request }],
                ))
            }
            SampleEvent::ItemsLoaded { mut items } => {
                items.truncate(self.config.max_items as usize);
                next.items = items;
                next.loading = false;
                next.last_error = None;
                Ok(Transition::state_only(next))
            }
            SampleEvent::SelectItem { item_id } => {
                if item_id.trim().is_empty() {
                    return Err(SampleError::EmptyItemId);
                }
                if !next.items.is_empty() && !next.items.iter().any(|item| item.id == item_id) {
                    return Err(SampleError::ItemNotFound { item_id });
                }
                let effect_id = self.next_effect_id("track-selection");
                next.selected_item_id = Some(item_id.clone());
                Ok(Transition::new(
                    next,
                    vec![SampleEffect::TrackSelection { effect_id, item_id }],
                ))
            }
            SampleEvent::Navigate { action } => {
                let mut nav = navigation_from_projection(&next.navigation)?;
                nav = reduce_navigation(&nav, action_to_event(action))?;
                next.navigation = project_navigation(&nav);
                Ok(Transition::state_only(next))
            }
            SampleEvent::OpenDeepLink { url } => {
                let route = parse_app_deep_link(&url)?;
                let mut nav = navigation_from_projection(&next.navigation)?;
                nav = reduce_navigation(&nav, aid_mvvm_router::NavigationEvent::Push { route })?;
                next.navigation = project_navigation(&nav);
                Ok(Transition::state_only(next))
            }
            SampleEvent::FailWith { message } => Err(SampleError::Domain { message }),
        }
    }
}

impl ResponseParser<SampleEvent> for SampleReducer {
    fn parse_response(&self, response: &ApiResponse) -> Result<SampleEvent, CoreError> {
        if !response.is_success() {
            return Err(CoreError::ResponseParseFailed {
                message: format!("unexpected response status: {}", response.status),
            });
        }
        let items: Vec<CatalogItem> = response.parse_json()?;
        Ok(SampleEvent::ItemsLoaded { items })
    }
}

pub fn initial_navigation_state() -> AppNavigationState {
    project_navigation(&initial_navigation())
}

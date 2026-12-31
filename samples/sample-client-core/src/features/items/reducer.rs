use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CoreError, EffectId, Reducer, ResponseParser, Transition,
};
use aid_mvvm_router::NavigationEvent;

use super::effect::ItemsEffect;
use super::event::ItemsEvent;
use super::routes::{
    ItemsRoute, action_to_event, apply_navigation, initial_navigation, parse_items_deep_link,
    project_navigation,
};
use super::state::{ItemDetail, ItemDetailStatus, ItemsError, ItemsListStatus, ItemsState};
use crate::config::SampleConfig;

#[derive(Debug, Clone)]
pub struct ItemsReducer {
    pub config: SampleConfig,
    next_effect_seq: Arc<AtomicU32>,
}

impl ItemsReducer {
    pub fn new(config: SampleConfig) -> Self {
        Self {
            config,
            next_effect_seq: Arc::new(AtomicU32::new(1)),
        }
    }

    pub fn initial_state(&self) -> ItemsState {
        ItemsState {
            list: ItemsListStatus::Idle,
            detail: ItemDetailStatus::Idle,
            active_list_effect_id: None,
            active_detail_effect_id: None,
            navigation: project_navigation(&initial_navigation()),
        }
    }

    fn next_effect_id(&self, prefix: &str) -> EffectId {
        let seq = self.next_effect_seq.fetch_add(1, Ordering::Relaxed);
        EffectId {
            value: format!("{prefix}-{seq}"),
        }
    }

    fn fetch_detail(
        &self,
        mut next: ItemsState,
        item_id: &str,
    ) -> Result<Transition<ItemsState, ItemsEffect>, ItemsError> {
        let effect_id = self.next_effect_id("fetch-item-detail");
        let path = format!("/items/{item_id}");
        let request = ApiRequest::new(effect_id.clone(), ApiMethod::Get, path)?
            .with_header("accept", "application/json")?;
        next.detail = ItemDetailStatus::Loading {
            item_id: item_id.to_owned(),
        };
        next.active_detail_effect_id = Some(effect_id.clone());
        Ok(Transition::new(
            next,
            vec![ItemsEffect::FetchDetail {
                effect_id,
                item_id: item_id.to_owned(),
                request,
            }],
        ))
    }
}

impl Reducer for ItemsReducer {
    type State = ItemsState;
    type Event = ItemsEvent;
    type Effect = ItemsEffect;
    type Error = ItemsError;

    fn reduce(
        &self,
        state: &Self::State,
        event: Self::Event,
    ) -> Result<Transition<Self::State, Self::Effect>, Self::Error> {
        let mut next = state.clone();
        match event {
            ItemsEvent::LoadList => {
                let effect_id = self.next_effect_id("fetch-items-list");
                let path = format!("/items?limit={}", self.config.max_items);
                let request = ApiRequest::new(effect_id.clone(), ApiMethod::Get, path)?
                    .with_header("accept", "application/json")?;
                next.list = ItemsListStatus::Loading;
                next.active_list_effect_id = Some(effect_id.clone());
                Ok(Transition::new(
                    next,
                    vec![ItemsEffect::FetchList { effect_id, request }],
                ))
            }
            ItemsEvent::ListLoaded { mut items } => {
                items.truncate(self.config.max_items as usize);
                next.list = if items.is_empty() {
                    ItemsListStatus::Empty
                } else {
                    ItemsListStatus::Loaded { items }
                };
                next.active_list_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::ListLoadFailed { message } => {
                next.list = ItemsListStatus::Error { message };
                next.active_list_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenItem { item_id } => {
                if item_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                next.navigation = apply_navigation(
                    &next.navigation,
                    NavigationEvent::Push {
                        route: ItemsRoute::Detail {
                            item_id: item_id.clone(),
                        },
                    },
                )?;
                self.fetch_detail(next, &item_id)
            }
            ItemsEvent::LoadDetail { item_id } => {
                if item_id.trim().is_empty() {
                    return Err(ItemsError::EmptyItemId);
                }
                self.fetch_detail(next, &item_id)
            }
            ItemsEvent::DetailLoaded { item } => {
                next.detail = ItemDetailStatus::Loaded { item };
                next.active_detail_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::DetailLoadFailed { item_id, message } => {
                next.detail = ItemDetailStatus::Error { item_id, message };
                next.active_detail_effect_id = None;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::Navigate { action } => {
                next.navigation = apply_navigation(&next.navigation, action_to_event(action))?;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::Back => {
                next.navigation = apply_navigation(&next.navigation, NavigationEvent::Back)?;
                Ok(Transition::state_only(next))
            }
            ItemsEvent::OpenDeepLink { url } => {
                let route = parse_items_deep_link(&url)?;
                match route {
                    ItemsRoute::List => {
                        next.navigation =
                            apply_navigation(&next.navigation, NavigationEvent::PopToRoot)?;
                        Ok(Transition::state_only(next))
                    }
                    ItemsRoute::Detail { item_id } => {
                        next.navigation = apply_navigation(
                            &next.navigation,
                            NavigationEvent::Push {
                                route: ItemsRoute::Detail {
                                    item_id: item_id.clone(),
                                },
                            },
                        )?;
                        self.fetch_detail(next, &item_id)
                    }
                }
            }
        }
    }
}

impl ResponseParser<ItemsEvent> for ItemsReducer {
    fn parse_response(&self, response: &ApiResponse) -> Result<ItemsEvent, CoreError> {
        if !response.is_success() {
            return Err(CoreError::ResponseParseFailed {
                message: format!("unexpected response status: {}", response.status),
            });
        }
        if response.effect_id.value.starts_with("fetch-items-list-") {
            let items: Vec<super::state::ItemSummary> = response.parse_json()?;
            Ok(ItemsEvent::ListLoaded { items })
        } else if response.effect_id.value.starts_with("fetch-item-detail-") {
            let item: ItemDetail = response.parse_json()?;
            Ok(ItemsEvent::DetailLoaded { item })
        } else {
            Err(CoreError::ResponseParseFailed {
                message: format!("unknown effect id: {}", response.effect_id.value),
            })
        }
    }
}

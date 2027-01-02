use aid_mvvm_core::{ApiResponse, EffectPriority, EffectSchedule};
use sample_client_core::config::SampleConfig;
use sample_client_core::features::items::{
    ItemsClientCore, ItemsEffect, ItemsEvent, ItemsRoute, ScreenLoadStatus,
    bundled_hierarchy_response,
};

fn test_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn core() -> Result<ItemsClientCore, Box<dyn std::error::Error>> {
    Ok(ItemsClientCore::new(test_config())?)
}

fn loads(effects: &[ItemsEffect]) -> Vec<&ItemsEffect> {
    effects
        .iter()
        .filter(|effect| matches!(effect, ItemsEffect::LoadScreen { .. }))
        .collect()
}

fn schedule_of(effect: &ItemsEffect) -> Result<EffectSchedule, Box<dyn std::error::Error>> {
    match effect {
        ItemsEffect::LoadScreen { schedule, .. } => Ok(schedule.clone()),
        _ => Err("expected LoadScreen effect".into()),
    }
}

fn route_of(effect: &ItemsEffect) -> Result<ItemsRoute, Box<dyn std::error::Error>> {
    match effect {
        ItemsEffect::LoadScreen { route, .. } => Ok(route.clone()),
        _ => Err("expected LoadScreen effect".into()),
    }
}

fn effect_id_of(
    effect: &ItemsEffect,
) -> Result<aid_mvvm_core::EffectId, Box<dyn std::error::Error>> {
    match effect {
        ItemsEffect::LoadScreen { effect_id, .. } => Ok(effect_id.clone()),
        _ => Err("expected LoadScreen effect".into()),
    }
}

fn request_of(
    effect: &ItemsEffect,
) -> Result<aid_mvvm_core::ApiRequest, Box<dyn std::error::Error>> {
    match effect {
        ItemsEffect::LoadScreen { request, .. } => Ok(request.clone()),
        _ => Err("expected LoadScreen effect".into()),
    }
}

fn cold_start(core: &ItemsClientCore) -> Result<Vec<ItemsEffect>, Box<dyn std::error::Error>> {
    Ok(core
        .dispatch(ItemsEvent::OpenDeepLink {
            url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
        })?
        .effects)
}

fn submit_bundled(
    core: &ItemsClientCore,
    effect: &ItemsEffect,
) -> Result<(), Box<dyn std::error::Error>> {
    let request = request_of(effect)?;
    let response = bundled_hierarchy_response(&request);
    core.submit_api_response(&request.effect_id, response)?;
    Ok(())
}

fn entry_status(
    core: &ItemsClientCore,
    route: &ItemsRoute,
) -> Result<ScreenLoadStatus, Box<dyn std::error::Error>> {
    let state = core.snapshot().state;
    for tab in &state.tabs.tabs {
        for entry in &tab.screen_entries {
            if &entry.route == route {
                return Ok(entry.status.clone());
            }
        }
    }
    Err(format!("no screen entry for {route:?}").into())
}

#[test]
fn cold_start_deepest_schedules_destination_high_and_ancestors_background()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let effects = cold_start(&core)?;
    let loads = loads(&effects);
    assert_eq!(loads.len(), 4);
    let destination = loads
        .iter()
        .find(|effect| {
            matches!(
                route_of(effect),
                Ok(ItemsRoute::CollectionItemSubDetail { .. })
            )
        })
        .ok_or("destination load missing")?;
    let destination_id = effect_id_of(destination)?;
    let destination_schedule = schedule_of(destination)?;
    assert_eq!(destination_schedule.priority, EffectPriority::High);
    assert!(destination_schedule.prerequisite_effect_ids.is_empty());
    for effect in &loads {
        if effect_id_of(effect)? == destination_id {
            continue;
        }
        let schedule = schedule_of(effect)?;
        assert_eq!(schedule.priority, EffectPriority::Background);
        assert_eq!(
            schedule.prerequisite_effect_ids,
            vec![destination_id.clone()]
        );
    }
    Ok(())
}

#[test]
fn replaced_deep_link_replaces_stack_and_cancels_stale_loads()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let _ = cold_start(&core)?;
    let outcome = core.dispatch(ItemsEvent::ReplaceDeepLink {
        url: "aid://collections/col-2/items/item-3/details/det-3".to_owned(),
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        ItemsRoute::CollectionItemSubDetail {
            collection_id: "col-2".to_owned(),
            item_id: "item-3".to_owned(),
            detail_id: "det-3".to_owned()
        }
    );
    assert!(!outcome.cancelled_effects.is_empty());
    assert_eq!(loads(&outcome.effects).len(), 4);
    Ok(())
}

#[test]
fn back_after_load_reveals_loaded_parent_without_duplicate_load()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let effects = cold_start(&core)?;
    for effect in &effects {
        submit_bundled(&core, effect)?;
    }
    let parent = ItemsRoute::CollectionItemDetail {
        collection_id: "col-1".to_owned(),
        item_id: "item-1".to_owned(),
    };
    assert!(matches!(
        entry_status(&core, &parent)?,
        ScreenLoadStatus::Loaded { .. }
    ));
    let outcome = core.dispatch(ItemsEvent::Back)?;
    assert!(loads(&outcome.effects).is_empty());
    assert_eq!(core.snapshot().state.navigation.current_route, parent);
    Ok(())
}

#[test]
fn back_before_ancestors_cancels_removed_and_promotes_revealed()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let effects = cold_start(&core)?;
    let deepest_id = effect_id_of(
        loads(&effects)
            .iter()
            .find(|effect| {
                matches!(
                    route_of(effect),
                    Ok(ItemsRoute::CollectionItemSubDetail { .. })
                )
            })
            .ok_or("destination load missing")?,
    )?;
    let outcome = core.dispatch(ItemsEvent::Back)?;
    assert!(
        outcome
            .cancelled_effects
            .iter()
            .any(|cancelled| cancelled.effect_id == deepest_id)
    );
    assert!(
        outcome.priority_changes.iter().any(|change| {
            change.priority == EffectPriority::High && change.clear_prerequisites
        })
    );
    Ok(())
}

#[test]
fn out_of_order_responses_land_only_in_owning_screen_entry()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let effects = cold_start(&core)?;
    for effect in loads(&effects).iter().rev() {
        submit_bundled(&core, effect)?;
    }
    assert!(matches!(
        entry_status(&core, &ItemsRoute::Collections)?,
        ScreenLoadStatus::Loaded { .. }
    ));
    assert!(matches!(
        entry_status(
            &core,
            &ItemsRoute::CollectionItemSubDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned(),
                detail_id: "det-1".to_owned()
            }
        )?,
        ScreenLoadStatus::Loaded { .. }
    ));
    Ok(())
}

#[test]
fn empty_error_and_retry_only_affect_that_screen() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenCollections)?;
    submit_bundled(&core, loads(&outcome.effects)[0])?;
    let outcome = core.dispatch(ItemsEvent::OpenCollection {
        collection_id: "col-empty".to_owned(),
    })?;
    submit_bundled(&core, loads(&outcome.effects)[0])?;
    assert!(matches!(
        entry_status(
            &core,
            &ItemsRoute::CollectionItems {
                collection_id: "col-empty".to_owned()
            }
        )?,
        ScreenLoadStatus::Empty
    ));
    let outcome = core.dispatch(ItemsEvent::OpenCollection {
        collection_id: "col-1".to_owned(),
    })?;
    let effect = loads(&outcome.effects)[0];
    let request = request_of(effect)?;
    core.submit_api_response(
        &request.effect_id,
        ApiResponse {
            effect_id: request.effect_id.clone(),
            status: 500,
            headers: Vec::new(),
            body: b"boom".to_vec(),
        },
    )?;
    assert!(matches!(
        entry_status(
            &core,
            &ItemsRoute::CollectionItems {
                collection_id: "col-1".to_owned()
            }
        )?,
        ScreenLoadStatus::Error { .. }
    ));
    let screen_id = match effect {
        ItemsEffect::LoadScreen { screen_id, .. } => screen_id.clone(),
        _ => return Err("expected LoadScreen".into()),
    };
    let outcome = core.dispatch(ItemsEvent::RetryScreen { screen_id })?;
    assert_eq!(loads(&outcome.effects).len(), 1);
    Ok(())
}

#[test]
fn late_result_after_back_is_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let effects = cold_start(&core)?;
    let loads = loads(&effects);
    let deepest = loads
        .iter()
        .find(|effect| {
            matches!(
                route_of(effect),
                Ok(ItemsRoute::CollectionItemSubDetail { .. })
            )
        })
        .ok_or("destination load missing")?;
    let request = request_of(deepest)?;
    let _ = core.dispatch(ItemsEvent::Back)?;
    let before = core.snapshot().state.clone();
    let outcome =
        core.submit_api_response(&request.effect_id, bundled_hierarchy_response(&request))?;
    assert!(outcome.ignored || outcome.effects.is_empty());
    assert_eq!(core.snapshot().state, before);
    Ok(())
}

#[test]
fn deep_link_focuses_existing_tab_and_opens_new_tab_with_full_stack()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let _ = cold_start(&core)?;
    let tab_count = core.snapshot().state.tabs.tabs.len();
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
    })?;
    assert_eq!(core.snapshot().state.tabs.tabs.len(), tab_count);
    assert!(loads(&outcome.effects).is_empty());
    let _ = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-2/items/item-3/details/det-3".to_owned(),
    })?;
    assert_eq!(core.snapshot().state.tabs.tabs.len(), tab_count + 1);
    assert_eq!(core.snapshot().state.navigation.active_stack.len(), 4);
    Ok(())
}

#[test]
fn close_tab_cancels_that_tabs_loads() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let _ = cold_start(&core)?;
    let tab_id = core
        .snapshot()
        .state
        .tabs
        .active_tab
        .clone()
        .ok_or("no active tab")?;
    let outcome = core.dispatch(ItemsEvent::CloseTab { tab_id })?;
    assert!(!outcome.cancelled_effects.is_empty());
    Ok(())
}

#[test]
fn save_and_restore_reloads_visible_first_then_ancestors() -> Result<(), Box<dyn std::error::Error>>
{
    let core = core()?;
    let _ = cold_start(&core)?;
    let json = core.save_tabs()?;
    let outcome = core.dispatch(ItemsEvent::RestoreTabs { json })?;
    let loads = loads(&outcome.effects);
    assert!(!loads.is_empty());
    let first_schedule = schedule_of(loads[0])?;
    assert_eq!(first_schedule.priority, EffectPriority::High);
    for effect in &loads[1..] {
        assert_eq!(schedule_of(effect)?.priority, EffectPriority::Background);
    }
    assert_eq!(core.snapshot().state.navigation.active_stack.len(), 4);
    Ok(())
}

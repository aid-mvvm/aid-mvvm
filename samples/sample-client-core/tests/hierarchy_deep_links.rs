use aid_mvvm_core::{ApiMethod, ApiRequest, EffectPriority, EffectSchedule};
use sample_client_core::config::SampleConfig;
use sample_client_core::features::items::{
    ItemsClientCore, ItemsEffect, ItemsEvent, ItemsRoute, bundled_hierarchy_response,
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

fn active_stack(core: &ItemsClientCore) -> Vec<ItemsRoute> {
    core.snapshot().state.navigation.active_stack.clone()
}

fn load_screen_effects(effects: &[ItemsEffect]) -> Vec<&ItemsEffect> {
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

fn assert_high(effect: &ItemsEffect) -> Result<(), Box<dyn std::error::Error>> {
    let schedule = schedule_of(effect)?;
    if schedule.priority != EffectPriority::High {
        return Err(format!("expected High priority, got {:?}", schedule.priority).into());
    }
    Ok(())
}

#[test]
fn deep_link_collections_reconstructs_root_stack() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections".to_owned(),
    })?;
    assert_eq!(active_stack(&core), vec![ItemsRoute::Collections]);
    assert_eq!(load_screen_effects(&outcome.effects).len(), 1);
    assert_high(load_screen_effects(&outcome.effects)[0])?;
    Ok(())
}

#[test]
fn deep_link_collection_items_reconstructs_ancestor_stack() -> Result<(), Box<dyn std::error::Error>>
{
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1".to_owned(),
    })?;
    assert_eq!(
        active_stack(&core),
        vec![
            ItemsRoute::Collections,
            ItemsRoute::CollectionItems {
                collection_id: "col-1".to_owned()
            }
        ]
    );
    assert_eq!(load_screen_effects(&outcome.effects).len(), 2);
    Ok(())
}

#[test]
fn deep_link_collection_item_detail_reconstructs_ancestor_stack()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1/items/item-1".to_owned(),
    })?;
    assert_eq!(
        active_stack(&core),
        vec![
            ItemsRoute::Collections,
            ItemsRoute::CollectionItems {
                collection_id: "col-1".to_owned()
            },
            ItemsRoute::CollectionItemDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned()
            }
        ]
    );
    assert_eq!(load_screen_effects(&outcome.effects).len(), 3);
    Ok(())
}

#[test]
fn deep_link_deepest_reconstructs_full_ancestor_stack() -> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://collections/col-1/items/item-1/details/det-1".to_owned(),
    })?;
    assert_eq!(
        active_stack(&core),
        vec![
            ItemsRoute::Collections,
            ItemsRoute::CollectionItems {
                collection_id: "col-1".to_owned()
            },
            ItemsRoute::CollectionItemDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned()
            },
            ItemsRoute::CollectionItemSubDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned(),
                detail_id: "det-1".to_owned()
            }
        ]
    );
    assert_eq!(load_screen_effects(&outcome.effects).len(), 4);
    Ok(())
}

#[test]
fn manual_downward_navigation_pushes_and_schedules_high_loads()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let steps = [
        ItemsEvent::OpenCollections,
        ItemsEvent::OpenCollection {
            collection_id: "col-1".to_owned(),
        },
        ItemsEvent::OpenCollectionItem {
            collection_id: "col-1".to_owned(),
            item_id: "item-1".to_owned(),
        },
        ItemsEvent::OpenCollectionItemDetail {
            collection_id: "col-1".to_owned(),
            item_id: "item-1".to_owned(),
            detail_id: "det-1".to_owned(),
        },
    ];
    for step in steps {
        let outcome = core.dispatch(step)?;
        let loads = load_screen_effects(&outcome.effects);
        assert_eq!(loads.len(), 1);
        assert_high(loads[0])?;
    }
    // The home tab starts on `List`, so the four hierarchical pushes
    // append to it; the last four entries are the hierarchical stack.
    assert_eq!(
        active_stack(&core),
        vec![
            ItemsRoute::List,
            ItemsRoute::Collections,
            ItemsRoute::CollectionItems {
                collection_id: "col-1".to_owned()
            },
            ItemsRoute::CollectionItemDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned()
            },
            ItemsRoute::CollectionItemSubDetail {
                collection_id: "col-1".to_owned(),
                item_id: "item-1".to_owned(),
                detail_id: "det-1".to_owned()
            },
        ]
    );
    Ok(())
}

#[test]
fn existing_list_and_detail_routes_and_deep_links_remain_intact()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://items".to_owned(),
    })?;
    assert_eq!(active_stack(&core), vec![ItemsRoute::List]);
    assert!(load_screen_effects(&outcome.effects).is_empty());
    let outcome = core.dispatch(ItemsEvent::OpenDeepLink {
        url: "aid://items/detail?id=item-1".to_owned(),
    })?;
    assert_eq!(
        core.snapshot().state.navigation.current_route,
        ItemsRoute::Detail {
            item_id: "item-1".to_owned()
        }
    );
    assert!(matches!(
        outcome.effects.first(),
        Some(ItemsEffect::FetchDetail { .. })
    ));
    Ok(())
}

#[test]
fn invalid_hierarchical_links_return_deep_link_error_without_mutating_state()
-> Result<(), Box<dyn std::error::Error>> {
    let core = core()?;
    let before = core.snapshot().state.clone();
    for url in [
        "aid://unknown/col-1",
        "aid://collections//items/item-1",
        "aid://collections/col-1/items/item-1/details/det-1/extra",
    ] {
        let result = core.dispatch(ItemsEvent::OpenDeepLink {
            url: url.to_owned(),
        });
        match result {
            Err(sample_client_core::features::items::ItemsError::DeepLink { .. }) => {}
            other => {
                return Err(format!("expected DeepLink error for {url}, got {other:?}").into());
            }
        }
        assert_eq!(core.snapshot().state, before);
    }
    Ok(())
}

#[test]
fn bundled_hierarchy_response_serves_hierarchical_paths() -> Result<(), Box<dyn std::error::Error>>
{
    let effect_id = aid_mvvm_core::EffectId {
        value: "load-screen-collections-screen-1-1".to_owned(),
    };
    let request = ApiRequest::new(effect_id, ApiMethod::Get, "/collections")?;
    let response = bundled_hierarchy_response(&request);
    assert_eq!(response.status, 200);
    assert!(String::from_utf8_lossy(&response.body).contains("col-1"));
    Ok(())
}

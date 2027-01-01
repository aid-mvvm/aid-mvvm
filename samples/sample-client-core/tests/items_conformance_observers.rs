// Covers dispatch_with_observer conformance replay and observer_queued expectations.
use sample_client_core::features::items::{ItemsEvent, home_tab_id};
use sample_client_core::items_conformance::{ItemsConformanceInput, record, replay};

fn observer_sequence() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let inputs = vec![ItemsConformanceInput::DispatchWithObserver {
        event: ItemsEvent::OpenItem {
            item_id: "item-1".to_owned(),
        },
        queued_event: ItemsEvent::SelectTab {
            tab_id: home_tab_id(),
        },
    }];
    Ok(record(None, &inputs)?)
}

#[test]
fn observer_dispatch_queues_home_tab_selection_and_replays()
-> Result<(), Box<dyn std::error::Error>> {
    let document = observer_sequence()?;
    let step = &document["steps"][0];
    if step["expected"]["observer_queued"] != serde_json::json!(true) {
        return Err("expected observer_queued to be true".into());
    }
    let tabs = step["expected"]["state"]["tabs"]["tabs"]
        .as_array()
        .ok_or("expected state.tabs.tabs to be an array")?;
    if tabs.len() < 2 {
        return Err("expected the opened item tab to exist alongside the home tab".into());
    }
    if step["expected"]["state"]["tabs"]["active_tab"]["value"] != serde_json::json!("home") {
        return Err("expected active_tab to be home".into());
    }
    if step["expected"]["navigation"]["current_route"]["kind"] != serde_json::json!("list") {
        return Err("expected navigation current_route kind to be list".into());
    }
    replay(
        &serde_json::to_string(&document)?,
        "recorded observer sequence",
    )?;
    Ok(())
}

#[test]
fn changed_observer_queued_expectation_fails() -> Result<(), Box<dyn std::error::Error>> {
    let mut document = observer_sequence()?;
    document["steps"][0]["expected"]["observer_queued"] = serde_json::json!(false);
    let mutated = serde_json::to_string(&document)?;
    match replay(&mutated, "in-memory changed observer_queued") {
        Ok(()) => Err("changed observer_queued expectation must fail".into()),
        Err(err) if err.contains("step 0") && err.contains("observer_queued") => Ok(()),
        Err(err) => Err(format!("unexpected error: {err}").into()),
    }
}

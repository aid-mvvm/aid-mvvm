// Items conformance replay tolerates omitted effect schedules and rejects mismatched non-default schedules.
use sample_client_core::SampleConfig;
use sample_client_core::items_conformance::{ItemsConformanceInput, record, replay};
use sample_client_core::features::items::ItemsEvent;

fn default_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

#[test]
fn replay_tolerates_omitted_and_rejects_mismatched_non_default_schedules()
-> Result<(), Box<dyn std::error::Error>> {
    let inputs = [ItemsConformanceInput::Event {
        event: ItemsEvent::LoadList,
    }];
    let recorded = record(Some(default_config()), &inputs)?;
    let recorded_json = serde_json::to_string(&recorded)?;
    replay(&recorded_json, "in-memory")?;
    let mut document: serde_json::Value = serde_json::from_str(&recorded_json)?;
    let steps = document
        .get_mut("steps")
        .and_then(|value| value.as_array_mut())
        .ok_or("missing steps")?;
    let first = steps.first_mut().ok_or("missing first step")?;
    let expected = first.get_mut("expected").ok_or("missing expected")?;
    expected["effect_schedules"] = serde_json::json!([
        {
            "effect_id": { "value": "effect-1" },
            "screen_id": { "value": "screen-1" },
            "priority": { "kind": "high" },
            "prerequisite_effect_ids": []
        }
    ]);
    let mutated_json = serde_json::to_string(&document)?;
    match replay(&mutated_json, "in-memory") {
        Ok(()) => Err("mismatched non-default effect_schedules must fail replay".into()),
        Err(error) if error.contains("effect_schedules") => Ok(()),
        Err(error) => Err(format!("unexpected replay error: {error}").into()),
    }
}

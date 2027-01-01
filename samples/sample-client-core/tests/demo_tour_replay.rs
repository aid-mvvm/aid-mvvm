//! Replays and validates the committed demo tour golden fixture.

use std::error::Error;
use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/demo/demo_tour.json")
}

#[test]
fn replay_committed_demo_tour_fixture_succeeds() -> Result<(), Box<dyn Error>> {
    sample_client_core::items_conformance::replay_file(&fixture_path())?;
    Ok(())
}

#[test]
fn generated_demo_tour_matches_committed_fixture() -> Result<(), Box<dyn Error>> {
    let committed = std::fs::read_to_string(fixture_path())?;
    assert_eq!(committed, sample_client_core::demo_tour::serialize()?);
    Ok(())
}

#[test]
fn demo_tour_metadata_is_valid_and_scenes_are_required() -> Result<(), Box<dyn Error>> {
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture_path())?)?;
    sample_client_core::demo_tour::validate_metadata(&document)?;
    let ids: Vec<&str> = document["scenes"]
        .as_array()
        .ok_or("scenes")?
        .iter()
        .filter_map(|scene| scene["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "loading",
            "list-and-detail",
            "back-navigation",
            "modal",
            "deep-link",
            "multi-level-deep-link",
            "empty-state",
            "error-retry",
            "stale-results",
            "desktop-tabs",
            "desktop-deep-link",
            "desktop-queued-dispatch",
            "desktop-save-restore",
            "desktop-close-tab",
        ]
    );
    Ok(())
}

#[test]
fn demo_tour_fixture_contains_intended_errors_and_ignored_results() -> Result<(), Box<dyn Error>> {
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture_path())?)?;
    let steps = document["steps"].as_array().ok_or("steps")?;
    let intended_errors = steps
        .iter()
        .filter(|step| {
            step["label"]
                .as_str()
                .is_some_and(|label| label.contains("intended error"))
                && step["expected"]["error"].is_object()
        })
        .count();
    assert!(
        intended_errors >= 2,
        "expected at least two intended errors"
    );
    let ignored = steps
        .iter()
        .filter(|step| step["expected"]["ignored"] == true)
        .count();
    assert!(ignored >= 3, "expected at least three ignored results");
    let queued = steps
        .iter()
        .any(|step| step["expected"]["observer_queued"] == true);
    assert!(queued, "expected a queued dispatch step");
    Ok(())
}

#[test]
fn stale_results_scene_contains_ignored_stale_step() -> Result<(), Box<dyn Error>> {
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture_path())?)?;
    let scene = document["scenes"]
        .as_array()
        .ok_or("scenes")?
        .iter()
        .find(|scene| scene["id"].as_str() == Some("stale-results"))
        .ok_or("stale-results scene")?;
    let start = scene["start_step"].as_u64().ok_or("start_step")? as usize;
    let end = scene["end_step"].as_u64().ok_or("end_step")? as usize;
    let steps = document["steps"].as_array().ok_or("steps")?;
    let has_stale_ignored = steps[start..end].iter().any(|step| {
        step["expected"]["ignored"] == true
            && step["label"]
                .as_str()
                .is_some_and(|label| label.contains("stale"))
    });
    assert!(
        has_stale_ignored,
        "stale-results scene must contain an ignored step whose label contains \"stale\""
    );
    Ok(())
}

#[test]
#[ignore]
fn update_demo_golden_fixtures() -> Result<(), Box<dyn Error>> {
    if std::env::var("AID_MVVM_UPDATE_GOLDENS").as_deref() != Ok("1") {
        return Err("AID_MVVM_UPDATE_GOLDENS must be set to 1 to update golden fixtures".into());
    }
    let path = fixture_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, sample_client_core::demo_tour::serialize()?)?;
    Ok(())
}

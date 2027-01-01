//! Asserts that mutated demo tour fixtures fail replay or exact-content checks.

use std::error::Error;
use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/demo/demo_tour.json")
}

fn committed_document() -> Result<serde_json::Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        fixture_path(),
    )?)?)
}

fn replay_error(mutated: &str) -> Result<String, Box<dyn Error>> {
    match sample_client_core::items_conformance::replay(mutated, "mutated") {
        Ok(()) => Err("mutated fixture must fail replay".into()),
        Err(error) => Ok(error),
    }
}

#[test]
fn replay_fails_when_step_state_is_mutated() -> Result<(), Box<dyn Error>> {
    let mut document = committed_document()?;
    let initial_state = document["initial_state"].clone();
    let steps = document["steps"].as_array_mut().ok_or("steps")?;
    if steps.len() < 2 {
        return Err("fixture needs at least two steps".into());
    }
    steps[1]["expected"]["state"] = initial_state;
    let mutated = serde_json::to_string(&document)?;
    let error = replay_error(&mutated)?;
    assert!(error.contains("step 1"), "unexpected error: {error}");
    Ok(())
}

#[test]
fn replay_fails_when_step_effects_are_mutated() -> Result<(), Box<dyn Error>> {
    let mut document = committed_document()?;
    let steps = document["steps"].as_array_mut().ok_or("steps")?;
    let index = steps
        .iter()
        .position(|step| {
            step["expected"]["effects"]
                .as_array()
                .is_some_and(|effects| !effects.is_empty())
        })
        .ok_or("no step with effects")?;
    steps[index]["expected"]["effects"] = serde_json::json!([]);
    let mutated = serde_json::to_string(&document)?;
    let error = replay_error(&mutated)?;
    assert!(
        error.contains(&format!("step {index}")),
        "unexpected error: {error}"
    );
    assert!(error.contains("effects"), "unexpected error: {error}");
    Ok(())
}

#[test]
fn replay_fails_when_ignored_expectation_is_changed() -> Result<(), Box<dyn Error>> {
    let mut document = committed_document()?;
    let steps = document["steps"].as_array_mut().ok_or("steps")?;
    let index = steps
        .iter()
        .position(|step| step["expected"]["ignored"] == true)
        .ok_or("no ignored step")?;
    steps[index]["expected"]["ignored"] = serde_json::json!(false);
    let mutated = serde_json::to_string(&document)?;
    let error = replay_error(&mutated)?;
    assert!(
        error.contains(&format!("step {index}")),
        "unexpected error: {error}"
    );
    Ok(())
}

#[test]
fn check_fails_when_metadata_is_changed() -> Result<(), Box<dyn Error>> {
    let committed = std::fs::read_to_string(fixture_path())?;
    let mutated = committed.replacen("\"tour_version\": 1", "\"tour_version\": 2", 1);
    assert_ne!(mutated, committed);
    assert!(sample_client_core::demo_tour::check(&mutated).is_err());
    Ok(())
}

#[test]
fn check_fails_when_fixture_is_changed() -> Result<(), Box<dyn Error>> {
    let committed = std::fs::read_to_string(fixture_path())?;
    assert!(sample_client_core::demo_tour::check(&format!("{committed} ")).is_err());
    Ok(())
}

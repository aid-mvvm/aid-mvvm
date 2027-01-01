//! Replay of the shared navigation transition conformance fixture.
//! Verifies generated expectations, required coverage, and variant usage.

use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/transitions/navigation_transitions.json")
}

#[test]
fn replays_committed_fixture_successfully() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string(fixture_path())?;
    let result = aid_mvvm_router::replay_transition_conformance_json(&json)?;
    let parsed: serde_json::Value = serde_json::from_str(&result)?;
    assert_eq!(parsed["ok"], true);
    assert!(parsed["cases"].as_u64().ok_or("missing cases count")? > 0);
    Ok(())
}

#[test]
fn fixture_covers_all_required_tags() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string(fixture_path())?;
    let value: serde_json::Value = serde_json::from_str(&json)?;
    let mut tags = std::collections::BTreeSet::new();
    for case in value["cases"].as_array().ok_or("missing cases array")? {
        for tag in case["covers"].as_array().ok_or("missing covers array")? {
            tags.insert(tag.as_str().ok_or("invalid coverage tag")?.to_string());
        }
    }
    for required in aid_mvvm_router::transition_fixture::REQUIRED_COVERAGE {
        assert!(tags.contains(*required), "missing coverage {required}");
    }
    Ok(())
}

#[test]
fn fixture_uses_all_transition_and_modal_variants() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string(fixture_path())?;
    let value: serde_json::Value = serde_json::from_str(&json)?;
    let mut transitions = std::collections::BTreeSet::new();
    let mut modals = std::collections::BTreeSet::new();
    for case in value["cases"].as_array().ok_or("missing cases array")? {
        if let Some(kind) = case["expected"]["transition"]["transition"]["kind"].as_str() {
            transitions.insert(kind.to_string());
        }
        if let Some(kind) = case["input"]["modal_presentation"]["kind"].as_str() {
            modals.insert(kind.to_string());
        }
        if let Some(kind) = case["expected"]["transition"]["modal_presentation"]["kind"].as_str() {
            modals.insert(kind.to_string());
        }
    }
    for kind in [
        "platform_default",
        "none",
        "slide",
        "fade",
        "scale",
        "zoom",
        "custom",
    ] {
        assert!(transitions.contains(kind), "unused transition {kind}");
    }
    for kind in [
        "sheet",
        "full_screen",
        "popover",
        "alert",
        "configured_sheet",
    ] {
        assert!(modals.contains(kind), "unused modal {kind}");
    }
    Ok(())
}

#[test]
fn replay_rejects_tampered_expected_transition() -> Result<(), Box<dyn std::error::Error>> {
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture_path())?)?;
    value["cases"][0]["expected"]["transition"]["transition"] =
        serde_json::json!({ "kind": "none" });
    let result = aid_mvvm_router::replay_transition_conformance_json(&value.to_string());
    assert!(result.is_err());
    Ok(())
}

#[test]
#[ignore]
fn update_transition_conformance_fixture() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("AID_MVVM_UPDATE_GOLDENS").ok().as_deref() != Some("1") {
        return Ok(());
    }
    let path = fixture_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, aid_mvvm_router::transition_conformance_fixture_json())?;
    Ok(())
}

mod support;

use aid_mvvm_core::testing::{
    GoldenReplayError, serialize_golden_sequence, update_golden_file, verify_golden_file,
};
use support::{
    SampleReducer, SampleState, build_success_load_sequence, fixtures_dir, next_navigation,
};

fn fixture_paths() -> Vec<std::path::PathBuf> {
    vec![
        fixtures_dir().join("success_load_sequence.json"),
        fixtures_dir().join("typed_failure_sequence.json"),
        fixtures_dir().join("stale_and_duplicate_effects_sequence.json"),
    ]
}

fn unique_temp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "aid-mvvm-golden-{}-{}.json",
        std::process::id(),
        name
    ))
}

#[test]
fn verify_golden_file_never_rewrites_checked_in_fixtures() -> Result<(), Box<dyn std::error::Error>>
{
    for path in fixture_paths() {
        let before = std::fs::read(&path)?;
        verify_golden_file(SampleReducer, &path, next_navigation)?;
        let after = std::fs::read(&path)?;
        assert_eq!(before, after);
    }
    Ok(())
}

#[test]
fn verify_golden_file_never_rewrites_mismatching_fixture() -> Result<(), Box<dyn std::error::Error>>
{
    let mut sequence = build_success_load_sequence();
    sequence.steps[0].expected.state = SampleState::initial();
    let path = unique_temp_path("mismatching");
    std::fs::write(&path, serialize_golden_sequence(&sequence)?)?;
    let before = std::fs::read(&path)?;
    let result = verify_golden_file(SampleReducer, &path, next_navigation);
    assert!(matches!(
        result,
        Err(GoldenReplayError::StepMismatch { .. })
    ));
    let after = std::fs::read(&path)?;
    assert_eq!(before, after);
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn update_golden_file_writes_only_when_explicitly_called() -> Result<(), Box<dyn std::error::Error>>
{
    let path = unique_temp_path("explicit-update");
    update_golden_file(&path, &build_success_load_sequence())?;
    verify_golden_file(SampleReducer, &path, next_navigation)?;
    let _ = std::fs::remove_file(&path);
    Ok(())
}

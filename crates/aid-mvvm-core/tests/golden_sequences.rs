mod support;

use aid_mvvm_core::testing::{
    GoldenReplayError, replay_golden_sequence, update_golden_file, verify_golden_file,
};
use support::{
    SampleNavigation, SampleReducer, SampleState, SchedulingReducer,
    build_effect_scheduling_sequence, build_stale_and_duplicate_effects_sequence,
    build_success_load_sequence, build_typed_failure_sequence, fixtures_dir, next_navigation,
    next_scheduling_navigation,
};

#[test]
fn replay_success_load_fixture_succeeds_when_checked_in() -> Result<(), Box<dyn std::error::Error>>
{
    verify_golden_file(
        SampleReducer,
        fixtures_dir().join("success_load_sequence.json"),
        next_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_typed_failure_fixture_succeeds_when_checked_in() -> Result<(), Box<dyn std::error::Error>>
{
    verify_golden_file(
        SampleReducer,
        fixtures_dir().join("typed_failure_sequence.json"),
        next_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_stale_and_duplicate_effects_fixture_succeeds_when_checked_in()
-> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        SampleReducer,
        fixtures_dir().join("stale_and_duplicate_effects_sequence.json"),
        next_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_effect_scheduling_fixture_succeeds_when_checked_in()
-> Result<(), Box<dyn std::error::Error>> {
    verify_golden_file(
        SchedulingReducer,
        fixtures_dir().join("effect_scheduling_sequence.json"),
        next_scheduling_navigation,
    )?;
    Ok(())
}

#[test]
fn replay_reports_first_differing_step_when_multiple_steps_differ()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sequence = build_success_load_sequence();
    sequence.steps[1].expected.state = SampleState::initial();
    sequence.steps[2].expected.state = SampleState::initial();
    let result = replay_golden_sequence(SampleReducer, &sequence, next_navigation);
    let Err(err) = result else {
        return Err("expected StepMismatch".into());
    };
    let message = err.to_string();
    assert!(message.contains("step 1"));
    match err {
        GoldenReplayError::StepMismatch {
            step_index,
            label,
            differing_fields,
            ..
        } => {
            assert_eq!(step_index, 1);
            assert_eq!(label.as_deref(), Some("load succeeds"));
            assert!(differing_fields.contains(&"state".to_string()));
        }
        other => return Err(format!("expected StepMismatch, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn replay_reports_navigation_mismatch_at_first_differing_step()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sequence = build_success_load_sequence();
    sequence.steps[1].expected.navigation = SampleNavigation {
        current: support::SampleRoute::Detail {
            item: "unexpected".to_string(),
        },
        stack_depth: 99,
    };
    let result = replay_golden_sequence(SampleReducer, &sequence, next_navigation);
    match result {
        Err(GoldenReplayError::StepMismatch {
            step_index,
            differing_fields,
            ..
        }) => {
            assert_eq!(step_index, 1);
            assert!(differing_fields.contains(&"navigation".to_string()));
        }
        other => return Err(format!("expected StepMismatch, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn replay_reports_effects_mismatch_at_first_differing_step()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sequence = build_success_load_sequence();
    sequence.steps[0].expected.effects.clear();
    let result = replay_golden_sequence(SampleReducer, &sequence, next_navigation);
    match result {
        Err(GoldenReplayError::StepMismatch {
            step_index,
            differing_fields,
            ..
        }) => {
            assert_eq!(step_index, 0);
            assert!(differing_fields.contains(&"effects".to_string()));
        }
        other => return Err(format!("expected StepMismatch, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn replay_rejects_unsupported_schema_version() {
    let mut sequence = build_success_load_sequence();
    sequence.schema_version = 999;
    let result = replay_golden_sequence(SampleReducer, &sequence, next_navigation);
    assert!(matches!(
        result,
        Err(GoldenReplayError::UnsupportedSchemaVersion {
            expected: 1,
            found: 999
        })
    ));
}

#[test]
#[ignore = "explicit developer command; run via scripts/update-goldens.sh"]
fn update_golden_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("AID_MVVM_UPDATE_GOLDENS").as_deref() != Ok("1") {
        return Err("AID_MVVM_UPDATE_GOLDENS must be set to 1".into());
    }
    let dir = fixtures_dir();
    update_golden_file(
        dir.join("success_load_sequence.json"),
        &build_success_load_sequence(),
    )?;
    update_golden_file(
        dir.join("typed_failure_sequence.json"),
        &build_typed_failure_sequence(),
    )?;
    update_golden_file(
        dir.join("stale_and_duplicate_effects_sequence.json"),
        &build_stale_and_duplicate_effects_sequence(),
    )?;
    update_golden_file(
        dir.join("effect_scheduling_sequence.json"),
        &build_effect_scheduling_sequence(),
    )?;
    Ok(())
}

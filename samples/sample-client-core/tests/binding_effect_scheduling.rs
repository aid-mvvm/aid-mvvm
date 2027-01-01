// Effect scheduling metadata is exposed on items dispatch outcomes.
use aid_mvvm_core::EffectPriority;
use sample_client_core::features::items::{ItemsClientCore, ItemsEvent};
use sample_client_core::SampleConfig;

fn default_config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

#[test]
fn load_list_outcome_effect_schedules_align_with_effects() -> Result<(), Box<dyn std::error::Error>> {
    let core = ItemsClientCore::new(default_config())?;
    let outcome = core.dispatch(ItemsEvent::LoadList)?;
    assert!(!outcome.effects.is_empty());
    assert_eq!(outcome.effect_schedules.len(), outcome.effects.len());
    for schedule in &outcome.effect_schedules {
        assert_eq!(schedule.priority, EffectPriority::Normal);
    }
    assert!(outcome.priority_changes.is_empty());
    Ok(())
}

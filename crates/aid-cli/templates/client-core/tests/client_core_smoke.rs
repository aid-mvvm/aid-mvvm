use __CRATE_NAME__::config::AppConfig;
use __CRATE_NAME__::engine::{update, AppEvent, AppState};
use __CRATE_NAME__::navigation::{AppRoute, NavigationState};

#[test]
fn initial_state_has_home_navigation() {
    let state = AppState {
        navigation: NavigationState::new(AppRoute::Home),
        items: Vec::new(),
        loading: false,
        active_effect_id: None,
        closed: false,
    };
    assert_eq!(state.navigation.current(), Some(&AppRoute::Home));
}

#[test]
fn config_rejects_empty_environment() {
    let config = AppConfig { api_base_url: "https://example.test".to_string(), environment: String::new() };
    assert!(config.validate().is_err());
}

#[test]
fn load_items_emits_effect() {
    let state = AppState {
        navigation: NavigationState::new(AppRoute::Home),
        items: Vec::new(),
        loading: false,
        active_effect_id: None,
        closed: false,
    };
    let transition = update(state, AppEvent::LoadItems);
    assert_eq!(transition.effects.len(), 1);
}

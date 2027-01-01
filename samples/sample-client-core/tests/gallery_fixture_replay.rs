#![allow(clippy::expect_used)]

use sample_client_core::{GalleryClientCore, GalleryEvent, GalleryState, SampleConfig};
use serde_json::{Value, json};

fn config() -> SampleConfig {
    SampleConfig {
        api_base_url: "https://example.test".to_owned(),
        environment: "test".to_owned(),
        max_items: 10,
    }
}

fn fixture_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/gallery/gallery_actions_sequence.json")
}

fn variant_name(event: &GalleryEvent) -> &'static str {
    match event {
        GalleryEvent::OpenGallery => "OpenGallery",
        GalleryEvent::CloseGallery => "CloseGallery",
        GalleryEvent::Push { .. } => "Push",
        GalleryEvent::Pop => "Pop",
        GalleryEvent::Back => "Back",
        GalleryEvent::PopToRoot => "PopToRoot",
        GalleryEvent::SlideLeading => "SlideLeading",
        GalleryEvent::SlideTrailing => "SlideTrailing",
        GalleryEvent::SlideUp => "SlideUp",
        GalleryEvent::SlideDown => "SlideDown",
        GalleryEvent::Fade => "Fade",
        GalleryEvent::Scale => "Scale",
        GalleryEvent::Sheet => "Sheet",
        GalleryEvent::FullScreen => "FullScreen",
        GalleryEvent::Popover => "Popover",
        GalleryEvent::Alert => "Alert",
        GalleryEvent::DismissModal => "DismissModal",
        GalleryEvent::DismissAllModals => "DismissAllModals",
        GalleryEvent::SwitchTab { .. } => "SwitchTab",
        GalleryEvent::OpenDocumentTab => "OpenDocumentTab",
        GalleryEvent::CloseDocumentTab { .. } => "CloseDocumentTab",
        GalleryEvent::ReorderDocumentTab { .. } => "ReorderDocumentTab",
        GalleryEvent::SelectDocumentTab { .. } => "SelectDocumentTab",
        GalleryEvent::Replace { .. } => "Replace",
        GalleryEvent::Reset { .. } => "Reset",
        GalleryEvent::ZoomWithSource => "ZoomWithSource",
        GalleryEvent::ZoomWithoutSource => "ZoomWithoutSource",
        GalleryEvent::DeepLink { .. } => "DeepLink",
        GalleryEvent::Restore { .. } => "Restore",
        GalleryEvent::CustomRegistered => "CustomRegistered",
        GalleryEvent::CustomUnregistered => "CustomUnregistered",
        GalleryEvent::PerRouteOverride => "PerRouteOverride",
        GalleryEvent::PerCommandOverride => "PerCommandOverride",
        GalleryEvent::ReturnToMenu => "ReturnToMenu",
    }
}

const ALL_VARIANTS: &[&str] = &[
    "OpenGallery",
    "CloseGallery",
    "Push",
    "Pop",
    "Back",
    "PopToRoot",
    "SlideLeading",
    "SlideTrailing",
    "SlideUp",
    "SlideDown",
    "Fade",
    "Scale",
    "Sheet",
    "FullScreen",
    "Popover",
    "Alert",
    "DismissModal",
    "DismissAllModals",
    "SwitchTab",
    "OpenDocumentTab",
    "CloseDocumentTab",
    "ReorderDocumentTab",
    "SelectDocumentTab",
    "Replace",
    "Reset",
    "ZoomWithSource",
    "ZoomWithoutSource",
    "DeepLink",
    "Restore",
    "CustomRegistered",
    "CustomUnregistered",
    "PerRouteOverride",
    "PerCommandOverride",
    "ReturnToMenu",
];

fn expected_projection(state: &GalleryState) -> Value {
    json!({
        "last_action": state.last_action,
        "open": state.open,
        "custom_registered": state.custom_registered,
        "navigation": state.navigation,
        "tabs": {
            "tabs": state.tabs.tabs.iter().map(|tab| json!({
                "id": tab.id,
                "title": tab.title,
                "pinned": tab.pinned,
                "current_route": tab.navigation.current_route,
                "last_transition": tab.navigation.last_transition,
                "outstanding_effects": tab.outstanding_effects,
            })).collect::<Vec<_>>(),
            "active_tab": state.tabs.active_tab,
            "last_transition": state.tabs.last_transition,
        },
    })
}

fn differing_fields(actual: &Value, expected: &Value) -> Vec<String> {
    let (Some(actual), Some(expected)) = (actual.as_object(), expected.as_object()) else {
        return if actual != expected {
            vec!["<root>".to_owned()]
        } else {
            Vec::new()
        };
    };
    let mut fields = Vec::new();
    for key in actual.keys().chain(expected.keys()) {
        if actual.get(key) != expected.get(key) && !fields.contains(key) {
            fields.push(key.clone());
        }
    }
    fields
}

#[test]
fn gallery_fixture_replays_and_covers_every_variant() {
    let path = fixture_path();
    let text = std::fs::read_to_string(&path).expect("read gallery fixture");
    let document: Value = serde_json::from_str(&text).expect("parse gallery fixture");
    assert_eq!(document["schema_version"], json!(1));
    assert_eq!(document["name"], json!("gallery_actions_sequence"));

    let core = GalleryClientCore::new(config()).expect("gallery core");
    let initial = core.snapshot().state;
    assert_eq!(
        serde_json::to_value(&initial).expect("serialize initial"),
        document["initial_state"],
        "initial state mismatch"
    );

    let steps = document["steps"].as_array().expect("steps");
    // Record deterministically when explicitly requested, or when any
    // step still carries the empty-object placeholder expected state
    // used for newly added step inputs. Recording writes the fixture
    // (after the missing-variant assertion below) and skips the
    // expected-state comparison for this run; a subsequent run without
    // placeholders then verifies the recorded states.
    let recording = std::env::var_os("GALLERY_RECORD_FIXTURE").is_some()
        || steps.iter().any(|step| {
            step["expected"]
                .as_object()
                .is_some_and(|expected| expected.is_empty())
        });
    let mut seen: Vec<&str> = Vec::new();
    let mut recorded: Vec<Value> = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let event: GalleryEvent =
            serde_json::from_value(step["input"].clone()).expect("parse step input");
        let name = variant_name(&event);
        if !seen.contains(&name) {
            seen.push(name);
        }
        let state = core.dispatch(event).expect("dispatch step").snapshot.state;
        let actual = expected_projection(&state);
        recorded.push(json!({
            "label": step["label"].clone(),
            "input": step["input"].clone(),
            "expected": actual.clone(),
        }));
        // When recording, skip the expected-state comparison so placeholder
        // expected states can be replaced with deterministically recorded
        // ones. The missing-variant assertion below still applies.
        if !recording {
            let fields = differing_fields(&actual, &step["expected"]);
            assert!(
                fields.is_empty(),
                "step {index} ({name}) differs in fields {fields:?}: expected {}, actual {}",
                step["expected"],
                actual
            );
        }
    }

    let missing: Vec<&&str> = ALL_VARIANTS
        .iter()
        .filter(|name| !seen.contains(name))
        .collect();
    assert!(
        missing.is_empty(),
        "fixture does not exercise variants: {missing:?}"
    );

    if recording {
        let recorded_document = json!({
            "schema_version": 1,
            "name": "gallery_actions_sequence",
            "initial_state": serde_json::to_value(&initial).expect("serialize initial"),
            "steps": recorded,
        });
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&recorded_document).expect("serialize fixture"),
        )
        .expect("write recorded fixture");
    }
}

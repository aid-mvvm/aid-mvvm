//! Generates and validates the committed demo tour golden fixture.

use aid_mvvm_core::ApiRequest;
use serde_json::{Value, json};

use crate::bundled_hierarchy_response;
use crate::features::items::ItemsEvent;
use crate::items_conformance::{ItemsConformanceInput, ItemsRecorder};

struct ItemData {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    body: &'static str,
}

const ITEMS: [ItemData; 3] = [
    ItemData {
        id: "cedar-ridge",
        title: "Cedar Ridge Trail",
        subtitle: "Alpine hike · 6.4 km",
        body: "Follow a shaded cedar trail to a ridge overlooking Mirror Lake. Allow three hours and bring water.",
    },
    ItemData {
        id: "harbor-market",
        title: "Harbor Morning Market",
        subtitle: "Food and crafts · 09:00–13:00",
        body: "Browse local bakers, fresh produce, and handmade ceramics along the old harbor.",
    },
    ItemData {
        id: "lantern-museum",
        title: "Lantern Bay Museum",
        subtitle: "Maritime history · Open daily",
        body: "Explore restored sailboats and learn how the lighthouse guided ships through Lantern Bay.",
    },
];

const ERROR_MESSAGE: &str =
    "We couldn't reach the travel guide. Check your connection and try again.";

fn item_by_id(id: &str) -> Result<&'static ItemData, String> {
    ITEMS
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("unknown item id: {id}"))
}

fn list_body() -> Value {
    json!(
        ITEMS
            .iter()
            .map(|item| json!({
                "id": item.id,
                "title": item.title,
                "subtitle": item.subtitle,
            }))
            .collect::<Vec<_>>()
    )
}

fn detail_body(item: &ItemData) -> Value {
    json!({
        "id": item.id,
        "title": item.title,
        "subtitle": item.subtitle,
        "body": item.body,
    })
}

fn input_from_json(value: Value) -> Result<ItemsConformanceInput, String> {
    serde_json::from_value(value).map_err(|e| format!("invalid conformance input JSON: {e}"))
}

fn event_input(value: Value) -> Result<ItemsConformanceInput, String> {
    let event: ItemsEvent =
        serde_json::from_value(value).map_err(|e| format!("invalid event JSON: {e}"))?;
    Ok(ItemsConformanceInput::Event { event })
}

fn api_response_input(effect_id: Value, body: Value) -> Result<ItemsConformanceInput, String> {
    let bytes = serde_json::to_vec(&body).map_err(|e| format!("failed to encode body: {e}"))?;
    input_from_json(json!({
        "kind": "api_response",
        "effect_id": effect_id,
        "response": {
            "effect_id": effect_id,
            "status": 200,
            "headers": [],
            "body": bytes,
        },
    }))
}

fn effect_result_input(effect_id: Value, event: Value) -> Result<ItemsConformanceInput, String> {
    input_from_json(json!({
        "kind": "effect_result",
        "effect_id": effect_id,
        "event": event,
    }))
}

fn find_value(value: &Value, key: &str) -> Option<Value> {
    match value {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                return Some(found.clone());
            }
            map.values().find_map(|child| find_value(child, key))
        }
        Value::Array(items) => items.iter().find_map(|child| find_value(child, key)),
        _ => None,
    }
}

fn find_string(value: &Value, key: &str) -> Option<String> {
    find_value(value, key).and_then(|found| found.as_str().map(str::to_owned))
}

fn effect_ids(expected: &Value) -> Vec<Value> {
    expected
        .get("effects")
        .and_then(Value::as_array)
        .map(|effects| {
            effects
                .iter()
                .filter_map(|effect| find_value(effect, "effect_id"))
                .collect()
        })
        .unwrap_or_default()
}

fn first_effect_id(expected: &Value) -> Result<Value, String> {
    effect_ids(expected)
        .into_iter()
        .next()
        .ok_or_else(|| "expected at least one emitted effect".to_string())
}

fn has_error(expected: &Value) -> bool {
    expected.get("error").is_some_and(|value| !value.is_null())
}

fn is_ignored(expected: &Value) -> bool {
    expected.get("ignored").and_then(Value::as_bool) == Some(true)
}

fn push_checked(
    recorder: &mut ItemsRecorder,
    label: &str,
    input: ItemsConformanceInput,
    intended_error: bool,
) -> Result<Value, String> {
    let expected = recorder.push(label, input)?;
    if has_error(&expected) && !intended_error {
        return Err(format!(
            "unexpected error at step {} ({label}): {:?}",
            recorder.len().saturating_sub(1),
            expected.get("error")
        ));
    }
    Ok(expected)
}

fn push_intended_error(
    recorder: &mut ItemsRecorder,
    label: &str,
    input: ItemsConformanceInput,
) -> Result<Value, String> {
    let expected = push_checked(recorder, label, input, true)?;
    if !has_error(&expected) {
        return Err(format!("expected an intended error at {label}"));
    }
    Ok(expected)
}

fn push_ignored(
    recorder: &mut ItemsRecorder,
    label: &str,
    input: ItemsConformanceInput,
) -> Result<Value, String> {
    let expected = push_checked(recorder, label, input, false)?;
    if !is_ignored(&expected) {
        return Err(format!("expected step {label} to be ignored"));
    }
    Ok(expected)
}

fn deliver_list(
    recorder: &mut ItemsRecorder,
    label: &str,
    effect_id: Value,
) -> Result<Value, String> {
    push_checked(
        recorder,
        label,
        api_response_input(effect_id, list_body())?,
        false,
    )
}

fn deliver_detail(
    recorder: &mut ItemsRecorder,
    label: &str,
    effect_id: Value,
    item_id: &str,
) -> Result<Value, String> {
    let item = item_by_id(item_id)?;
    push_checked(
        recorder,
        label,
        api_response_input(effect_id, detail_body(item))?,
        false,
    )
}

fn deliver_detail_if_pending(
    recorder: &mut ItemsRecorder,
    label: &str,
    expected: &Value,
    item_id: &str,
) -> Result<(), String> {
    if let Some(effect_id) = effect_ids(expected).into_iter().next() {
        deliver_detail(recorder, label, effect_id, item_id)?;
    }
    Ok(())
}

fn load_screen_effects(expected: &Value) -> Result<Vec<Value>, String> {
    let effects = expected
        .get("effects")
        .and_then(Value::as_array)
        .ok_or_else(|| "expected effects array".to_string())?;
    let load_screen: Vec<Value> = effects
        .iter()
        .filter(|effect| effect.get("kind").and_then(Value::as_str) == Some("load_screen"))
        .cloned()
        .collect();
    if load_screen.len() != 4 {
        return Err(format!(
            "expected 4 LoadScreen effects, found {}",
            load_screen.len()
        ));
    }
    Ok(load_screen)
}

fn deliver_hierarchy_effect(
    recorder: &mut ItemsRecorder,
    label: &str,
    effect: &Value,
) -> Result<Value, String> {
    let request_value = effect
        .get("request")
        .cloned()
        .ok_or_else(|| "LoadScreen effect has no request".to_string())?;
    let request: ApiRequest = serde_json::from_value(request_value)
        .map_err(|e| format!("invalid LoadScreen request: {e}"))?;
    let effect_id = effect
        .get("effect_id")
        .cloned()
        .ok_or_else(|| "LoadScreen effect has no effect_id".to_string())?;
    let response = bundled_hierarchy_response(&request);
    let response_value = serde_json::to_value(&response)
        .map_err(|e| format!("failed to serialize hierarchy response: {e}"))?;
    push_checked(
        recorder,
        label,
        input_from_json(json!({
            "kind": "api_response",
            "effect_id": effect_id,
            "response": response_value,
        }))?,
        false,
    )
}

fn open_item(recorder: &mut ItemsRecorder, label: &str, item_id: &str) -> Result<Value, String> {
    push_checked(
        recorder,
        label,
        event_input(json!({ "kind": "open_item", "item_id": item_id }))?,
        false,
    )
}

fn select_tab(recorder: &mut ItemsRecorder, label: &str, tab_id: &str) -> Result<Value, String> {
    push_checked(
        recorder,
        label,
        event_input(json!({ "kind": "select_tab", "tab_id": { "value": tab_id } }))?,
        false,
    )
}

fn checkpoint(checkpoints: &mut Vec<Value>, step: usize, id: &str, caption: &str) {
    checkpoints.push(json!({ "id": id, "step": step, "caption": caption }));
}

fn last_step(recorder: &ItemsRecorder) -> usize {
    recorder.len().saturating_sub(1)
}

struct SceneValue {
    id: &'static str,
    title: &'static str,
    explanation: &'static str,
    start_step: usize,
    end_step: usize,
    platforms: Value,
    omitted_platforms: Value,
    accessibility_ids: Value,
    checkpoints: Vec<Value>,
}

fn scene_value(scene: SceneValue) -> Value {
    json!({
        "id": scene.id,
        "title": scene.title,
        "explanation": scene.explanation,
        "start_step": scene.start_step,
        "end_step": scene.end_step,
        "platforms": scene.platforms,
        "omitted_platforms": scene.omitted_platforms,
        "accessibility_ids": scene.accessibility_ids,
        "checkpoints": scene.checkpoints,
    })
}

fn common_platforms() -> Value {
    json!(["ios", "android", "macos", "web"])
}

fn desktop_omitted() -> Value {
    json!({
        "ios": "iOS shows the common navigation flow rather than desktop document tabs.",
        "android": "Android shows the common navigation flow rather than desktop document tabs.",
        "web": "Web shows the common navigation flow rather than desktop document tabs."
    })
}

fn deliver_restore_effects(recorder: &mut ItemsRecorder, expected: &Value) -> Result<(), String> {
    let effects = expected
        .get("effects")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let fallback = ["cedar-ridge", "harbor-market", "lantern-museum"];
    for (index, effect) in effects.iter().enumerate() {
        let Some(effect_id) = find_value(effect, "effect_id") else {
            continue;
        };
        let item_id = find_string(effect, "item_id").unwrap_or_else(|| {
            fallback
                .get(index)
                .copied()
                .unwrap_or("cedar-ridge")
                .to_owned()
        });
        // LoadScreen effects (including restored hierarchy screens from
        // the multi-level deep link) must be answered from the bundled
        // hierarchy dataset via their request, regardless of any
        // `item_id` present in the route/request. Only non-LoadScreen
        // effects for known travel-guide items use the detail body.
        if effect.get("kind").and_then(Value::as_str) == Some("load_screen") {
            deliver_hierarchy_effect(
                recorder,
                &format!("desktop-save-restore: deliver restored hierarchy detail for {item_id}"),
                effect,
            )?;
        } else if item_by_id(&item_id).is_ok() {
            deliver_detail(
                recorder,
                &format!("desktop-save-restore: deliver restored detail for {item_id}"),
                effect_id,
                &item_id,
            )?;
        } else {
            deliver_hierarchy_effect(
                recorder,
                &format!("desktop-save-restore: deliver restored hierarchy detail for {item_id}"),
                effect,
            )?;
        }
    }
    Ok(())
}

pub fn generate() -> Result<Value, String> {
    let mut recorder = ItemsRecorder::new()?;
    let mut scenes: Vec<Value> = Vec::new();

    // a. loading
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "loading: load list",
        event_input(json!({ "kind": "load_list" }))?,
        false,
    )?;
    let list_effect = first_effect_id(&expected)?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "loading",
        "Loading the travel guide list.",
    );
    scenes.push(scene_value(SceneValue {
        id: "loading",
        title: "Loading the guide",
        explanation: "The list starts loading when the tour opens.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({ "List": "demo.items.list", "Retry": "demo.items.retry" }),
        checkpoints,
    }));

    // b. list-and-detail
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    deliver_list(
        &mut recorder,
        "list-and-detail: deliver list",
        list_effect.clone(),
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "list",
        "The three weekend trips are listed.",
    );
    let expected = open_item(
        &mut recorder,
        "list-and-detail: open cedar-ridge",
        "cedar-ridge",
    )?;
    let detail_effect = first_effect_id(&expected)?;
    deliver_detail(
        &mut recorder,
        "list-and-detail: deliver cedar-ridge detail",
        detail_effect,
        "cedar-ridge",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "detail",
        "Cedar Ridge Trail details are shown.",
    );
    select_tab(
        &mut recorder,
        "list-and-detail: return home by selecting home",
        "home",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "home",
        "Selecting Home returns to the list.",
    );
    scenes.push(scene_value(SceneValue {
        id: "list-and-detail",
        title: "List and detail",
        explanation: "Open a trip from the list to read its details, then return Home.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({
            "List": "demo.items.list",
            "Cedar Ridge Trail": "demo.items.item.cedar-ridge",
            "Home tab": "demo.tabs.home",
            "Back": "demo.navigation.back",
            "Home": "demo.navigation.home"
        }),
        checkpoints,
    }));

    // c. back-navigation
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    push_checked(
        &mut recorder,
        "back-navigation: push cedar-ridge route",
        event_input(json!({
            "kind": "navigate",
            "action": { "kind": "push", "route": { "kind": "detail", "item_id": "cedar-ridge" } }
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "pushed-cedar",
        "Cedar Ridge is pushed onto the stack.",
    );
    push_checked(
        &mut recorder,
        "back-navigation: push harbor-market route",
        event_input(json!({
            "kind": "navigate",
            "action": { "kind": "push", "route": { "kind": "detail", "item_id": "harbor-market" } }
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "pushed-harbor",
        "Harbor Morning Market is pushed on top.",
    );
    push_checked(
        &mut recorder,
        "back-navigation: go back to cedar-ridge",
        event_input(json!({ "kind": "back" }))?,
        false,
    )?;
    push_checked(
        &mut recorder,
        "back-navigation: go back to home",
        event_input(json!({ "kind": "back" }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "home",
        "Two Back actions return Home.",
    );
    let expected = open_item(
        &mut recorder,
        "back-navigation: open cedar-ridge",
        "cedar-ridge",
    )?;
    let detail_effect = first_effect_id(&expected)?;
    deliver_detail(
        &mut recorder,
        "back-navigation: deliver cedar-ridge detail",
        detail_effect,
        "cedar-ridge",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "detail",
        "Cedar Ridge detail is open again.",
    );
    push_intended_error(
        &mut recorder,
        "back-navigation: back on detail root (intended error)",
        event_input(json!({ "kind": "back" }))?,
    )?;
    select_tab(
        &mut recorder,
        "back-navigation: return home after rejected back",
        "home",
    )?;
    scenes.push(scene_value(SceneValue {
        id: "back-navigation",
        title: "Back navigation",
        explanation: "Back pops pushed routes, but a detail tab root cannot be popped.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({
            "Back": "demo.navigation.back",
            "Home": "demo.navigation.home",
            "Cedar Ridge Trail": "demo.items.item.cedar-ridge",
            "Harbor Morning Market": "demo.items.item.harbor-market",
            "Home tab": "demo.tabs.home"
        }),
        checkpoints,
    }));

    // d. modal
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    push_checked(
        &mut recorder,
        "modal: present sheet modal",
        event_input(json!({
            "kind": "navigate",
            "action": { "kind": "present_modal", "route": { "kind": "list" }, "presentation": { "kind": "sheet" } }
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "modal",
        "A sheet modal presents the list.",
    );
    push_checked(
        &mut recorder,
        "modal: dismiss modal",
        event_input(json!({
            "kind": "navigate",
            "action": { "kind": "dismiss_modal" }
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "dismissed",
        "Dismissing the modal returns to the previous screen.",
    );
    scenes.push(scene_value(SceneValue {
        id: "modal",
        title: "Modal sheet",
        explanation: "Present a sheet modal and dismiss it to return.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({ "Modal": "demo.modal", "Dismiss modal": "demo.modal.dismiss", "List": "demo.items.list" }),
        checkpoints,
    }));

    // e. deep-link
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "deep-link: open harbor-market detail",
        event_input(json!({
            "kind": "open_deep_link",
            "url": "aid://items/detail?id=harbor-market"
        }))?,
        false,
    )?;
    deliver_detail_if_pending(
        &mut recorder,
        "deep-link: deliver harbor-market detail",
        &expected,
        "harbor-market",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "detail",
        "The deep link opens Harbor Morning Market.",
    );
    push_checked(
        &mut recorder,
        "deep-link: open home",
        event_input(json!({
            "kind": "open_deep_link",
            "url": "aid://items"
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "home",
        "The home deep link returns to the list.",
    );
    scenes.push(scene_value(SceneValue {
        id: "deep-link",
        title: "Deep links",
        explanation: "Deep links open a trip detail or return Home.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({
            "Harbor Morning Market": "demo.items.item.harbor-market",
            "Home": "demo.navigation.home",
            "List": "demo.items.list"
        }),
        checkpoints,
    }));

    // f. multi-level-deep-link
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "multi-level-deep-link: open deepest hierarchical deep link",
        event_input(json!({
            "kind": "open_deep_link",
            "url": "aid-sample://collections/col-1/items/item-1/details/det-1"
        }))?,
        false,
    )?;
    let effects = load_screen_effects(&expected)?;
    deliver_hierarchy_effect(
        &mut recorder,
        "multi-level-deep-link: deliver destination detail",
        &effects[0],
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "multi-level-deep-link-destination",
        "The deepest detail screen is loaded from the multi-level deep link.",
    );
    for (index, effect) in effects.iter().skip(1).enumerate() {
        deliver_hierarchy_effect(
            &mut recorder,
            &format!("multi-level-deep-link: deliver ancestor {index}"),
            effect,
        )?;
    }
    push_checked(
        &mut recorder,
        "multi-level-deep-link: go back to parent ancestor",
        event_input(json!({ "kind": "back" }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "multi-level-deep-link-ancestor",
        "Back reveals the preloaded parent ancestor screen.",
    );
    scenes.push(scene_value(SceneValue {
        id: "multi-level-deep-link",
        title: "Multi-level deep link",
        explanation: "A deep link to the deepest hierarchical screen preloads its ancestors, so Back reveals a loaded parent.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({
            "destination": "demo.hierarchy.destination",
            "ancestor": "demo.hierarchy.ancestor",
            "back": "demo.hierarchy.back"
        }),
        checkpoints,
    }));

    // g. empty-state
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "empty-state: load list",
        event_input(json!({ "kind": "load_list" }))?,
        false,
    )?;
    let effect_id = first_effect_id(&expected)?;
    push_checked(
        &mut recorder,
        "empty-state: deliver empty list",
        api_response_input(effect_id, json!([]))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "empty",
        "An empty list shows the empty state.",
    );
    let expected = push_checked(
        &mut recorder,
        "empty-state: refresh list",
        event_input(json!({ "kind": "load_list" }))?,
        false,
    )?;
    let effect_id = first_effect_id(&expected)?;
    deliver_list(&mut recorder, "empty-state: deliver full list", effect_id)?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "refreshed",
        "Refreshing restores the full list.",
    );
    scenes.push(scene_value(SceneValue {
        id: "empty-state",
        title: "Empty state",
        explanation: "An empty result shows the empty state until a refresh succeeds.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({ "List": "demo.items.list", "Retry": "demo.items.retry" }),
        checkpoints,
    }));

    // g. error-retry
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "error-retry: load list",
        event_input(json!({ "kind": "load_list" }))?,
        false,
    )?;
    let effect_id = first_effect_id(&expected)?;
    push_checked(
        &mut recorder,
        "error-retry: deliver list failure",
        effect_result_input(
            effect_id,
            json!({
                "kind": "list_load_failed",
                "message": ERROR_MESSAGE
            }),
        )?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "list-error",
        "A failed load shows a retryable error.",
    );
    let expected = push_checked(
        &mut recorder,
        "error-retry: retry load list",
        event_input(json!({ "kind": "load_list" }))?,
        false,
    )?;
    let effect_id = first_effect_id(&expected)?;
    deliver_list(
        &mut recorder,
        "error-retry: deliver list after retry",
        effect_id,
    )?;
    let expected = open_item(
        &mut recorder,
        "error-retry: open lantern-museum",
        "lantern-museum",
    )?;
    let effect_id = first_effect_id(&expected)?;
    push_checked(
        &mut recorder,
        "error-retry: deliver detail failure",
        effect_result_input(
            effect_id,
            json!({
                "kind": "detail_load_failed",
                "item_id": "lantern-museum",
                "message": ERROR_MESSAGE
            }),
        )?,
        false,
    )?;
    let expected = push_checked(
        &mut recorder,
        "error-retry: retry load detail",
        event_input(json!({
            "kind": "load_detail",
            "item_id": "lantern-museum"
        }))?,
        false,
    )?;
    let effect_id = first_effect_id(&expected)?;
    deliver_detail(
        &mut recorder,
        "error-retry: deliver lantern-museum detail",
        effect_id,
        "lantern-museum",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "detail",
        "Retrying the detail load succeeds.",
    );
    select_tab(&mut recorder, "error-retry: return home", "home")?;
    scenes.push(scene_value(SceneValue {
        id: "error-retry",
        title: "Error and retry",
        explanation: "Failed loads show a friendly error and succeed on retry.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({
            "List": "demo.items.list",
            "Retry": "demo.items.retry",
            "Lantern Bay Museum": "demo.items.item.lantern-museum"
        }),
        checkpoints,
    }));

    // h. stale-results
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = open_item(
        &mut recorder,
        "stale-results: open lantern-museum",
        "lantern-museum",
    )?;
    let detail_effect = first_effect_id(&expected)?;
    deliver_detail(
        &mut recorder,
        "stale-results: deliver lantern-museum detail",
        detail_effect.clone(),
        "lantern-museum",
    )?;
    push_ignored(
        &mut recorder,
        "stale-results: duplicate detail response (ignored)",
        api_response_input(detail_effect, detail_body(item_by_id("lantern-museum")?))?,
    )?;
    select_tab(&mut recorder, "stale-results: select home", "home")?;
    let expected = open_item(
        &mut recorder,
        "stale-results: open cedar-ridge",
        "cedar-ridge",
    )?;
    let old_effect = first_effect_id(&expected)?;
    push_checked(
        &mut recorder,
        "stale-results: close cedar-ridge",
        event_input(json!({
            "kind": "close_tab",
            "tab_id": { "value": "item:cedar-ridge" }
        }))?,
        false,
    )?;
    let expected = open_item(
        &mut recorder,
        "stale-results: reopen cedar-ridge",
        "cedar-ridge",
    )?;
    let new_effect = first_effect_id(&expected)?;
    deliver_detail(
        &mut recorder,
        "stale-results: deliver cedar-ridge detail after reopening",
        new_effect,
        "cedar-ridge",
    )?;
    push_ignored(
        &mut recorder,
        "stale-results: stale cedar-ridge response after reopening (ignored)",
        api_response_input(old_effect, detail_body(item_by_id("cedar-ridge")?))?,
    )?;
    select_tab(
        &mut recorder,
        "stale-results: select home after stale response",
        "home",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "current",
        "Late and duplicate responses leave the current screen unchanged.",
    );
    scenes.push(scene_value(SceneValue {
        id: "stale-results",
        title: "Stale results",
        explanation: "The app ignores duplicate responses and late responses from a trip you already closed.",
        start_step: start,
        end_step: recorder.len(),
        platforms: common_platforms(),
        omitted_platforms: json!({}),
        accessibility_ids: json!({ "List": "demo.items.list", "Cedar Ridge Trail": "demo.items.item.cedar-ridge", "Lantern Bay Museum": "demo.items.item.lantern-museum" }),
        checkpoints,
    }));

    // i. desktop-tabs
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    select_tab(&mut recorder, "desktop-tabs: select home", "home")?;
    push_intended_error(
        &mut recorder,
        "desktop-tabs: close pinned home (intended error)",
        event_input(json!({
            "kind": "close_tab",
            "tab_id": { "value": "home" }
        }))?,
    )?;
    for item_id in ["cedar-ridge", "harbor-market", "lantern-museum"] {
        let expected = open_item(
            &mut recorder,
            &format!("desktop-tabs: open {item_id}"),
            item_id,
        )?;
        let effect_id = first_effect_id(&expected)?;
        deliver_detail(
            &mut recorder,
            &format!("desktop-tabs: deliver {item_id} detail"),
            effect_id,
            item_id,
        )?;
    }
    select_tab(
        &mut recorder,
        "desktop-tabs: switch to cedar-ridge",
        "item:cedar-ridge",
    )?;
    select_tab(
        &mut recorder,
        "desktop-tabs: switch to harbor-market",
        "item:harbor-market",
    )?;
    select_tab(
        &mut recorder,
        "desktop-tabs: switch to lantern-museum",
        "item:lantern-museum",
    )?;
    push_checked(
        &mut recorder,
        "desktop-tabs: reorder lantern-museum to index 1",
        event_input(json!({
            "kind": "reorder_tab",
            "tab_id": { "value": "item:lantern-museum" },
            "to_index": 1
        }))?,
        false,
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "reordered",
        "Lantern Bay is second and Home remains first.",
    );
    scenes.push(scene_value(SceneValue {
        id: "desktop-tabs",
        title: "Desktop tabs",
        explanation: "Open trips as document tabs, switch between them, and reorder them.",
        start_step: start,
        end_step: recorder.len(),
        platforms: json!(["macos"]),
        omitted_platforms: desktop_omitted(),
        accessibility_ids: json!({
            "Home tab": "demo.tabs.home",
            "Cedar Ridge tab": "demo.tabs.cedar-ridge",
            "Harbor Market tab": "demo.tabs.harbor-market",
            "Lantern Museum tab": "demo.tabs.lantern-museum"
        }),
        checkpoints,
    }));

    // j. desktop-deep-link
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "desktop-deep-link: open harbor-market deep link",
        event_input(json!({
            "kind": "open_deep_link",
            "url": "aid://items/detail?id=harbor-market"
        }))?,
        false,
    )?;
    deliver_detail_if_pending(
        &mut recorder,
        "desktop-deep-link: deliver harbor-market detail",
        &expected,
        "harbor-market",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "focused",
        "The existing Harbor tab is focused without duplicating it.",
    );
    scenes.push(scene_value(SceneValue {
        id: "desktop-deep-link",
        title: "Desktop deep link",
        explanation: "A deep link focuses an already open document tab.",
        start_step: start,
        end_step: recorder.len(),
        platforms: json!(["macos"]),
        omitted_platforms: desktop_omitted(),
        accessibility_ids: json!({ "Harbor Market tab": "demo.tabs.harbor-market", "Harbor Morning Market": "demo.items.item.harbor-market" }),
        checkpoints,
    }));

    // k. desktop-queued-dispatch
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = push_checked(
        &mut recorder,
        "desktop-queued-dispatch: open cedar-ridge with queued home selection",
        input_from_json(json!({
            "kind": "dispatch_with_observer",
            "event": { "kind": "open_item", "item_id": "cedar-ridge" },
            "queued_event": { "kind": "select_tab", "tab_id": { "value": "home" } }
        }))?,
        false,
    )?;
    if expected.get("observer_queued").and_then(Value::as_bool) != Some(true) {
        return Err("desktop-queued-dispatch: observer event was not queued".to_string());
    }
    deliver_detail_if_pending(
        &mut recorder,
        "desktop-queued-dispatch: deliver cedar-ridge detail",
        &expected,
        "cedar-ridge",
    )?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "queued",
        "The queued Home selection returns to the list after Cedar Ridge opens.",
    );
    scenes.push(scene_value(SceneValue {
        id: "desktop-queued-dispatch",
        title: "Queued dispatch",
        explanation: "A dispatch made while another is in flight is queued.",
        start_step: start,
        end_step: recorder.len(),
        platforms: json!(["macos"]),
        omitted_platforms: desktop_omitted(),
        accessibility_ids: json!({ "Cedar Ridge tab": "demo.tabs.cedar-ridge", "Home tab": "demo.tabs.home" }),
        checkpoints,
    }));

    // l. desktop-save-restore
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let _pending = open_item(
        &mut recorder,
        "desktop-save-restore: open harbor-market",
        "harbor-market",
    )?;
    push_checked(
        &mut recorder,
        "desktop-save-restore: save tabs",
        input_from_json(json!({ "kind": "save_tabs" }))?,
        false,
    )?;
    push_checked(
        &mut recorder,
        "desktop-save-restore: close cedar-ridge",
        event_input(json!({
            "kind": "close_tab",
            "tab_id": { "value": "item:cedar-ridge" }
        }))?,
        false,
    )?;
    let expected = push_checked(
        &mut recorder,
        "desktop-save-restore: restore saved tabs",
        input_from_json(json!({ "kind": "restore_saved_tabs" }))?,
        false,
    )?;
    deliver_restore_effects(&mut recorder, &expected)?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "restored",
        "The saved tab workspace is restored.",
    );
    scenes.push(scene_value(SceneValue {
        id: "desktop-save-restore",
        title: "Save and restore tabs",
        explanation: "Save the tab workspace, close a tab, and restore the saved workspace.",
        start_step: start,
        end_step: recorder.len(),
        platforms: json!(["macos"]),
        omitted_platforms: desktop_omitted(),
        accessibility_ids: json!({
            "Home tab": "demo.tabs.home",
            "Cedar Ridge tab": "demo.tabs.cedar-ridge",
            "Harbor Market tab": "demo.tabs.harbor-market",
            "Lantern Museum tab": "demo.tabs.lantern-museum"
        }),
        checkpoints,
    }));

    // m. desktop-close-tab
    let start = recorder.len();
    let mut checkpoints = Vec::new();
    let expected = open_item(
        &mut recorder,
        "desktop-close-tab: open lantern-museum",
        "lantern-museum",
    )?;
    let effect_id = first_effect_id(&expected)?;
    let closed = push_checked(
        &mut recorder,
        "desktop-close-tab: close lantern-museum",
        event_input(json!({
            "kind": "close_tab",
            "tab_id": { "value": "item:lantern-museum" }
        }))?,
        false,
    )?;
    let cancelled_empty = closed
        .get("cancelled_effects")
        .and_then(Value::as_array)
        .is_some_and(|items| items.is_empty());
    if cancelled_empty || closed.get("cancelled_effects").is_none() {
        return Err("desktop-close-tab: closing a pending tab did not cancel effects".to_string());
    }
    push_ignored(
        &mut recorder,
        "desktop-close-tab: late detail response (ignored)",
        api_response_input(effect_id, detail_body(item_by_id("lantern-museum")?))?,
    )?;
    select_tab(&mut recorder, "desktop-close-tab: select home", "home")?;
    checkpoint(
        &mut checkpoints,
        last_step(&recorder),
        "final",
        "Closing a pending tab cancels its load and late results are ignored.",
    );
    scenes.push(scene_value(SceneValue {
        id: "desktop-close-tab",
        title: "Closing a pending tab",
        explanation: "Closing a tab cancels its pending load.",
        start_step: start,
        end_step: recorder.len(),
        platforms: json!(["macos"]),
        omitted_platforms: desktop_omitted(),
        accessibility_ids: json!({ "Lantern Museum tab": "demo.tabs.lantern-museum", "Home tab": "demo.tabs.home" }),
        checkpoints,
    }));

    let mut document = recorder.into_document()?;
    document["tour_version"] = json!(1);
    document["media_manifest"] = json!({
        "manifest_version": 1,
        "themes": ["light", "dark"],
        "screenshot_extension": ".png",
        "screenshot_filename_pattern": "{platform}-{scene_id}-{checkpoint_id}-{theme}.png",
        "video_filename_pattern": "{platform}-demo-tour.mp4",
        "video_min_duration_seconds": 20,
        "video_max_duration_seconds": 40,
        "required_fields": [
            "manifest_version",
            "tour_version",
            "framework_commit",
            "capturing_repository_commit",
            "screenshots",
            "videos"
        ]
    });
    document["scenes"] = json!(scenes);
    if let Some(steps) = document.get("steps").and_then(Value::as_array) {
        for (index, step) in steps.iter().enumerate() {
            let label = step.get("label").and_then(Value::as_str).unwrap_or("");
            if has_error(step.get("expected").unwrap_or(&Value::Null))
                && !label.contains("intended error")
            {
                return Err(format!("unexpected error at step {index} ({label})"));
            }
        }
    }
    validate_metadata(&document)?;
    Ok(document)
}

pub fn serialize() -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(&generate()?)
        .map_err(|e| format!("failed to serialize demo tour: {e}"))?;
    text.push('\n');
    Ok(text)
}

pub fn check(committed: &str) -> Result<(), String> {
    if committed != serialize()?.as_str() {
        return Err("committed demo tour fixture does not match generated content".to_string());
    }
    Ok(())
}

pub fn validate_metadata(document: &Value) -> Result<(), String> {
    if document.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err("demo tour schema_version must be 1".to_string());
    }
    if document.get("tour_version").and_then(Value::as_u64) != Some(1) {
        return Err("demo tour tour_version must be 1".to_string());
    }
    let steps = document
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| "demo tour steps must be an array".to_string())?;
    let scenes = document
        .get("scenes")
        .and_then(Value::as_array)
        .ok_or_else(|| "demo tour scenes must be an array".to_string())?;
    if scenes.is_empty() {
        return Err("demo tour must contain at least one scene".to_string());
    }
    let all_platforms = ["ios", "android", "macos", "web"];
    let mut seen_ids: Vec<&str> = Vec::new();
    let mut expected_start = 0usize;
    for scene in scenes {
        let id = scene
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "scene id must be a string".to_string())?;
        if id.is_empty() || id != id.to_lowercase() || id.contains(' ') {
            return Err(format!("scene id must be lowercase kebab-case: {id}"));
        }
        if seen_ids.contains(&id) {
            return Err(format!("duplicate scene id: {id}"));
        }
        seen_ids.push(id);
        for field in ["title", "explanation"] {
            let value = scene.get(field).and_then(Value::as_str).unwrap_or("");
            if value.trim().is_empty() {
                return Err(format!("scene {id} must have a non-empty {field}"));
            }
        }
        let start = scene
            .get("start_step")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("scene {id} start_step must be a number"))?
            as usize;
        let end = scene
            .get("end_step")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("scene {id} end_step must be a number"))?
            as usize;
        if start != expected_start || end <= start || end > steps.len() {
            return Err(format!(
                "scene {id} range {start}..{end} is not contiguous and non-empty"
            ));
        }
        expected_start = end;
        let accessibility = scene
            .get("accessibility_ids")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("scene {id} accessibility_ids must be an object"))?;
        if accessibility.is_empty() {
            return Err(format!("scene {id} must have accessibility ids"));
        }
        for (name, identifier) in accessibility {
            if name.is_empty()
                || identifier
                    .as_str()
                    .is_none_or(|value| value.is_empty() || !value.starts_with("demo."))
            {
                return Err(format!(
                    "scene {id} has an invalid accessibility id for {name}"
                ));
            }
        }
        let checkpoints = scene
            .get("checkpoints")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("scene {id} checkpoints must be an array"))?;
        if checkpoints.is_empty() {
            return Err(format!("scene {id} must have at least one checkpoint"));
        }
        for checkpoint in checkpoints {
            let step = checkpoint
                .get("step")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("scene {id} checkpoint step must be a number"))?
                as usize;
            if step < start || step >= end {
                return Err(format!(
                    "scene {id} checkpoint step {step} is outside its range"
                ));
            }
            if checkpoint
                .get("id")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
                || checkpoint
                    .get("caption")
                    .and_then(Value::as_str)
                    .is_none_or(|value| value.trim().is_empty())
            {
                return Err(format!("scene {id} checkpoint must have an id and caption"));
            }
        }
        let platforms = scene
            .get("platforms")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("scene {id} platforms must be an array"))?;
        let omitted = scene
            .get("omitted_platforms")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("scene {id} omitted_platforms must be an object"))?;
        let mut covered: Vec<&str> = Vec::new();
        for platform in platforms {
            let name = platform
                .as_str()
                .ok_or_else(|| format!("scene {id} platform must be a string"))?;
            if !all_platforms.contains(&name) || covered.contains(&name) {
                return Err(format!(
                    "scene {id} has an invalid or duplicate platform: {name}"
                ));
            }
            covered.push(name);
        }
        for (platform, reason) in omitted {
            if !all_platforms.contains(&platform.as_str()) || covered.contains(&platform.as_str()) {
                return Err(format!(
                    "scene {id} has an invalid or overlapping omitted platform: {platform}"
                ));
            }
            if reason.as_str().is_none_or(|value| value.trim().is_empty()) {
                return Err(format!(
                    "scene {id} omitted platform {platform} needs a reason"
                ));
            }
            covered.push(platform.as_str());
        }
        if covered.len() != all_platforms.len()
            || !all_platforms
                .iter()
                .all(|platform| covered.contains(platform))
        {
            return Err(format!(
                "scene {id} must cover exactly ios, android, macos, and web"
            ));
        }
    }
    if expected_start != steps.len() {
        return Err("scenes must cover all steps contiguously".to_string());
    }
    Ok(())
}

// Covers save_tabs and restore_saved_tabs replay in items conformance fixtures.
use serde_json::{Map, Value};

fn fixture_document() -> Result<Value, Box<dyn std::error::Error>> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/items/list_detail_flow_sequence.json");
    let text = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&text)?)
}

fn field<'a>(document: &'a Value, key: &str) -> Result<&'a Value, Box<dyn std::error::Error>> {
    document
        .get(key)
        .ok_or_else(|| format!("fixture missing {key}").into())
}

fn expected_value(state: &Value, navigation: &Value, saved_tabs: Option<&str>) -> Value {
    let mut map = Map::new();
    map.insert("state".to_string(), state.clone());
    map.insert("effects".to_string(), Value::Array(Vec::new()));
    map.insert("navigation".to_string(), navigation.clone());
    map.insert("ignored".to_string(), Value::Bool(false));
    map.insert("queued".to_string(), Value::Bool(false));
    if let Some(saved) = saved_tabs {
        map.insert("saved_tabs".to_string(), Value::String(saved.to_string()));
    }
    Value::Object(map)
}

fn sequence_json(
    name: &str,
    document: &Value,
    steps: Vec<Value>,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut map = Map::new();
    map.insert("schema_version".to_string(), Value::Number(1.into()));
    map.insert("name".to_string(), Value::String(name.to_string()));
    if let Some(config) = document.get("config") {
        map.insert("config".to_string(), config.clone());
    }
    map.insert(
        "initial_state".to_string(),
        field(document, "initial_state")?.clone(),
    );
    map.insert(
        "initial_navigation".to_string(),
        field(document, "initial_navigation")?.clone(),
    );
    map.insert("steps".to_string(), Value::Array(steps));
    Ok(serde_json::to_string(&Value::Object(map))?)
}

fn saved_home_json(document: &Value) -> Result<String, Box<dyn std::error::Error>> {
    let config = match document.get("config") {
        Some(value) => serde_json::from_value(value.clone())?,
        None => sample_client_core::SampleConfig {
            api_base_url: "https://example.test".to_owned(),
            environment: "test".to_owned(),
            max_items: 10,
        },
    };
    let core = sample_client_core::features::items::ItemsClientCore::new(config)?;
    Ok(core.save_tabs()?)
}

fn save_and_restore_sequence(document: &Value) -> Result<String, Box<dyn std::error::Error>> {
    let saved = saved_home_json(document)?;
    let state = field(document, "initial_state")?;
    let navigation = field(document, "initial_navigation")?;
    let save_step = serde_json::json!({
        "label": "save initial workspace",
        "input": { "kind": "save_tabs" },
        "expected": expected_value(state, navigation, Some(&saved)),
    });
    let restore_step = serde_json::json!({
        "label": "restore saved workspace",
        "input": { "kind": "restore_saved_tabs" },
        "expected": expected_value(state, navigation, None),
    });
    sequence_json(
        "save_and_restore_initial_workspace",
        document,
        vec![save_step, restore_step],
    )
}

#[test]
fn saving_initial_workspace_and_restoring_it_replays_successfully()
-> Result<(), Box<dyn std::error::Error>> {
    let document = fixture_document()?;
    let json = save_and_restore_sequence(&document)?;
    sample_client_core::items_conformance::replay(&json, "in-memory save and restore")?;
    Ok(())
}

#[test]
fn changed_saved_tabs_expectation_fails() -> Result<(), Box<dyn std::error::Error>> {
    let document = fixture_document()?;
    let json = save_and_restore_sequence(&document)?;
    let mut value: Value = serde_json::from_str(&json)?;
    let steps = value["steps"].as_array_mut().ok_or("steps")?;
    steps[0]["expected"]["saved_tabs"] = Value::String("changed".to_string());
    let mutated = serde_json::to_string(&value)?;
    match sample_client_core::items_conformance::replay(&mutated, "in-memory changed saved_tabs") {
        Ok(()) => Err("changed saved_tabs expectation must fail".into()),
        Err(err) if err.contains("step 0") && err.contains("saved_tabs") => Ok(()),
        Err(err) => Err(format!("unexpected error: {err}").into()),
    }
}

#[test]
fn restoring_without_saving_fails() -> Result<(), Box<dyn std::error::Error>> {
    let document = fixture_document()?;
    let state = field(&document, "initial_state")?;
    let navigation = field(&document, "initial_navigation")?;
    let step = serde_json::json!({
        "label": "restore without saving",
        "input": { "kind": "restore_saved_tabs" },
        "expected": expected_value(state, navigation, None),
    });
    let json = sequence_json("restore_without_saving", &document, vec![step])?;
    match sample_client_core::items_conformance::replay(&json, "in-memory restore without saving") {
        Ok(()) => Err("restore without saving must fail".into()),
        Err(err) if err.contains("restore_saved_tabs requires a previous save_tabs") => Ok(()),
        Err(err) => Err(format!("unexpected error: {err}").into()),
    }
}

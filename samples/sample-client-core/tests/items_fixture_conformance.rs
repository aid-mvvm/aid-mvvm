use std::path::PathBuf;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/items")
}

fn fixture_paths() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    Ok(paths)
}

#[test]
fn native_replay_of_items_fixtures_succeeds() -> Result<(), Box<dyn std::error::Error>> {
    let paths = fixture_paths()?;
    assert!(!paths.is_empty());
    sample_client_core::items_conformance::replay_paths(&paths)?;
    Ok(())
}

#[test]
fn changed_ignored_expectations_report_the_earlier_step() -> Result<(), Box<dyn std::error::Error>>
{
    let mut selected: Option<std::path::PathBuf> = None;
    for candidate in fixture_paths()? {
        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&candidate)?)?;
        if parsed["name"].as_str() == Some("list_detail_flow_sequence") {
            selected = Some(candidate);
            break;
        }
    }
    let path = selected.ok_or("list_detail_flow_sequence fixture not found")?;
    let mut document: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let steps = document["steps"].as_array_mut().ok_or("steps")?;
    if steps.len() < 2 {
        return Err("fixture needs at least two steps".into());
    }
    for step in steps.iter_mut().take(2) {
        step["expected"]["ignored"] = serde_json::Value::Bool(true);
    }
    let mutated = serde_json::to_string(&document)?;
    let error =
        sample_client_core::items_conformance::replay(&mutated, &path.display().to_string())
            .err()
            .ok_or("changed expectation must fail")?;
    if error.contains("step 0") && error.contains("ignored") {
        Ok(())
    } else {
        Err(format!("unexpected error: {error}").into())
    }
}

fn rejected_errors_fixture()
-> Result<(std::path::PathBuf, serde_json::Value), Box<dyn std::error::Error>> {
    for path in fixture_paths()? {
        let document: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        if document["name"].as_str() == Some("rejected_event_errors_sequence")
            || path.file_name().is_some_and(|name| {
                name.to_string_lossy()
                    .contains("rejected_event_errors_sequence")
            })
        {
            return Ok((path, document));
        }
    }
    Err("rejected_event_errors_sequence fixture not found".into())
}

fn differing_fields_list(error: &str) -> Option<&str> {
    let start = error.find("differs in fields ")? + "differs in fields ".len();
    let end = error[start..].find(": expected")? + start;
    Some(&error[start..end])
}

fn assert_error_difference(
    mutated: &str,
    source: &str,
    step: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let error = sample_client_core::items_conformance::replay(mutated, source)
        .err()
        .ok_or_else(|| format!("mutated fixture must fail at step {step}"))?;
    if error.contains(&format!("step {step}"))
        && differing_fields_list(&error) == Some("[\"error\"]")
    {
        Ok(())
    } else {
        Err(format!("unexpected error for step {step}: {error}").into())
    }
}

#[test]
fn recorded_errors_are_compared_for_rejected_event_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let (path, document) = rejected_errors_fixture()?;
    let source = path.display().to_string();
    let original = std::fs::read_to_string(&path)?;
    sample_client_core::items_conformance::replay(&original, &source)?;
    let steps = document["steps"].as_array().ok_or("steps")?;
    let rejected: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| {
            step["expected"]
                .get("error")
                .is_some_and(|value| !value.is_null())
        })
        .map(|(index, _)| index)
        .collect();
    if rejected.len() < 2 {
        return Err("rejected fixture must record at least two errors".into());
    }
    let successful = steps
        .iter()
        .position(|step| {
            step["expected"]
                .get("error")
                .is_none_or(|value| value.is_null())
        })
        .ok_or("rejected fixture must contain a successful step")?;

    let mut removed = document.clone();
    removed["steps"][rejected[0]]["expected"]
        .as_object_mut()
        .ok_or("expected")?
        .remove("error");
    assert_error_difference(&serde_json::to_string(&removed)?, &source, rejected[0])?;

    let mut altered = document.clone();
    altered["steps"][rejected[1]]["expected"]["error"] =
        serde_json::json!({"kind": "reducer", "error": "deliberately different recorded error"});
    assert_error_difference(&serde_json::to_string(&altered)?, &source, rejected[1])?;

    let mut added = document.clone();
    added["steps"][successful]["expected"]["error"] =
        serde_json::json!({"kind": "reducer", "error": "unexpected recorded error"});
    assert_error_difference(&serde_json::to_string(&added)?, &source, successful)?;
    Ok(())
}

#[test]
fn verification_does_not_rewrite_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    let paths = fixture_paths()?;
    let mut before: Vec<(PathBuf, String, Option<std::time::SystemTime>)> = Vec::new();
    for path in &paths {
        before.push((
            path.clone(),
            std::fs::read_to_string(path)?,
            std::fs::metadata(path).ok().and_then(|m| m.modified().ok()),
        ));
    }
    sample_client_core::items_conformance::replay_paths(&paths)?;
    for (path, contents, modified) in &before {
        assert_eq!(
            &std::fs::read_to_string(path)?,
            contents,
            "{}",
            path.display()
        );
        assert_eq!(
            std::fs::metadata(path)
                .ok()
                .and_then(|meta| meta.modified().ok()),
            *modified,
            "{}",
            path.display()
        );
    }
    Ok(())
}

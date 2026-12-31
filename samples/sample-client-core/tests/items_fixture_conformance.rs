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
fn changed_expectation_fails_on_first_differing_step() -> Result<(), Box<dyn std::error::Error>> {
    let path = fixture_paths()?.into_iter().next().ok_or("fixture")?;
    let json = std::fs::read_to_string(&path)?;
    let mutated = json.replacen("\"ignored\": false", "\"ignored\": true", 1);
    assert_ne!(json, mutated);
    match sample_client_core::items_conformance::replay(&mutated, &path.display().to_string()) {
        Ok(()) => return Err("changed expectation must fail".into()),
        Err(error) => {
            assert!(error.contains("step 0"), "unexpected error: {error}");
        }
    }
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
    for (path, contents, modified) in before {
        assert_eq!(std::fs::read_to_string(&path)?, contents);
        assert_eq!(
            std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok()),
            modified
        );
    }
    Ok(())
}

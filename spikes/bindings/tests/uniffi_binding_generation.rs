// Verifies that UniFFI generates Swift and Kotlin bindings for the spike crate's
// exported types, errors, callbacks, and app object.
#![cfg(not(target_arch = "wasm32"))]

use camino::Utf8PathBuf;
use std::path::{Path, PathBuf};
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn find_cdylib() -> Option<PathBuf> {
    let root = workspace_root();
    for extension in ["so", "dylib", "dll"] {
        let candidate = root
            .join("target")
            .join("debug")
            .join(format!("libaid_mvvm_bindings_spike.{extension}"));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn find_generated_file(dir: &Path, extension: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_generated_file(&path, extension) {
                return Some(found);
            }
        } else if path.extension().and_then(|ext| ext.to_str()) == Some(extension) {
            return Some(path);
        }
    }
    None
}

fn generate_bindings_for(
    language: TargetLanguage,
    extension: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let source = match find_cdylib() {
        Some(path) => Utf8PathBuf::from_path_buf(path).map_err(|_| "non-UTF-8 path")?,
        None => Utf8PathBuf::from("src:aid_mvvm_bindings_spike"),
    };
    let temp_dir = tempfile::TempDir::new()?;
    let out_dir = temp_dir.path().to_path_buf();
    let options = GenerateOptions {
        languages: vec![language],
        source,
        out_dir: Utf8PathBuf::from_path_buf(out_dir).map_err(|_| "non-UTF-8 path")?,
        crate_filter: Some("aid_mvvm_bindings_spike".to_owned()),
        metadata_no_deps: true,
        ..Default::default()
    };
    uniffi_bindgen::bindings::generate(options)?;
    let generated = find_generated_file(temp_dir.path(), extension)
        .ok_or_else(|| format!("no generated file with extension {extension} was found"))?;
    let content = std::fs::read_to_string(generated)?;
    Ok(content)
}

fn assert_contains_all(content: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            content.contains(needle),
            "generated bindings missing expected symbol: {needle}"
        );
    }
}

#[test]
fn generates_swift_bindings_with_expected_types_errors_and_callbacks()
-> Result<(), Box<dyn std::error::Error>> {
    let content = generate_bindings_for(TargetLanguage::Swift, "swift")?;
    assert!(!content.is_empty(), "generated Swift bindings were empty");
    assert_contains_all(
        &content,
        &[
            "struct KeyValue",
            "enum Route",
            "struct NavigationState",
            "enum Event",
            "enum Effect",
            "struct Snapshot",
            "struct TransitionOutcome",
            "enum SpikeError",
            "protocol StateObserver",
            "class SpikeApp",
            "func parseRoute",
        ],
    );
    Ok(())
}

#[test]
fn generates_kotlin_bindings_with_expected_types_errors_and_callbacks()
-> Result<(), Box<dyn std::error::Error>> {
    let content = generate_bindings_for(TargetLanguage::Kotlin, "kt")?;
    assert!(!content.is_empty(), "generated Kotlin bindings were empty");
    // UniFFI 0.33 may emit sealed class or sealed interface for enums.
    assert!(
        content.contains("sealed class Route") || content.contains("sealed interface Route"),
        "generated Kotlin bindings missing Route"
    );
    assert!(
        content.contains("sealed class Event") || content.contains("sealed interface Event"),
        "generated Kotlin bindings missing Event"
    );
    assert!(
        content.contains("sealed class Effect") || content.contains("sealed interface Effect"),
        "generated Kotlin bindings missing Effect"
    );
    assert_contains_all(
        &content,
        &[
            "data class KeyValue",
            "data class NavigationState",
            "data class Snapshot",
            "data class TransitionOutcome",
            "sealed class SpikeException",
            "interface StateObserver",
            "class SpikeApp",
            "fun `parseRoute`",
        ],
    );
    Ok(())
}

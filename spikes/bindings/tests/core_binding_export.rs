#![cfg(not(target_arch = "wasm32"))]
//! Verifies library-mode UniFFI binding generation exports core boundary types.
//! Fails if the compiled cdylib is missing instead of falling back to source mode.

use aid_mvvm_bindings_spike::{CoreBoundaryBundle, echo_core_bundle};
use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CancelEffect, CoreError, EffectId, Header, ObserverId,
};
use camino::Utf8PathBuf;
use std::error::Error;
use std::path::{Path, PathBuf};
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn find_cdylib() -> Result<PathBuf, Box<dyn Error>> {
    let root = workspace_root();
    for extension in ["so", "dylib", "dll"] {
        let candidate = root
            .join("target")
            .join("debug")
            .join(format!("libaid_mvvm_bindings_spike.{extension}"));
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "compiled libaid_mvvm_bindings_spike cdylib not found under {}; \
         build the bindings crate first so library-mode generation can run",
        root.join("target").join("debug").display()
    )
    .into())
}

fn find_generated_file(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_generated_file(&path, file_name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(file_name) {
            return Some(path);
        }
    }
    None
}

fn generate_bindings_for(
    language: TargetLanguage,
    file_name: &str,
) -> Result<String, Box<dyn Error>> {
    let cdylib = find_cdylib()?;
    let source = Utf8PathBuf::from_path_buf(cdylib).map_err(|_| "non-UTF-8 path")?;
    let temp_dir = tempfile::TempDir::new()?;
    let out_dir = temp_dir.path().to_path_buf();
    let options = GenerateOptions {
        languages: vec![language],
        source,
        out_dir: Utf8PathBuf::from_path_buf(out_dir).map_err(|_| "non-UTF-8 path")?,
        crate_filter: None,
        metadata_no_deps: false,
        ..Default::default()
    };
    uniffi_bindgen::bindings::generate(options)?;
    let generated = find_generated_file(temp_dir.path(), file_name)
        .ok_or_else(|| format!("no generated file named {file_name} was found"))?;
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

const CORE_TYPES: &[&str] = &[
    "EffectId",
    "CancelEffect",
    "Header",
    "ApiMethod",
    "ApiRequest",
    "ApiResponse",
    "CoreError",
    "ObserverId",
];

#[test]
fn swift_library_mode_generation_exports_core_and_spike_types() -> Result<(), Box<dyn Error>> {
    let core = generate_bindings_for(TargetLanguage::Swift, "aid_mvvm_core.swift")?;
    assert!(!core.is_empty(), "generated Swift core bindings were empty");
    assert_contains_all(&core, CORE_TYPES);

    let spike = generate_bindings_for(TargetLanguage::Swift, "aid_mvvm_bindings_spike.swift")?;
    assert!(
        !spike.is_empty(),
        "generated Swift spike bindings were empty"
    );
    assert_contains_all(&spike, &["CoreBoundaryBundle", "echoCoreBundle"]);
    Ok(())
}

#[test]
fn kotlin_library_mode_generation_exports_core_and_spike_types() -> Result<(), Box<dyn Error>> {
    let core = generate_bindings_for(TargetLanguage::Kotlin, "aid_mvvm_core.kt")?;
    assert!(
        !core.is_empty(),
        "generated Kotlin core bindings were empty"
    );
    assert_contains_all(&core, CORE_TYPES);

    let spike = generate_bindings_for(TargetLanguage::Kotlin, "aid_mvvm_bindings_spike.kt")?;
    assert!(
        !spike.is_empty(),
        "generated Kotlin spike bindings were empty"
    );
    assert_contains_all(&spike, &["CoreBoundaryBundle", "echoCoreBundle"]);
    Ok(())
}

fn make_bundle(effect_id: &str) -> CoreBoundaryBundle {
    CoreBoundaryBundle {
        effect_id: EffectId {
            value: effect_id.to_owned(),
        },
        cancel_effect: CancelEffect {
            effect_id: EffectId {
                value: effect_id.to_owned(),
            },
        },
        header: Header {
            name: "Accept".to_owned(),
            value: "application/json".to_owned(),
        },
        method: ApiMethod::Get,
        request: ApiRequest {
            effect_id: EffectId {
                value: "req-1".to_owned(),
            },
            method: ApiMethod::Get,
            path: "/items".to_owned(),
            headers: Vec::new(),
            body: None,
        },
        response: ApiResponse {
            effect_id: EffectId {
                value: "req-1".to_owned(),
            },
            status: 200,
            headers: Vec::new(),
            body: Vec::new(),
        },
        observer_id: ObserverId { value: 1 },
    }
}

#[test]
fn echo_core_bundle_accepts_valid_effect_id_and_rejects_empty() -> Result<(), Box<dyn Error>> {
    let valid = make_bundle("valid-effect");
    assert_eq!(echo_core_bundle(valid.clone())?, valid);

    let empty = make_bundle("");
    assert_eq!(echo_core_bundle(empty), Err(CoreError::EmptyEffectId));
    Ok(())
}

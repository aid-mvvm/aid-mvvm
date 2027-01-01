#![cfg(not(target_arch = "wasm32"))]
//! Verifies library-mode UniFFI binding generation exports core boundary types.
//! Fails if the compiled cdylib is missing instead of falling back to source mode.

use aid_mvvm_bindings_spike::{
    CoordinatorBoundaryBundle, CoreBoundaryBundle, GuardBoundaryBundle, RouterBoundaryBundle,
    echo_coordinator_bundle, echo_core_bundle, echo_guard_bundle, echo_router_bundle,
    parse_deep_link_serialized_spike,
};
use aid_mvvm_core::{
    ApiMethod, ApiRequest, ApiResponse, CancelEffect, CoreError, EffectId, Header, ObserverId,
};
use aid_mvvm_router::{
    CoordinatorError, CoordinatorFinishReason, CoordinatorId, CoordinatorInfo, CoordinatorOutcome,
    DeepLinkError, GuardDecision, GuardError, ModalPresentation, RouteParam, RouterError,
    SerializedRoute, TabId,
};
use camino::Utf8PathBuf;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage};

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(parent) = manifest_dir.parent().and_then(|path| path.parent()) {
        parent.to_path_buf()
    } else {
        manifest_dir
    }
}

fn canonical_or_original(path: &Path) -> PathBuf {
    match std::fs::canonicalize(path) {
        Ok(canonical) => canonical,
        Err(_) => path.to_path_buf(),
    }
}

fn metadata_target_directory(manifest_path: &Path) -> Option<PathBuf> {
    let output = Command::new(env!("CARGO"))
        .arg("metadata")
        .arg("--no-deps")
        .arg("--offline")
        .arg("--format-version")
        .arg("1")
        .arg("--manifest-path")
        .arg(manifest_path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let target_directory = value
        .get("target_directory")
        .and_then(|entry| entry.as_str())?;
    Some(PathBuf::from(target_directory))
}

fn is_probable_triple(name: &str) -> bool {
    if !name.contains('-') {
        return false;
    }
    const SUFFIXES: &[&str] = &[
        "linux-gnu",
        "linux-musl",
        "apple-darwin",
        "windows-gnu",
        "windows-msvc",
        "unknown-linux-gnu",
        "unknown-linux-musl",
        "freebsd",
        "netbsd",
        "openbsd",
        "dragonfly",
        "illumos",
        "solaris",
        "redox",
        "haiku",
        "wasi",
        "emscripten",
        "uefi",
    ];
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

fn resolve_target_root_and_triple(
    profile_path: &Path,
    manifest_path: &Path,
) -> Result<(PathBuf, Option<String>), Box<dyn Error>> {
    let above = profile_path
        .parent()
        .ok_or("profile directory has no parent")?;
    if let Some(metadata_dir) = metadata_target_directory(manifest_path) {
        let metadata_canonical = canonical_or_original(&metadata_dir);
        let profile_canonical = canonical_or_original(profile_path);
        if profile_canonical.starts_with(&metadata_canonical)
            && let Ok(remainder) = profile_canonical.strip_prefix(&metadata_canonical)
            && let mut components = remainder.components()
            && let Some(first) = components.next()
        {
            if components.next().is_some() {
                let triple = first
                    .as_os_str()
                    .to_str()
                    .ok_or("target triple is not valid UTF-8")?
                    .to_owned();
                return Ok((metadata_dir, Some(triple)));
            }
            return Ok((metadata_dir, None));
        }
        return Ok((metadata_dir, None));
    }
    if let Some(name) = above.file_name().and_then(|entry| entry.to_str())
        && is_probable_triple(name)
        && let Some(parent) = above.parent()
    {
        return Ok((parent.to_path_buf(), Some(name.to_owned())));
    }
    Ok((above.to_path_buf(), None))
}

struct TargetLayout {
    target_dir: PathBuf,
    profile: String,
    target_triple: Option<String>,
}

fn derive_target_layout(manifest_path: &Path) -> Result<TargetLayout, Box<dyn Error>> {
    let exe = std::env::current_exe()?;
    let parent = exe
        .parent()
        .ok_or("test executable has no parent directory")?;
    let parent_name = parent
        .file_name()
        .and_then(|entry| entry.to_str())
        .ok_or("test executable parent has no file name")?;
    let profile_path: PathBuf = if parent_name == "deps" {
        parent
            .parent()
            .ok_or("test executable deps directory has no parent")?
            .to_path_buf()
    } else if parent_name == "out" {
        let hash_dir = parent
            .parent()
            .ok_or("test executable out directory has no parent")?;
        let package_dir = hash_dir
            .parent()
            .ok_or("test executable hash directory has no parent")?;
        let build_dir = package_dir
            .parent()
            .ok_or("test executable package directory has no parent")?;
        if build_dir.file_name().and_then(|entry| entry.to_str()) != Some("build") {
            return Err("unrecognized test executable layout: build directory not found".into());
        }
        build_dir
            .parent()
            .ok_or("build directory has no parent")?
            .to_path_buf()
    } else {
        return Err(format!("unrecognized test executable layout: {}", exe.display()).into());
    };
    let profile_name = profile_path
        .file_name()
        .and_then(|entry| entry.to_str())
        .ok_or("profile directory has no file name")?
        .to_owned();
    let profile = if profile_name == "debug" {
        "dev".to_owned()
    } else {
        profile_name
    };
    let (target_dir, target_triple) = resolve_target_root_and_triple(&profile_path, manifest_path)?;
    Ok(TargetLayout {
        target_dir,
        profile,
        target_triple,
    })
}

fn build_cdylib() -> Result<PathBuf, String> {
    let root = workspace_root();
    let manifest_path = root.join("Cargo.toml");
    if !manifest_path.is_file() {
        return Err(format!(
            "workspace Cargo.toml not found at {}",
            manifest_path.display()
        ));
    }
    let layout = derive_target_layout(&manifest_path).map_err(|err| err.to_string())?;
    let dll_name = format!(
        "{}{}{}",
        std::env::consts::DLL_PREFIX,
        "aid_mvvm_bindings_spike",
        std::env::consts::DLL_SUFFIX
    );
    let mut command = Command::new(env!("CARGO"));
    command
        .arg("build")
        .arg("--locked")
        .arg("-p")
        .arg("aid-mvvm-bindings-spike")
        .arg("--lib")
        .arg("--manifest-path")
        .arg(&manifest_path)
        .arg("--target-dir")
        .arg(&layout.target_dir)
        .arg("--profile")
        .arg(&layout.profile)
        .arg("--message-format=json-render-diagnostics");
    if let Some(triple) = &layout.target_triple {
        command.arg("--target").arg(triple);
    }
    let output = command
        .output()
        .map_err(|err| format!("failed to run cargo build: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo build failed with status {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            if value.get("reason").and_then(|reason| reason.as_str()) != Some("compiler-artifact") {
                continue;
            }
            let target_name = value
                .get("target")
                .and_then(|target| target.get("name"))
                .and_then(|name| name.as_str());
            if target_name != Some("aid_mvvm_bindings_spike") {
                continue;
            }
            let has_cdylib = match value.get("crate_types").and_then(|types| types.as_array()) {
                Some(types) => types.iter().any(|entry| entry.as_str() == Some("cdylib")),
                None => false,
            };
            if !has_cdylib {
                continue;
            }
            if let Some(filenames) = value.get("filenames").and_then(|entry| entry.as_array()) {
                for filename_value in filenames {
                    if let Some(filename) = filename_value.as_str() {
                        if Path::new(filename)
                            .file_name()
                            .and_then(|entry| entry.to_str())
                            == Some(dll_name.as_str())
                        {
                            return Ok(PathBuf::from(filename));
                        }
                        if filename.ends_with(&dll_name) {
                            return Ok(PathBuf::from(filename));
                        }
                    }
                }
            }
        }
    }
    let profile_dir_name = if layout.profile == "dev" {
        "debug"
    } else {
        layout.profile.as_str()
    };
    let mut fallback = layout.target_dir.clone();
    if let Some(triple) = &layout.target_triple {
        fallback.push(triple);
    }
    fallback.push(profile_dir_name);
    fallback.push(&dll_name);
    if fallback.is_file() {
        return Ok(fallback);
    }
    Err(format!(
        "cargo build succeeded but cdylib artifact {dll_name} was not found in JSON output or at {}",
        fallback.display()
    ))
}

fn cdylib_path() -> Result<PathBuf, Box<dyn Error>> {
    static BUILD_ONCE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let result = BUILD_ONCE.get_or_init(build_cdylib);
    match result {
        Ok(path) => Ok(path.clone()),
        Err(message) => Err(message.clone().into()),
    }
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

fn generate_bindings(language: TargetLanguage) -> Result<(String, String, String), Box<dyn Error>> {
    let cdylib = cdylib_path()?;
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
    let (core_file, router_file, spike_file) = match language {
        TargetLanguage::Swift => (
            "aid_mvvm_core.swift",
            "aid_mvvm_router.swift",
            "aid_mvvm_bindings_spike.swift",
        ),
        TargetLanguage::Kotlin => (
            "aid_mvvm_core.kt",
            "aid_mvvm_router.kt",
            "aid_mvvm_bindings_spike.kt",
        ),
        _ => return Err("unsupported target language".into()),
    };
    let core_path = find_generated_file(temp_dir.path(), core_file)
        .ok_or_else(|| format!("no generated file named {core_file} was found"))?;
    let router_path = find_generated_file(temp_dir.path(), router_file)
        .ok_or_else(|| format!("no generated file named {router_file} was found"))?;
    let spike_path = find_generated_file(temp_dir.path(), spike_file)
        .ok_or_else(|| format!("no generated file named {spike_file} was found"))?;
    let core = std::fs::read_to_string(core_path)?;
    let router = std::fs::read_to_string(router_path)?;
    let spike = std::fs::read_to_string(spike_path)?;
    Ok((core, router, spike))
}

fn assert_contains_all(content: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            content.contains(needle),
            "generated bindings missing expected symbol: {needle}"
        );
    }
}

fn extract_declaration(content: &str, marker: &str) -> Option<String> {
    let start = content.find(marker)?;
    let rest = &content[start..];
    let mut end_offset = rest.len();
    for delimiter in ["\n}\n", "\n)\n", "\n}\r\n", "\n)\r\n"] {
        if let Some(position) = rest.find(delimiter) {
            let candidate = position + delimiter.len();
            if candidate < end_offset {
                end_offset = candidate;
            }
        }
    }
    if end_offset == rest.len() && rest.len() > 4000 {
        let mut end = 4000;
        while end > 0 && !rest.is_char_boundary(end) {
            end -= 1;
        }
        return Some(rest[..end].to_owned());
    }
    Some(rest[..end_offset].to_owned())
}

const CORE_BUNDLE_TYPES: &[&str] = &[
    "EffectId",
    "CancelEffect",
    "Header",
    "ApiMethod",
    "ApiRequest",
    "ApiResponse",
    "ObserverId",
];

const ROUTER_BUNDLE_TYPES: &[&str] = &[
    "RouteParam",
    "SerializedRoute",
    "TabId",
    "ModalPresentation",
];

#[test]
fn swift_library_mode_generation_exports_core_and_spike_types() -> Result<(), Box<dyn Error>> {
    let (core, router, spike) = generate_bindings(TargetLanguage::Swift)?;
    assert!(!core.is_empty(), "generated Swift core bindings were empty");
    assert_contains_all(
        &core,
        &[
            "struct EffectId",
            "struct CancelEffect",
            "struct Header",
            "enum ApiMethod",
            "struct ApiRequest",
            "struct ApiResponse",
            "enum CoreError",
            "struct ObserverId",
        ],
    );
    assert!(
        !spike.is_empty(),
        "generated Swift spike bindings were empty"
    );
    assert_contains_all(
        &spike,
        &["struct CoreBoundaryBundle", "func echoCoreBundle"],
    );
    let bundle = extract_declaration(&spike, "struct CoreBoundaryBundle")
        .ok_or("generated Swift spike bindings missing CoreBoundaryBundle declaration")?;
    assert_contains_all(&bundle, CORE_BUNDLE_TYPES);
    assert!(
        !router.is_empty(),
        "generated Swift router bindings were empty"
    );
    assert_contains_all(
        &router,
        &[
            "struct RouteParam",
            "struct SerializedRoute",
            "struct TabId",
            "enum ModalPresentation",
            "enum RouterError",
            "enum NavigationTransition",
            "struct ResolvedNavigationTransition",
        ],
    );
    assert_contains_all(
        &router,
        &[
            "struct CoordinatorId",
            "struct CoordinatorInfo",
            "enum CoordinatorFinishReason",
            "enum CoordinatorOutcome",
            "enum CoordinatorError",
        ],
    );
    assert_contains_all(
        &router,
        &[
            "enum GuardDecision",
            "enum GuardError",
            "enum DeepLinkError",
        ],
    );
    assert_contains_all(
        &spike,
        &[
            "struct GuardBoundaryBundle",
            "func echoGuardBundle",
            "func parseDeepLinkSerializedSpike",
        ],
    );
    let guard_bundle = extract_declaration(&spike, "struct GuardBoundaryBundle")
        .ok_or("generated Swift spike bindings missing GuardBoundaryBundle declaration")?;
    assert_contains_all(&guard_bundle, &["GuardDecision"]);
    assert_contains_all(
        &spike,
        &["struct RouterBoundaryBundle", "func echoRouterBundle"],
    );
    let router_bundle = extract_declaration(&spike, "struct RouterBoundaryBundle")
        .ok_or("generated Swift spike bindings missing RouterBoundaryBundle declaration")?;
    assert_contains_all(&router_bundle, ROUTER_BUNDLE_TYPES);
    assert_contains_all(
        &spike,
        &[
            "struct CoordinatorBoundaryBundle",
            "func echoCoordinatorBundle",
        ],
    );
    let coordinator_bundle = extract_declaration(&spike, "struct CoordinatorBoundaryBundle")
        .ok_or("generated Swift spike bindings missing CoordinatorBoundaryBundle declaration")?;
    assert_contains_all(
        &coordinator_bundle,
        &[
            "CoordinatorId",
            "CoordinatorInfo",
            "CoordinatorFinishReason",
            "CoordinatorOutcome",
        ],
    );
    Ok(())
}

#[test]
fn kotlin_library_mode_generation_exports_core_and_spike_types() -> Result<(), Box<dyn Error>> {
    let (core, router, spike) = generate_bindings(TargetLanguage::Kotlin)?;
    assert!(
        !core.is_empty(),
        "generated Kotlin core bindings were empty"
    );
    assert_contains_all(
        &core,
        &[
            "data class EffectId",
            "data class CancelEffect",
            "data class Header",
            "data class ApiRequest",
            "data class ApiResponse",
            "data class ObserverId",
            "enum class ApiMethod",
        ],
    );
    assert!(
        core.contains("sealed class CoreException")
            || core.contains("sealed interface CoreException"),
        "generated Kotlin core bindings missing CoreException sealed type"
    );
    assert!(
        !spike.is_empty(),
        "generated Kotlin spike bindings were empty"
    );
    assert_contains_all(
        &spike,
        &["data class CoreBoundaryBundle", "fun `echoCoreBundle`"],
    );
    assert!(
        spike
            .lines()
            .any(|line| line.starts_with("import uniffi.aid_mvvm_core.")),
        "generated Kotlin spike bindings missing core import"
    );
    let bundle = extract_declaration(&spike, "data class CoreBoundaryBundle")
        .ok_or("generated Kotlin spike bindings missing CoreBoundaryBundle declaration")?;
    assert_contains_all(&bundle, CORE_BUNDLE_TYPES);
    assert!(
        !router.is_empty(),
        "generated Kotlin router bindings were empty"
    );
    assert_contains_all(
        &router,
        &[
            "data class RouteParam",
            "data class SerializedRoute",
            "data class TabId",
            "data class ResolvedNavigationTransition",
        ],
    );
    assert!(
        router.contains("sealed class ModalPresentation")
            || router.contains("sealed interface ModalPresentation"),
        "generated Kotlin router bindings missing ModalPresentation sealed type"
    );
    assert!(
        router.contains("sealed class NavigationTransition")
            || router.contains("sealed interface NavigationTransition"),
        "generated Kotlin router bindings missing NavigationTransition sealed type"
    );
    assert_contains_all(
        &router,
        &[
            "data class CoordinatorId",
            "data class CoordinatorInfo",
            "enum class CoordinatorFinishReason",
        ],
    );
    assert!(
        router.contains("sealed class GuardDecision")
            || router.contains("sealed interface GuardDecision"),
        "generated Kotlin router bindings missing GuardDecision sealed type"
    );
    assert!(
        router.contains("sealed class GuardException")
            || router.contains("sealed interface GuardException"),
        "generated Kotlin router bindings missing GuardException sealed type"
    );
    assert!(
        router.contains("sealed class DeepLinkException")
            || router.contains("sealed interface DeepLinkException"),
        "generated Kotlin router bindings missing DeepLinkException sealed type"
    );
    assert_contains_all(
        &spike,
        &[
            "data class GuardBoundaryBundle",
            "fun `echoGuardBundle`",
            "fun `parseDeepLinkSerializedSpike`",
        ],
    );
    let guard_bundle = extract_declaration(&spike, "data class GuardBoundaryBundle")
        .ok_or("generated Kotlin spike bindings missing GuardBoundaryBundle declaration")?;
    assert_contains_all(&guard_bundle, &["GuardDecision"]);
    assert!(
        router.contains("sealed class CoordinatorOutcome")
            || router.contains("sealed interface CoordinatorOutcome"),
        "generated Kotlin router bindings missing CoordinatorOutcome sealed type"
    );
    assert!(
        router.contains("sealed class CoordinatorException")
            || router.contains("sealed interface CoordinatorException"),
        "generated Kotlin router bindings missing CoordinatorException sealed type"
    );
    assert!(
        router.contains("sealed class RouterException")
            || router.contains("sealed interface RouterException"),
        "generated Kotlin router bindings missing RouterException sealed type"
    );
    assert_contains_all(
        &spike,
        &["data class RouterBoundaryBundle", "fun `echoRouterBundle`"],
    );
    assert!(
        spike
            .lines()
            .any(|line| line.starts_with("import uniffi.aid_mvvm_router.")),
        "generated Kotlin spike bindings missing router import"
    );
    let router_bundle = extract_declaration(&spike, "data class RouterBoundaryBundle")
        .ok_or("generated Kotlin spike bindings missing RouterBoundaryBundle declaration")?;
    assert_contains_all(&router_bundle, ROUTER_BUNDLE_TYPES);
    assert_contains_all(
        &spike,
        &[
            "data class CoordinatorBoundaryBundle",
            "fun `echoCoordinatorBundle`",
        ],
    );
    let coordinator_bundle = extract_declaration(&spike, "data class CoordinatorBoundaryBundle")
        .ok_or("generated Kotlin spike bindings missing CoordinatorBoundaryBundle declaration")?;
    assert_contains_all(
        &coordinator_bundle,
        &[
            "CoordinatorId",
            "CoordinatorInfo",
            "CoordinatorFinishReason",
            "CoordinatorOutcome",
        ],
    );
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

fn make_router_bundle(tab_id: &str) -> RouterBoundaryBundle {
    RouterBoundaryBundle {
        param: RouteParam {
            key: "id".to_owned(),
            value: "42".to_owned(),
        },
        route: SerializedRoute {
            path: "/items".to_owned(),
            params: vec![RouteParam {
                key: "id".to_owned(),
                value: "42".to_owned(),
            }],
        },
        tab_id: TabId {
            value: tab_id.to_owned(),
        },
        presentation: ModalPresentation::Sheet,
    }
}

#[test]
fn echo_router_bundle_accepts_valid_and_rejects_empty_tab_id() -> Result<(), Box<dyn Error>> {
    let valid = make_router_bundle("home");
    assert_eq!(echo_router_bundle(valid.clone())?, valid);

    let empty = make_router_bundle("");
    assert_eq!(echo_router_bundle(empty), Err(RouterError::EmptyTabId));
    Ok(())
}

fn make_coordinator_bundle(id: CoordinatorId) -> CoordinatorBoundaryBundle {
    CoordinatorBoundaryBundle {
        id,
        info: CoordinatorInfo {
            id: CoordinatorId {
                value: "root".to_owned(),
            },
            parent_id: None,
        },
        reason: CoordinatorFinishReason::Completed,
        outcome: CoordinatorOutcome::Started {
            coordinator_id: CoordinatorId {
                value: "child".to_owned(),
            },
            parent_id: Some(CoordinatorId {
                value: "root".to_owned(),
            }),
        },
    }
}

#[test]
fn echo_coordinator_bundle_accepts_valid_and_rejects_empty_id() -> Result<(), Box<dyn Error>> {
    let valid = make_coordinator_bundle(CoordinatorId::new("root")?);
    assert_eq!(echo_coordinator_bundle(valid.clone())?, valid);

    let empty = make_coordinator_bundle(CoordinatorId {
        value: String::new(),
    });
    assert_eq!(
        echo_coordinator_bundle(empty),
        Err(CoordinatorError::EmptyCoordinatorId)
    );
    Ok(())
}

#[test]
fn echo_core_bundle_accepts_valid_effect_id_and_rejects_empty() -> Result<(), Box<dyn Error>> {
    let valid = make_bundle("valid-effect");
    assert_eq!(echo_core_bundle(valid.clone())?, valid);

    let empty = make_bundle("");
    assert_eq!(echo_core_bundle(empty), Err(CoreError::EmptyEffectId));
    Ok(())
}

#[test]
fn echo_guard_bundle_allows_and_denies() -> Result<(), Box<dyn Error>> {
    let allow = GuardBoundaryBundle {
        decision: GuardDecision::Allow,
    };
    assert_eq!(echo_guard_bundle(allow.clone())?, allow);

    let deny = GuardBoundaryBundle {
        decision: GuardDecision::Deny {
            reason: "no".to_owned(),
        },
    };
    assert_eq!(
        echo_guard_bundle(deny),
        Err(GuardError::Denied {
            reason: "no".to_owned()
        })
    );
    Ok(())
}

#[test]
fn parse_deep_link_serialized_spike_parses_and_rejects() -> Result<(), Box<dyn Error>> {
    let route = parse_deep_link_serialized_spike("/items?id=42".to_owned())?;
    assert_eq!(route.path, "/items");
    assert_eq!(route.param("id"), Some("42"));
    assert!(matches!(
        parse_deep_link_serialized_spike(String::new()),
        Err(DeepLinkError::Malformed { .. })
    ));
    Ok(())
}

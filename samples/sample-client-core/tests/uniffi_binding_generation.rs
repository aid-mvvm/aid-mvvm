//! Binding generation tests: Swift and Kotlin bindings are generated from
//! the compiled cdylib and checked for expected symbols and duplicates.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::{Path, PathBuf};

use camino::Utf8PathBuf;
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate_root().join("target"))
        .join("debug")
}

fn find_cdylib() -> Result<PathBuf, Box<dyn Error>> {
    let target_dir = target_dir();
    for ext in ["so", "dylib", "dll"] {
        let candidate = target_dir.join(format!("libsample_client_core.{ext}"));
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    let status = std::process::Command::new("cargo")
        .arg("build")
        .arg("--manifest-path")
        .arg(crate_root().join("Cargo.toml"))
        .arg("--lib")
        .arg("--locked")
        .status()?;
    if !status.success() {
        return Err("cargo build for cdylib failed".into());
    }
    for ext in ["so", "dylib", "dll"] {
        let candidate = target_dir.join(format!("libsample_client_core.{ext}"));
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("compiled libsample_client_core not found".into())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn generate(
    library: &Path,
    out_dir: &Path,
    language: TargetLanguage,
    subdir: &str,
) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let target = out_dir.join(subdir);
    std::fs::create_dir_all(&target)?;
    let source =
        Utf8PathBuf::from_path_buf(library.to_path_buf()).map_err(|_| "non-UTF-8 library path")?;
    let out = Utf8PathBuf::from_path_buf(target.clone()).map_err(|_| "non-UTF-8 out-dir path")?;
    uniffi_bindgen::bindings::generate(GenerateOptions {
        languages: vec![language],
        source,
        out_dir: out,
        crate_filter: None,
        metadata_no_deps: false,
        ..Default::default()
    })?;
    let mut files = Vec::new();
    collect_files(&target, &mut files)?;
    Ok(files)
}

fn assert_crate_files(
    files: &[PathBuf],
    extension: &str,
    crates: &[&str],
) -> Result<(), Box<dyn Error>> {
    for name in crates {
        let found = files.iter().any(|path| {
            path.extension().and_then(|e| e.to_str()) == Some(extension)
                && path.file_stem().and_then(|s| s.to_str()) == Some(name)
        });
        if !found {
            return Err(format!("missing generated file for crate {name}").into());
        }
    }
    Ok(())
}

fn assert_contains_all(files: &[PathBuf], needles: &[&str]) -> Result<(), Box<dyn Error>> {
    let mut combined = String::new();
    for file in files {
        combined.push_str(&std::fs::read_to_string(file)?);
        combined.push('\n');
    }
    for needle in needles {
        if !combined.contains(needle) {
            return Err(format!("generated bindings missing symbol: {needle}").into());
        }
    }
    Ok(())
}

fn swift_top_level_names(content: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in content.lines() {
        // Only true top-level declarations: no leading whitespace.
        if line.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        for prefix in [
            "public final class ",
            "public open class ",
            "public struct ",
            "public enum ",
            "public class ",
            "public protocol ",
            "public actor ",
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let name = rest
                    .split(|c: char| c.is_whitespace() || c == '<' || c == ':')
                    .next()
                    .unwrap_or("");
                if !name.is_empty() {
                    names.push(name.to_owned());
                }
                break;
            }
        }
    }
    names
}

fn kotlin_top_level_names(content: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in content.lines() {
        // Only true top-level declarations: no leading whitespace.
        if line.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        for prefix in [
            "public sealed interface ",
            "public sealed class ",
            "public data class ",
            "public enum class ",
            "public interface ",
            "public object ",
            "public class ",
            "sealed interface ",
            "sealed class ",
            "data class ",
            "enum class ",
            "open class ",
            "interface ",
            "object ",
            "class ",
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let name = rest
                    .split(|c: char| c.is_whitespace() || c == '<' || c == '(' || c == ':')
                    .next()
                    .unwrap_or("");
                if !name.is_empty() {
                    names.push(name.to_owned());
                }
                break;
            }
        }
    }
    names
}

fn kotlin_package(content: &str) -> Option<String> {
    for line in content.lines() {
        if line.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        if let Some(rest) = line.strip_prefix("package ") {
            return Some(rest.trim().to_owned());
        }
    }
    None
}

fn is_kotlin_uniffi_boilerplate(name: &str) -> bool {
    name.starts_with("FfiConverter")
        || name.starts_with("Uniffi")
        || name.starts_with("RustBuffer")
        || matches!(
            name,
            "InternalException"
                | "Disposable"
                | "NoPointer"
                | "NoHandle"
                | "CallStatus"
                | "ErrorHandler"
                | "ForeignBytes"
                | "RustCallStatus"
        )
}

fn assert_kotlin_packages_and_no_duplicates(files: &[PathBuf]) -> Result<(), Box<dyn Error>> {
    let expected: BTreeSet<String> = [
        "uniffi.sample_client_core",
        "uniffi.aid_mvvm_core",
        "uniffi.aid_mvvm_router",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let mut packages = BTreeSet::new();
    let mut global_domain: BTreeMap<String, usize> = BTreeMap::new();
    for file in files {
        if file.extension().and_then(|e| e.to_str()) != Some("kt") {
            continue;
        }
        let content = std::fs::read_to_string(file)?;
        let package = kotlin_package(&content)
            .ok_or_else(|| format!("missing package declaration in {}", file.display()))?;
        if !packages.insert(package.clone()) {
            return Err(format!("duplicate Kotlin package: {package}").into());
        }
        // (a) No duplicates within a single package/file.
        let mut local: BTreeMap<String, usize> = BTreeMap::new();
        for name in kotlin_top_level_names(&content) {
            *local.entry(name.clone()).or_insert(0) += 1;
            // (b) Globally unique domain types, skipping per-package boilerplate.
            if !is_kotlin_uniffi_boilerplate(&name) {
                *global_domain.entry(name).or_insert(0) += 1;
            }
        }
        for (name, count) in &local {
            if *count > 1 {
                return Err(
                    format!("duplicate top-level type in package {package}: {name}").into(),
                );
            }
        }
    }
    if packages != expected {
        return Err(
            format!("unexpected Kotlin packages: got {packages:?}, expected {expected:?}").into(),
        );
    }
    for (name, count) in &global_domain {
        if *count > 1 {
            return Err(format!("duplicate domain type across Kotlin packages: {name}").into());
        }
    }
    Ok(())
}

fn assert_sample_client_core_imports_framework_types(
    files: &[PathBuf],
) -> Result<(), Box<dyn Error>> {
    let file = files
        .iter()
        .find(|path| {
            path.extension().and_then(|e| e.to_str()) == Some("kt")
                && path.file_stem().and_then(|s| s.to_str()) == Some("sample_client_core")
        })
        .ok_or("missing sample_client_core.kt")?;
    let content = std::fs::read_to_string(file)?;
    for needle in [
        "import uniffi.aid_mvvm_core.",
        "import uniffi.aid_mvvm_router.",
    ] {
        if !content.contains(needle) {
            return Err(format!("sample_client_core.kt missing framework import: {needle}").into());
        }
    }
    Ok(())
}

fn assert_no_duplicate_names(files: &[PathBuf], is_swift: bool) -> Result<(), Box<dyn Error>> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for file in files {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
        if is_swift && ext != "swift" {
            continue;
        }
        if !is_swift && ext != "kt" {
            continue;
        }
        let content = std::fs::read_to_string(file)?;
        let names = if is_swift {
            swift_top_level_names(&content)
        } else {
            kotlin_top_level_names(&content)
        };
        for name in names {
            *counts.entry(name).or_insert(0) += 1;
        }
    }
    for (name, count) in &counts {
        if *count > 1 {
            return Err(format!("duplicate top-level type definition: {name}").into());
        }
    }
    Ok(())
}

fn is_shared_ffi_name(ident: &str) -> bool {
    // Shared UniFFI C runtime names legitimately repeated across headers.
    ident.starts_with("Uniffi")
        || ident.starts_with("uniffi_rust_future_")
        || matches!(ident, "UniffiRustCallStatus" | "UniffiForeignFuture")
}

fn assert_no_duplicate_ffi_declarations(files: &[PathBuf]) -> Result<(), Box<dyn Error>> {
    // Only C headers declare FFI entry points; Kotlin/Swift bodies reference them.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for file in files {
        if file.extension().and_then(|e| e.to_str()) != Some("h") {
            continue;
        }
        let content = std::fs::read_to_string(file)?;
        for line in content.lines() {
            let trimmed = line.trim_start();
            // Function declarations only: `... ident(...)` terminated by `;`/`{`.
            if !trimmed.contains('(') || !trimmed.contains(')') {
                continue;
            }
            if trimmed.starts_with('#')
                || trimmed.starts_with("//")
                || trimmed.starts_with("/*")
                || trimmed.starts_with("typedef")
                || trimmed.starts_with("struct")
                || trimmed.starts_with("enum")
                || trimmed.starts_with('}')
            {
                continue;
            }
            let Some(paren) = trimmed.find('(') else {
                continue;
            };
            let before = trimmed[..paren].trim_end();
            let Some(ident) = before
                .rsplit(|c: char| c.is_whitespace() || c == '*')
                .next()
            else {
                continue;
            };
            let ident = ident.trim_matches(|c| c == '*' || c == '&');
            if !(ident.starts_with("uniffi_") || ident.starts_with("ffi_")) {
                continue;
            }
            if is_shared_ffi_name(ident) {
                continue;
            }
            // Strictly unique: crate-specific and ffi_* symbols.
            if !seen.insert(ident.to_owned()) {
                return Err(format!("duplicate FFI symbol: {ident}").into());
            }
        }
    }
    Ok(())
}

#[test]
fn swift_and_kotlin_bindings_cover_app_and_framework_without_duplicates()
-> Result<(), Box<dyn Error>> {
    let library = find_cdylib()?;
    let temp = tempfile::TempDir::new()?;
    let swift_files = generate(&library, temp.path(), TargetLanguage::Swift, "swift")?;
    let kotlin_files = generate(&library, temp.path(), TargetLanguage::Kotlin, "kotlin")?;
    let crates = ["sample_client_core", "aid_mvvm_core", "aid_mvvm_router"];
    assert_crate_files(&swift_files, "swift", &crates)?;
    assert_crate_files(&kotlin_files, "kt", &crates)?;
    let needles = [
        "SampleApp",
        "SampleConfig",
        "SampleState",
        "SampleEvent",
        "SampleEffect",
        "SampleRoute",
        "AppDispatchOutcome",
        "SampleError",
        "AppStateObserver",
        "EffectId",
        "ApiRequest",
        "ApiResponse",
        "SerializedRoute",
        "RouterError",
        "DeepLinkError",
        "EffectMetadata",
        "EffectPriorityChange",
        "EffectPriority",
        "ScreenId",
        "SerializedReconstructedStack",
        "SerializedScreenEntry",
    ];
    assert_contains_all(&swift_files, &needles)?;
    assert_contains_all(&kotlin_files, &needles)?;
    // Swift: all top-level `public` types across all files are globally unique.
    assert_no_duplicate_names(&swift_files, true)?;
    // Kotlin: distinct packages, per-package uniqueness, and globally unique
    // domain types (boilerplate excluded); app crate imports framework types.
    assert_kotlin_packages_and_no_duplicates(&kotlin_files)?;
    assert_sample_client_core_imports_framework_types(&kotlin_files)?;
    assert_no_duplicate_ffi_declarations(&swift_files)?;
    assert_no_duplicate_ffi_declarations(&kotlin_files)?;
    Ok(())
}

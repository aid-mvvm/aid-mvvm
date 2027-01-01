use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn aid() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_aid"))
}

fn repo_root() -> Result<PathBuf, Box<dyn Error>> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?)
}

fn unique_dir(label: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = std::env::temp_dir().join(format!(
        "aid-cli-test-{}-{}-{}",
        std::process::id(),
        label,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn run_aid(args: &[&str]) -> Result<std::process::Output, Box<dyn Error>> {
    Ok(Command::new(aid()).args(args).output()?)
}

fn generate_client_core(dir: &Path) -> Result<(), Box<dyn Error>> {
    let out = run_aid(&[
        "new-client-core",
        "--name",
        "my-app",
        "--dir",
        dir.to_str().ok_or("dir utf8")?,
        "--framework-path",
        repo_root()?.to_str().ok_or("repo root utf8")?,
    ])?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}

fn generate_feature(dir: &Path, name: &str) -> Result<std::process::Output, Box<dyn Error>> {
    run_aid(&[
        "new-feature",
        "--name",
        name,
        "--dir",
        dir.to_str().ok_or("dir utf8")?,
    ])
}

fn run_cargo_test(dir: &Path) -> Result<(), Box<dyn Error>> {
    // `new-client-core` writes Cargo.lock via `cargo generate-lockfile`,
    // so `--locked` can be used directly.
    let status = Command::new("cargo")
        .args(["test", "--locked"])
        .current_dir(dir)
        .status()?;
    assert!(status.success(), "cargo test failed in {dir:?}");
    Ok(())
}

fn collect_files(
    root: &Path,
    prefix: &Path,
    out: &mut BTreeMap<PathBuf, Vec<u8>>,
) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let rel = prefix.join(entry.file_name());
        if path.is_dir() {
            collect_files(&path, &rel, out)?;
        } else if path.is_file() {
            out.insert(rel, fs::read(&path)?);
        }
    }
    Ok(())
}

fn snapshot(root: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, Box<dyn Error>> {
    let mut out = BTreeMap::new();
    collect_files(root, &PathBuf::new(), &mut out)?;
    Ok(out)
}

#[test]
fn generates_feature_and_passes_cargo_test() -> Result<(), Box<dyn Error>> {
    let dir = unique_dir("feature")?;
    generate_client_core(&dir)?;
    let out = generate_feature(&dir, "home")?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("src/features/home/mod.rs").is_file());
    assert!(dir.join("src/features/home/state.rs").is_file());
    assert!(dir.join("src/features/home/reducer.rs").is_file());
    run_cargo_test(&dir)?;
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn feature_generation_is_deterministic() -> Result<(), Box<dyn Error>> {
    let first = unique_dir("feature-first")?;
    let second = unique_dir("feature-second")?;
    generate_client_core(&first)?;
    generate_client_core(&second)?;
    assert!(generate_feature(&first, "home")?.status.success());
    assert!(generate_feature(&second, "home")?.status.success());
    assert_eq!(snapshot(&first)?, snapshot(&second)?);
    let _ = fs::remove_dir_all(&first);
    let _ = fs::remove_dir_all(&second);
    Ok(())
}

#[test]
fn rejects_invalid_feature_names_and_path_traversal() -> Result<(), Box<dyn Error>> {
    let dir = unique_dir("feature-invalid")?;
    generate_client_core(&dir)?;
    for name in ["Bad", "1abc", "../evil", "a/b", "a\\b", "a-b", "a b"] {
        let out = generate_feature(&dir, name)?;
        assert!(!out.status.success(), "name {name:?} should be rejected");
        assert!(!dir.join("src/features").join(name).exists());
    }
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

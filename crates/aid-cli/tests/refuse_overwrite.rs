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

fn generate_client_core(dir: &Path) -> Result<std::process::Output, Box<dyn Error>> {
    run_aid(&[
        "new-client-core",
        "--name",
        "my-app",
        "--dir",
        dir.to_str().ok_or("dir utf8")?,
        "--framework-path",
        repo_root()?.to_str().ok_or("repo root utf8")?,
    ])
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
fn refuses_to_overwrite_existing_client_core() -> Result<(), Box<dyn Error>> {
    let dir = unique_dir("refuse-client-core")?;
    assert!(generate_client_core(&dir)?.status.success());
    fs::write(dir.join("Cargo.toml"), "sentinel\n")?;
    let before = snapshot(&dir)?;
    let out = generate_client_core(&dir)?;
    assert!(!out.status.success());
    assert_eq!(snapshot(&dir)?, before);
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn refuses_to_overwrite_existing_feature() -> Result<(), Box<dyn Error>> {
    let dir = unique_dir("refuse-feature")?;
    assert!(generate_client_core(&dir)?.status.success());
    assert!(generate_feature(&dir, "home")?.status.success());
    fs::write(dir.join("src/features/home/mod.rs"), "sentinel\n")?;
    let before = snapshot(&dir)?;
    let out = generate_feature(&dir, "home")?;
    assert!(!out.status.success());
    assert_eq!(snapshot(&dir)?, before);
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

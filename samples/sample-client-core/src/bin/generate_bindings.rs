use std::error::Error;
use std::path::{Path, PathBuf};

use camino::{Utf8Path, Utf8PathBuf};
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage};
use uniffi_bindgen::{BindgenPaths, BindgenPathsLayer};

/// Resolves crate roots for the sample and framework crates from
/// `CARGO_MANIFEST_DIR`, so their `uniffi.toml` files are found
/// regardless of the current working directory.
struct RepoCrateRoots;

impl BindgenPathsLayer for RepoCrateRoots {
    fn get_crate_root(&self, crate_name: &str) -> Option<Utf8PathBuf> {
        match crate_name {
            "sample_client_core" | "sample-client-core" => {
                Some(Utf8Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf())
            }
            "aid_mvvm_core" | "aid-mvvm-core" => {
                let manifest = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
                let parent = manifest.parent()?;
                let repo_root = parent.parent()?;
                Some(repo_root.join("crates").join("aid-mvvm-core"))
            }
            "aid_mvvm_router" | "aid-mvvm-router" => {
                let manifest = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
                let parent = manifest.parent()?;
                let repo_root = parent.parent()?;
                Some(repo_root.join("crates").join("aid-mvvm-router"))
            }
            _ => None,
        }
    }
}

fn parse_args(args: &[String]) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let mut library: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut index = 1usize;
    while index < args.len() {
        match args.get(index).map(String::as_str) {
            Some("--library") => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--library requires a value".into());
                };
                library = Some(PathBuf::from(value));
                index += 2;
            }
            Some("--out-dir") => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--out-dir requires a value".into());
                };
                out_dir = Some(PathBuf::from(value));
                index += 2;
            }
            Some(other) => return Err(format!("unknown argument: {other}").into()),
            None => break,
        }
    }
    let Some(library) = library else {
        return Err("--library is required".into());
    };
    let Some(out_dir) = out_dir else {
        return Err("--out-dir is required".into());
    };
    Ok((library, out_dir))
}

fn generate(
    library: &Path,
    out_dir: &Path,
    language: TargetLanguage,
    subdir: &str,
) -> Result<(), Box<dyn Error>> {
    let target_dir = out_dir.join(subdir);
    std::fs::create_dir_all(&target_dir)?;
    let source = Utf8PathBuf::from_path_buf(library.to_path_buf())
        .map_err(|_| "library path is not valid UTF-8")?;
    let out =
        Utf8PathBuf::from_path_buf(target_dir).map_err(|_| "out-dir path is not valid UTF-8")?;
    let mut paths = BindgenPaths::default();
    paths.add_layer(RepoCrateRoots);
    uniffi_bindgen::bindings::generate_with_bindgen_paths(
        GenerateOptions {
            languages: vec![language],
            source,
            out_dir: out,
            crate_filter: None,
            metadata_no_deps: false,
            ..Default::default()
        },
        paths,
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (library, out_dir) = parse_args(&args)?;
    generate(&library, &out_dir, TargetLanguage::Swift, "swift")?;
    generate(&library, &out_dir, TargetLanguage::Kotlin, "kotlin")?;
    generate(&library, &out_dir, TargetLanguage::Python, "python")?;
    Ok(())
}

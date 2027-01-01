use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

const DEFAULT_FRAMEWORK_TAG: &str = "v0.1.1";
const FRAMEWORK_GIT: &str = "https://github.com/aid-mvvm/aid-mvvm";

fn err(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::from(2)
}

fn is_lower_alpha(c: char) -> bool {
    c.is_ascii_lowercase()
}

fn is_lower_alnum(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn valid_prefix(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if is_lower_alpha(c) => {}
        _ => return false,
    }
    chars.all(|c| is_lower_alnum(c) || c == '-')
}

fn valid_feature(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if is_lower_alpha(c) => {}
        _ => return false,
    }
    chars.all(|c| is_lower_alnum(c) || c == '_')
}

fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && !tag
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == '\\')
}

fn package_name(prefix: &str) -> String {
    if prefix.ends_with("-client-core") {
        prefix.to_string()
    } else {
        format!("{prefix}-client-core")
    }
}

fn pascal(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn hyphen(name: &str) -> String {
    name.replace('_', "-")
}

fn substitute(template: &str, vars: &BTreeMap<&str, String>) -> String {
    let mut out = template.to_string();
    for (key, value) in vars {
        // Identifier-safe form used by templates that are scanned as source.
        out = out.replace(&format!("__{key}__"), value);
        // Legacy form retained for templates not yet converted.
        out = out.replace(&format!("{{{{{key}}}}}"), value);
    }
    out
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(format!("unsafe path: {rel}"));
    }
    for component in rel_path.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("unsafe path: {rel}"));
            }
        }
    }
    Ok(base.join(rel_path))
}

struct Planned {
    rel: String,
    content: String,
    create: bool,
    executable: bool,
}

fn rollback_created(base: &Path, plan: &[Planned], base_existed: bool) {
    for item in plan.iter().rev() {
        if let Ok(path) = safe_join(base, &item.rel) {
            let _ = fs::remove_file(&path);
        }
    }
    let mut dirs: Vec<PathBuf> = plan
        .iter()
        .filter_map(|item| safe_join(base, &item.rel).ok())
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    dirs.dedup();
    for dir in dirs {
        let _ = fs::remove_dir(&dir);
    }
    if !base_existed {
        let _ = fs::remove_dir(base);
    }
}

struct Backup {
    path: PathBuf,
    bytes: Vec<u8>,
}

fn apply_plan(base: &Path, plan: &[Planned]) -> Result<(), String> {
    let mut conflicts: Vec<String> = Vec::new();
    for item in plan {
        if item.create {
            let path = safe_join(base, &item.rel)?;
            if path.exists() {
                conflicts.push(item.rel.clone());
            }
        }
    }
    if !conflicts.is_empty() {
        conflicts.sort();
        return Err(format!(
            "refusing to overwrite existing files: {}",
            conflicts.join(", ")
        ));
    }
    let mut backups: Vec<Backup> = Vec::new();
    for item in plan {
        if !item.create {
            let path = safe_join(base, &item.rel)?;
            let bytes = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", item.rel))?;
            backups.push(Backup { path, bytes });
        }
    }
    let mut created_files: Vec<PathBuf> = Vec::new();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut result: Result<(), String> = Ok(());
    for item in plan {
        let path = match safe_join(base, &item.rel) {
            Ok(p) => p,
            Err(e) => {
                result = Err(e);
                break;
            }
        };
        if let Some(parent) = path.parent() {
            let mut chain: Vec<PathBuf> = Vec::new();
            let mut cur = parent.to_path_buf();
            while !cur.exists() {
                chain.push(cur.clone());
                if !cur.pop() {
                    break;
                }
            }
            if let Err(e) = fs::create_dir_all(parent) {
                result = Err(format!("cannot create directory {}: {e}", parent.display()));
                break;
            }
            for dir in chain.into_iter().rev() {
                created_dirs.push(dir);
            }
        }
        if let Err(e) = fs::write(&path, item.content.as_bytes()) {
            result = Err(format!("cannot write {}: {e}", item.rel));
            break;
        }
        #[cfg(unix)]
        if item.executable {
            use std::os::unix::fs::PermissionsExt;
            if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(0o755)) {
                result = Err(format!("cannot make {} executable: {e}", item.rel));
                break;
            }
        }
        if item.create {
            created_files.push(path);
        }
    }
    if result.is_err() {
        for path in created_files.iter().rev() {
            let _ = fs::remove_file(path);
        }
        for backup in backups.iter().rev() {
            let _ = fs::write(&backup.path, &backup.bytes);
        }
        for dir in created_dirs.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
    }
    result
}

fn parse_options(args: &[String], allowed: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if !arg.starts_with("--") {
            return Err(format!("unexpected positional argument: {arg}"));
        }
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (arg.clone(), None),
        };
        if !allowed.contains(&name.as_str()) {
            return Err(format!("unknown argument: {name}"));
        }
        if out.contains_key(&name) {
            return Err(format!("duplicate argument: {name}"));
        }
        match inline {
            Some(v) => {
                if v.is_empty() {
                    return Err(format!("{name} requires a non-empty value"));
                }
                out.insert(name, v);
                i += 1;
            }
            None => {
                let Some(value) = args.get(i + 1) else {
                    return Err(format!("{name} requires a value"));
                };
                if value.starts_with("--") {
                    return Err(format!("{name} requires a value"));
                }
                out.insert(name, value.clone());
                i += 2;
            }
        }
    }
    Ok(out)
}

fn required<'a>(opts: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    opts.get(key)
        .map(String::as_str)
        .ok_or_else(|| format!("missing required argument: --{key}"))
}

fn framework_dep_featured(name: &str, feature: &str, opts: &BTreeMap<String, String>) -> String {
    let features = format!(", features = [\"{feature}\"]");
    if let Some(path) = opts.get("--framework-path") {
        let path_buf = Path::new(path);
        let resolved = if path_buf.join("crates/aid-mvvm-core/Cargo.toml").is_file() {
            if name == "aid-mvvm-router" {
                path_buf.join("crates/aid-mvvm-router")
            } else {
                path_buf.join("crates/aid-mvvm-core")
            }
        } else if path_buf.file_name().map(|n| n == "crates").unwrap_or(false)
            && path_buf.join("aid-mvvm-core/Cargo.toml").is_file()
        {
            path_buf.join(name)
        } else if path_buf.join("Cargo.toml").is_file()
            && path_buf
                .file_name()
                .map(|n| n == "aid-mvvm-core")
                .unwrap_or(false)
        {
            if name == "aid-mvvm-router" {
                path_buf
                    .parent()
                    .map(|parent| parent.join("aid-mvvm-router"))
                    .unwrap_or_else(|| path_buf.to_path_buf())
            } else {
                path_buf.to_path_buf()
            }
        } else if path_buf.join("Cargo.toml").is_file()
            && path_buf
                .file_name()
                .map(|n| n == "aid-mvvm-router")
                .unwrap_or(false)
        {
            if name == "aid-mvvm-core" {
                path_buf
                    .parent()
                    .map(|parent| parent.join("aid-mvvm-core"))
                    .unwrap_or_else(|| path_buf.to_path_buf())
            } else {
                path_buf.to_path_buf()
            }
        } else {
            path_buf.to_path_buf()
        };
        format!(
            "{name} = {{ path = \"{}\"{} }}",
            resolved.display(),
            features
        )
    } else {
        let tag = opts
            .get("--framework-tag")
            .map(String::as_str)
            .unwrap_or(DEFAULT_FRAMEWORK_TAG);
        format!("{name} = {{ git = \"{FRAMEWORK_GIT}\", tag = \"{tag}\"{features} }}")
    }
}

fn cmd_new_client_core(args: &[String]) -> Result<(), String> {
    let opts = parse_options(
        args,
        &["--name", "--dir", "--framework-tag", "--framework-path"],
    )?;
    let name = required(&opts, "--name")?.to_string();
    let dir = required(&opts, "--dir")?.to_string();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name == ".."
        || !valid_prefix(&name)
    {
        return Err(format!("invalid client-core prefix: {name}"));
    }
    if let Some(tag) = opts.get("--framework-tag").filter(|tag| !valid_tag(tag)) {
        return Err(format!("invalid framework tag: {tag}"));
    }
    if opts
        .get("--framework-path")
        .is_some_and(|path| path.is_empty() || path.contains('\n'))
    {
        return Err("invalid framework path".to_string());
    }
    let pkg = package_name(&name);
    let mut vars: BTreeMap<&str, String> = BTreeMap::new();
    vars.insert("PREFIX", name.clone());
    vars.insert("PACKAGE", pkg.clone());
    vars.insert("CRATE_NAME", pkg.replace('-', "_"));
    vars.insert(
        "FRAMEWORK_CORE_NATIVE",
        framework_dep_featured("aid-mvvm-core", "uniffi", &opts),
    );
    vars.insert(
        "FRAMEWORK_ROUTER_NATIVE",
        framework_dep_featured("aid-mvvm-router", "uniffi", &opts),
    );
    vars.insert(
        "FRAMEWORK_CORE_WASM",
        framework_dep_featured("aid-mvvm-core", "wasm", &opts),
    );
    vars.insert(
        "FRAMEWORK_ROUTER_WASM",
        framework_dep_featured("aid-mvvm-router", "wasm", &opts),
    );
    let files: Vec<(&str, &str)> = vec![
        (
            "Cargo.toml",
            include_str!("../templates/client-core/Cargo.toml"),
        ),
        (
            "README.md",
            include_str!("../templates/client-core/README.md"),
        ),
        (
            ".gitignore",
            include_str!("../templates/client-core/gitignore"),
        ),
        (
            "uniffi.toml",
            include_str!("../templates/client-core/uniffi.toml"),
        ),
        (
            "scripts/verify.sh",
            include_str!("../templates/client-core/scripts/verify.sh"),
        ),
        (
            "scripts/generate-bindings.sh",
            include_str!("../templates/client-core/scripts/generate-bindings.sh"),
        ),
        (
            "scripts/build-wasm-bindings.sh",
            include_str!("../templates/client-core/scripts/build-wasm-bindings.sh"),
        ),
        (
            "src/lib.rs",
            include_str!("../templates/client-core/src/lib.rs"),
        ),
        (
            "src/config.rs",
            include_str!("../templates/client-core/src/config.rs"),
        ),
        (
            "src/navigation.rs",
            include_str!("../templates/client-core/src/navigation.rs"),
        ),
        (
            "src/engine.rs",
            include_str!("../templates/client-core/src/engine.rs"),
        ),
        (
            "src/features/mod.rs",
            include_str!("../templates/client-core/src/features/mod.rs"),
        ),
        (
            "src/bindings/mod.rs",
            include_str!("../templates/client-core/src/bindings/mod.rs"),
        ),
        (
            "src/bindings/uniffi_facade.rs",
            include_str!("../templates/client-core/src/bindings/uniffi_facade.rs"),
        ),
        (
            "src/bindings/wasm_facade.rs",
            include_str!("../templates/client-core/src/bindings/wasm_facade.rs"),
        ),
        (
            "src/bin/generate_bindings.rs",
            include_str!("../templates/client-core/src/bin/generate_bindings.rs"),
        ),
        (
            "tests/client_core_smoke.rs",
            include_str!("../templates/client-core/tests/client_core_smoke.rs"),
        ),
    ];
    let base = PathBuf::from(&dir);
    if base.exists() && !base.is_dir() {
        return Err(format!("--dir is not a directory: {dir}"));
    }
    let plan: Vec<Planned> = files
        .into_iter()
        .map(|(rel, tpl)| Planned {
            executable: matches!(
                rel,
                "scripts/verify.sh"
                    | "scripts/generate-bindings.sh"
                    | "scripts/build-wasm-bindings.sh"
            ),
            rel: rel.to_string(),
            content: substitute(tpl, &vars),
            create: true,
        })
        .collect();
    let base_existed = base.exists();
    if !base_existed {
        fs::create_dir_all(&base).map_err(|e| format!("cannot create directory {dir}: {e}"))?;
    }
    apply_plan(&base, &plan)?;
    let status = Command::new("cargo")
        .args(["generate-lockfile"])
        .current_dir(&base)
        .status()
        .map_err(|e| format!("cannot run cargo generate-lockfile in {dir}: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(base.join("Cargo.lock"));
        rollback_created(&base, &plan, base_existed);
        return Err(format!(
            "cargo generate-lockfile failed in {dir} (exit status: {status})"
        ));
    }
    Ok(())
}

fn sorted_mod_insertion(existing: &str, feature: &str) -> String {
    let decl = format!("pub mod {feature};");
    if existing.lines().any(|l| l.trim() == decl) {
        return existing.to_string();
    }
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    let insert_at = lines.iter().position(|line| {
        line.trim()
            .strip_prefix("pub mod ")
            .and_then(|rest| rest.strip_suffix(';'))
            .is_some_and(|name| name > feature)
    });
    match insert_at {
        Some(idx) => lines.insert(idx, decl),
        None => {
            if !lines.is_empty() && lines.last().map(String::as_str) != Some("") {
                lines.push(String::new());
            }
            lines.push(decl);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn crate_name_from_cargo_toml(base: &Path) -> Result<String, String> {
    let content = fs::read_to_string(base.join("Cargo.toml"))
        .map_err(|e| format!("cannot read Cargo.toml: {e}"))?;
    for line in content.lines() {
        let trimmed = line.trim();
        let inner = trimmed
            .strip_prefix("name")
            .map(|rest| rest.trim_start_matches([' ', '=']).trim())
            .and_then(|rest| rest.strip_prefix('"'))
            .and_then(|s| s.strip_suffix('"'));
        if let Some(inner) = inner.filter(|s| !s.is_empty()) {
            return Ok(inner.replace('-', "_"));
        }
    }
    Err("Cargo.toml does not declare a package name".to_string())
}

fn cmd_new_feature(args: &[String]) -> Result<(), String> {
    let opts = parse_options(args, &["--name", "--dir"])?;
    let name = required(&opts, "--name")?.to_string();
    let dir = required(&opts, "--dir")?.to_string();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name == ".."
        || !valid_feature(&name)
    {
        return Err(format!("invalid feature name: {name}"));
    }
    let base = PathBuf::from(&dir);
    if !base.is_dir() {
        return Err(format!("client-core directory not found: {dir}"));
    }
    if !base.join("Cargo.toml").is_file() || !base.join("src/lib.rs").is_file() {
        return Err(format!(
            "{dir} is not a client-core directory (missing Cargo.toml or src/lib.rs)"
        ));
    }
    let feature_dir = base.join("src/features").join(&name);
    if feature_dir.exists() {
        return Err(format!(
            "feature directory already exists: {}",
            feature_dir.display()
        ));
    }
    let pascal_name = pascal(&name);
    let mut vars: BTreeMap<&str, String> = BTreeMap::new();
    vars.insert("FEATURE", name.clone());
    vars.insert("FEATURE_PASCAL", pascal_name.clone());
    vars.insert("FEATURE_HYPHEN", hyphen(&name));
    vars.insert("CRATE_NAME", crate_name_from_cargo_toml(&base)?);
    let files: Vec<(&str, &str)> = vec![
        (
            format!("src/features/{name}/mod.rs").leak(),
            include_str!("../templates/feature/mod.rs"),
        ),
        (
            format!("src/features/{name}/state.rs").leak(),
            include_str!("../templates/feature/state.rs"),
        ),
        (
            format!("src/features/{name}/event.rs").leak(),
            include_str!("../templates/feature/event.rs"),
        ),
        (
            format!("src/features/{name}/effect.rs").leak(),
            include_str!("../templates/feature/effect.rs"),
        ),
        (
            format!("src/features/{name}/reducer.rs").leak(),
            include_str!("../templates/feature/reducer.rs"),
        ),
        (
            format!("src/features/{name}/routes.rs").leak(),
            include_str!("../templates/feature/routes.rs"),
        ),
        (
            format!("src/features/{name}/tests/mod.rs").leak(),
            include_str!("../templates/feature/tests/mod.rs"),
        ),
        (
            format!("src/features/{name}/tests/reducer.rs").leak(),
            include_str!("../templates/feature/tests/reducer.rs"),
        ),
        (
            format!("src/features/{name}/tests/sequences.rs").leak(),
            include_str!("../templates/feature/tests/sequences.rs"),
        ),
        (
            format!("tests/{name}_conformance.rs").leak(),
            include_str!("../templates/feature/tests/conformance.rs"),
        ),
        (
            format!("fixtures/{name}/initial_sequence.json").leak(),
            include_str!("../templates/feature/fixtures/initial_sequence.json"),
        ),
        (
            format!("platforms/swiftui/{pascal_name}View.swift").leak(),
            include_str!("../templates/feature/platforms/swiftui/View.swift"),
        ),
        (
            format!("platforms/compose/{pascal_name}Screen.kt").leak(),
            include_str!("../templates/feature/platforms/compose/Screen.kt"),
        ),
        (
            format!("platforms/react/{}-view.tsx", hyphen(&name)).leak(),
            include_str!("../templates/feature/platforms/react/view.tsx"),
        ),
    ];
    let mut plan: Vec<Planned> = files
        .into_iter()
        .map(|(rel, tpl)| Planned {
            rel: rel.to_string(),
            content: substitute(tpl, &vars),
            create: true,
            executable: false,
        })
        .collect();
    let features_mod = base.join("src/features/mod.rs");
    if features_mod.is_file() {
        let existing = fs::read_to_string(&features_mod)
            .map_err(|e| format!("cannot read src/features/mod.rs: {e}"))?;
        if existing
            .lines()
            .any(|l| l.trim() == format!("pub mod {name};"))
        {
            return Err(format!(
                "feature {name} is already declared in src/features/mod.rs"
            ));
        }
        plan.push(Planned {
            rel: "src/features/mod.rs".to_string(),
            content: sorted_mod_insertion(&existing, &name),
            create: false,
            executable: false,
        });
    } else {
        plan.push(Planned {
            rel: "src/features/mod.rs".to_string(),
            content: format!("pub mod {name};\n"),
            create: true,
            executable: false,
        });
    }
    let lib_path = base.join("src/lib.rs");
    let lib_existing =
        fs::read_to_string(&lib_path).map_err(|e| format!("cannot read src/lib.rs: {e}"))?;
    if !lib_existing
        .lines()
        .any(|l| l.trim() == "pub mod features;")
    {
        let mut content = lib_existing.clone();
        content.push_str(if content.ends_with('\n') { "" } else { "\n" });
        content.push_str("pub mod features;\n");
        plan.push(Planned {
            rel: "src/lib.rs".to_string(),
            content,
            create: false,
            executable: false,
        });
    }
    apply_plan(&base, &plan)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("error: missing command");
        eprintln!(
            "Usage: aid new-client-core --name <prefix> --dir <target-directory> [--framework-tag <tag>] [--framework-path <path>]"
        );
        eprintln!("       aid new-feature --name <feature_name> --dir <client-core-directory>");
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let result = match command.as_str() {
        "new-client-core" => cmd_new_client_core(rest),
        "new-feature" => cmd_new_feature(rest),
        other => Err(format!("unknown command: {other}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => err(&msg),
    }
}

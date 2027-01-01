use aid_mvvm_generate::{check, generate};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let Some(subcommand) = args.get(1) else {
        return Err("usage: aid-mvvm-generate <generate|check> --manifest PATH".into());
    };
    if subcommand != "generate" && subcommand != "check" {
        return Err(format!("unknown subcommand: {subcommand}").into());
    }
    let mut manifest: Option<PathBuf> = None;
    let mut index = 2usize;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--manifest" {
            let Some(value) = args.get(index + 1) else {
                return Err("--manifest requires a value".into());
            };
            manifest = Some(PathBuf::from(value));
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--manifest=") {
            if value.is_empty() {
                return Err("--manifest requires a value".into());
            }
            manifest = Some(PathBuf::from(value));
            index += 1;
        } else {
            return Err(format!("unknown argument: {arg}").into());
        }
    }
    let Some(manifest) = manifest else {
        return Err("--manifest is required".into());
    };
    if subcommand == "generate" {
        generate(&manifest).map_err(|err| -> Box<dyn std::error::Error> { err.into() })
    } else {
        check(&manifest).map_err(|err| -> Box<dyn std::error::Error> { err.into() })
    }
}

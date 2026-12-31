use std::io::{self, Write};

fn parse_args(args: &[String]) -> Result<(String, Option<String>), String> {
    let mut input: Option<String> = None;
    let mut out: Option<String> = None;
    let mut index = 1usize;
    while index < args.len() {
        match args.get(index).map(String::as_str) {
            Some("--out") => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--out requires a value".to_string());
                };
                out = Some(value.clone());
                index += 2;
            }
            Some("--help") | Some("-h") => {
                return Err("usage: replay-golden <sequence.json> [--out <path>]".to_string());
            }
            Some(value) if input.is_none() => {
                input = Some(value.to_string());
                index += 1;
            }
            Some(value) => {
                return Err(format!(
                    "unexpected argument: {value} (usage: replay-golden <sequence.json> [--out <path>])"
                ));
            }
            None => index += 1,
        }
    }
    let Some(input) = input else {
        return Err("usage: replay-golden <sequence.json> [--out <path>]".to_string());
    };
    Ok((input, out))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let (input_path, out_path) = parse_args(&args)?;

    let sequence_json = std::fs::read_to_string(&input_path)
        .map_err(|error| format!("failed to read {input_path}: {error}"))?;
    let output = sample_client_core::conformance::replay(&sequence_json)?;

    match out_path {
        Some(path) => {
            std::fs::write(&path, output)
                .map_err(|error| format!("failed to write {path}: {error}"))?;
        }
        None => {
            let stdout = io::stdout();
            let mut handle = stdout.lock();
            handle
                .write_all(output.as_bytes())
                .map_err(|error| format!("failed to write to stdout: {error}"))?;
            handle
                .flush()
                .map_err(|error| format!("failed to flush stdout: {error}"))?;
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

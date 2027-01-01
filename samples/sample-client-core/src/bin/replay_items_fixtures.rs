use std::path::PathBuf;

fn main() {
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if args.is_empty() {
        eprintln!("usage: replay_items_fixtures <fixture-file-or-directory> [...]");
        std::process::exit(2);
    }
    if let Err(error) = sample_client_core::items_conformance::replay_paths(&args) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
    println!("ok: items fixtures match");
}

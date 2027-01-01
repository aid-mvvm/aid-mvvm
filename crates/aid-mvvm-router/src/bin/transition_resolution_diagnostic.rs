use std::time::Instant;

use aid_mvvm_router::{
    NavigationTransitionDefaults, NavigationTransitionKind, Route, RouterError, SerializedRoute,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum DiagnosticRoute {
    Root,
    Detail,
}

impl Route for DiagnosticRoute {
    fn to_serialized(&self) -> SerializedRoute {
        match self {
            Self::Root => SerializedRoute::from_path("/root").unwrap_or(SerializedRoute {
                path: "/root".to_owned(),
                params: Vec::new(),
            }),
            Self::Detail => SerializedRoute::from_path("/detail").unwrap_or(SerializedRoute {
                path: "/detail".to_owned(),
                params: Vec::new(),
            }),
        }
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        match serialized.path.as_str() {
            "/detail" => Ok(Self::Detail),
            _ => Ok(Self::Root),
        }
    }
}

fn main() {
    let iterations: u64 = 10_000;
    let defaults = NavigationTransitionDefaults::default();
    let route = DiagnosticRoute::Detail;

    let start = Instant::now();
    for _ in 0..iterations {
        let mut next_sequence_id: u64 = 0;
        let resolved = match aid_mvvm_router::resolve_navigation_transition(
            NavigationTransitionKind::Push,
            Some(&route),
            None,
            None,
            &defaults,
            None,
            &mut next_sequence_id,
        ) {
            Ok(resolved) => resolved,
            Err(error) => {
                eprintln!("failed to resolve transition: {error}");
                std::process::exit(1);
            }
        };
        if resolved.kind != NavigationTransitionKind::Push {
            eprintln!("unexpected transition kind: {:?}", resolved.kind);
            std::process::exit(1);
        }
    }
    let elapsed = start.elapsed();
    let avg_ns_per_resolution = elapsed.as_nanos() / u128::from(iterations);
    println!(
        "iterations={} elapsed_ms={} avg_ns_per_resolution={}",
        iterations,
        elapsed.as_millis(),
        avg_ns_per_resolution
    );
}

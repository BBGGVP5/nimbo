//! Subscription parse benchmark used by `tools/perf/bench-subscription-parse.ps1`.
//!
//! Run with:
//!   cargo run --release -p nimbo-subscription --example bench_parse
//!
//! The fixture is one plain share-link per line; the benchmark base64-encodes it
//! the same way panels do (and the way the shared Kotlin benchmark does) before
//! parsing, so both sides measure the same payload.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine as _;

const ITERATIONS: usize = 100;
const WARMUP: usize = 20;

fn fixture_path() -> PathBuf {
    if let Some(arg) = std::env::args().nth(1) {
        return PathBuf::from(arg);
    }
    if let Ok(path) = std::env::var("NIMBO_PERF_FIXTURE") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/perf/fixtures/subscription-50.links")
}

fn percentile(sorted: &[Duration], percentile: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = ((sorted.len() - 1) as f64 * percentile).round() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

fn main() {
    let path = fixture_path();
    let links = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let payload = base64::engine::general_purpose::STANDARD.encode(links.as_bytes());

    let expected = links.lines().filter(|line| !line.trim().is_empty()).count();
    let servers = nimbo_subscription::parse_aggregate(&payload).expect("fixture must parse");
    assert_eq!(
        servers.len(),
        expected,
        "parser dropped nodes: {} of {expected}",
        servers.len()
    );

    for _ in 0..WARMUP {
        let parsed = nimbo_subscription::parse_aggregate(&payload).expect("warmup parse");
        assert_eq!(parsed.len(), expected);
    }

    let mut samples = Vec::with_capacity(ITERATIONS);
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        let parsed = nimbo_subscription::parse_aggregate(&payload).expect("parse");
        samples.push(start.elapsed());
        assert_eq!(parsed.len(), expected);
    }
    samples.sort_unstable();

    let p50 = percentile(&samples, 0.50);
    let p95 = percentile(&samples, 0.95);
    let total: Duration = samples.iter().sum();
    let mean = total / ITERATIONS as u32;

    println!(
        "{{\"bench\":\"rust\",\"fixture\":\"{}\",\"nodes\":{expected},\"payloadBytes\":{},\"iterations\":{ITERATIONS},\"p50Ms\":{:.4},\"p95Ms\":{:.4},\"meanMs\":{:.4}}}",
        path.display(),
        payload.len(),
        millis(p50),
        millis(p95),
        millis(mean),
    );
}

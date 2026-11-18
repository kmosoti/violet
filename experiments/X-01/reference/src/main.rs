use std::{collections::BTreeMap, env, fs};
use violet_x01_reference::{
    Candidate, Measurement, Result, fixture, measurement, sections, validate_candidate,
};

fn compare(burn_path: &str, candle_path: &str) -> Result<bool> {
    let fixture = fixture();
    let reference = fixture.reference();
    if fixture.expected() != reference {
        return Err("computed CPU reference disagrees with frozen fixture".into());
    }

    let mut candidates = Vec::new();
    for (backend, path) in [
        ("burn-cubecl-cuda", burn_path),
        ("candle-cuda", candle_path),
    ] {
        let data = fs::read(path)?;
        let candidate: Candidate = serde_json::from_slice(&data)?;
        validate_candidate(&candidate, backend)?;
        candidates.push(candidate);
    }
    if candidates[0].toolkit != candidates[1].toolkit {
        return Err("candidate outputs must use the same CUDA toolkit".into());
    }

    let mut passed = true;
    let mut comparisons = BTreeMap::new();
    for candidate in &candidates {
        let mut metrics = BTreeMap::<&str, Measurement>::new();
        for (name, actual, expected) in sections(&candidate.values, &reference) {
            let measured = measurement(actual, expected, &fixture)?;
            passed &= measured.passed;
            metrics.insert(name, measured);
        }
        comparisons.insert(candidate.backend.as_str(), metrics);
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "fixture": candidates[0].fixture,
            "toolkit": candidates[0].toolkit,
            "passed": passed,
            "against_cpu_reference": comparisons,
        }))?
    );
    Ok(passed)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [mode] if mode == "reference" => {
            let fixture = fixture();
            let values = fixture.reference();
            if values != fixture.expected() {
                return Err("computed CPU reference disagrees with frozen fixture".into());
            }
            println!("{}", serde_json::to_string_pretty(&values)?);
            Ok(())
        }
        [mode, burn, candle] if mode == "compare" => {
            if compare(burn, candle)? {
                Ok(())
            } else {
                Err("numerical parity failed".into())
            }
        }
        _ => Err("usage: violet-x01-reference reference | compare BURN.json CANDLE.json".into()),
    }
}

use serde::{Deserialize, Serialize};
use std::error::Error;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const FIXTURE_ID: &str = "affine-fp32-v1";

#[derive(Deserialize)]
pub struct Fixture {
    pub rows: usize,
    pub cols: usize,
    pub batch: usize,
    pub inputs: [[f32; 3]; 2],
    pub weights: [[f32; 2]; 3],
    pub targets: [[f32; 2]; 2],
    pub learning_rate: f32,
    pub forward: [[f32; 2]; 2],
    pub loss: f32,
    pub gradient: [[f32; 2]; 3],
    pub updated_weights: [[f32; 2]; 3],
    pub absolute_tolerance: f32,
    pub relative_tolerance: f32,
}

pub fn fixture() -> Fixture {
    let fixture: Fixture = serde_json::from_str(include_str!("../../fixture/affine-fp32-v1.json"))
        .expect("embedded frozen fixture");
    assert_eq!((fixture.batch, fixture.rows, fixture.cols), (2, 3, 2));
    fixture
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct Values {
    pub forward: Vec<f32>,
    pub loss: f32,
    pub gradient: Vec<f32>,
    pub updated_weights: Vec<f32>,
}

impl Fixture {
    pub fn expected(&self) -> Values {
        Values {
            forward: self.forward.into_iter().flatten().collect(),
            loss: self.loss,
            gradient: self.gradient.into_iter().flatten().collect(),
            updated_weights: self.updated_weights.into_iter().flatten().collect(),
        }
    }

    pub fn reference(&self) -> Values {
        let mut forward = Vec::new();
        let mut loss = 0.;
        let mut gradient = [[0.; 2]; 3];
        for (x, targets) in self.inputs.iter().zip(self.targets) {
            for (column, target) in targets.into_iter().enumerate() {
                let prediction = x
                    .iter()
                    .zip(self.weights)
                    .map(|(&feature, weights)| feature * weights[column])
                    .sum::<f32>();
                forward.push(prediction);
                let error = prediction - target;
                loss += error * error / 4.;
                for (row, &feature) in x.iter().enumerate() {
                    gradient[row][column] += error * feature / 2.;
                }
            }
        }
        Values {
            forward,
            loss,
            gradient: gradient.into_iter().flatten().collect(),
            updated_weights: self
                .weights
                .into_iter()
                .flatten()
                .zip(gradient.into_iter().flatten())
                .map(|(weight, derivative)| weight - self.learning_rate * derivative)
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Candidate {
    pub fixture: String,
    pub backend: String,
    pub toolkit: String,
    pub dtype: String,
    pub synchronized_step_ns: u64,
    pub values: Values,
}

impl Candidate {
    pub fn write(self) -> Result<()> {
        let fixture = fixture();
        validate_candidate(&self, &self.backend)?;
        // Refuse nonfinite outputs before serialization can replace them with null.
        for (_, actual, expected) in sections(&self.values, &fixture.expected()) {
            measurement(actual, expected, &fixture)?;
        }
        serde_json::to_writer_pretty(std::io::stdout().lock(), &self)?;
        println!();
        Ok(())
    }
}

pub fn require_explicit_cuda_device() -> Result<()> {
    let devices = std::env::var("CUDA_VISIBLE_DEVICES").unwrap_or_default();
    if devices.is_empty() || devices == "-1" || devices.contains(',') {
        return Err("a qualified GPU worker must expose exactly one CUDA device".into());
    }
    Ok(())
}

pub fn validate_candidate(candidate: &Candidate, backend: &str) -> Result<()> {
    if candidate.backend != backend
        || candidate.fixture != FIXTURE_ID
        || candidate.dtype != "f32"
        || !matches!(candidate.toolkit.as_str(), "13.5" | "13.4.3")
    {
        return Err("wrong backend, fixture, toolkit or dtype".into());
    }
    Ok(())
}

pub fn sections<'a>(
    actual: &'a Values,
    expected: &'a Values,
) -> [(&'static str, &'a [f32], &'a [f32]); 4] {
    [
        ("forward", &actual.forward, &expected.forward),
        (
            "loss",
            std::slice::from_ref(&actual.loss),
            std::slice::from_ref(&expected.loss),
        ),
        ("gradient", &actual.gradient, &expected.gradient),
        (
            "sgd_weights",
            &actual.updated_weights,
            &expected.updated_weights,
        ),
    ]
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Measurement {
    pub max_absolute_error: f64,
    pub mean_absolute_error: f64,
    pub passed: bool,
}

pub fn measurement(actual: &[f32], expected: &[f32], fixture: &Fixture) -> Result<Measurement> {
    if actual.is_empty() || actual.len() != expected.len() {
        return Err("dimension mismatch".into());
    }
    let mut passed = true;
    let mut max: f64 = 0.;
    let mut sum = 0.;
    for (&actual, &expected) in actual.iter().zip(expected) {
        if !actual.is_finite() || !expected.is_finite() {
            return Err("nonfinite tensor value".into());
        }
        let error = (f64::from(actual) - f64::from(expected)).abs();
        let limit = f64::from(fixture.absolute_tolerance)
            + f64::from(fixture.relative_tolerance) * f64::from(expected).abs();
        passed &= error <= limit;
        max = max.max(error);
        sum += error;
    }
    Ok(Measurement {
        max_absolute_error: max,
        mean_absolute_error: sum / actual.len() as f64,
        passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_arithmetic_equals_frozen_fixture() {
        let fixture = fixture();
        assert_eq!(fixture.reference(), fixture.expected());
    }

    #[test]
    fn comparison_checks_finiteness_shape_and_combined_tolerance() {
        let fixture = fixture();
        assert!(measurement(&[f32::NAN], &[0.], &fixture).is_err());
        assert!(measurement(&[f32::INFINITY], &[0.], &fixture).is_err());
        assert!(measurement(&[], &[0.], &fixture).is_err());
        assert!(measurement(&[1.000001], &[1.], &fixture).unwrap().passed);
        assert!(!measurement(&[1.000003], &[1.], &fixture).unwrap().passed);
    }
}

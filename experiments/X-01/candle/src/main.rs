use candle_core::{DType, Device, Tensor, Var};
use std::time::Instant;
use violet_x01_reference::{
    Candidate, FIXTURE_ID, Result, Values, fixture, require_explicit_cuda_device,
};

fn matrix(tensor: &Tensor, dims: [usize; 2]) -> Result<Vec<f32>> {
    if !tensor.device().is_cuda() || tensor.dtype() != DType::F32 || tensor.dims() != dims {
        return Err("Candle tensor backend, dtype or shape mismatch".into());
    }
    Ok(tensor.flatten_all()?.to_vec1::<f32>()?)
}

fn main() -> Result<()> {
    require_explicit_cuda_device()?;
    let f = fixture();
    candle_core::cuda::set_gemm_reduced_precision_f32(false);
    let device = Device::new_cuda(0)?;
    if !device.is_cuda() {
        return Err("Candle CUDA initialization returned another backend".into());
    }
    let x = Tensor::new(&f.inputs, &device)?;
    let w = Var::new(&f.weights, &device)?;
    let y = Tensor::new(&f.targets, &device)?;
    device.synchronize()?;

    let start = Instant::now();
    let prediction = x.matmul(w.as_tensor())?;
    let loss = (&prediction - &y)?.sqr()?.mean_all()?;
    let gradients = loss.backward()?;
    let gradient = gradients
        .get(w.as_tensor())
        .ok_or("Candle weight gradient missing")?;
    let updated = (w.as_tensor() - &gradient.affine(f64::from(f.learning_rate), 0.)?)?;
    device.synchronize()?;
    let synchronized_step_ns = u64::try_from(start.elapsed().as_nanos())?;

    Candidate {
        fixture: FIXTURE_ID.into(),
        backend: "candle-cuda".into(),
        toolkit: env!("VIOLET_X01_TOOLKIT").into(),
        dtype: "f32".into(),
        synchronized_step_ns,
        values: Values {
            forward: matrix(&prediction, [f.batch, f.cols])?,
            loss: loss.to_scalar::<f32>()?,
            gradient: matrix(gradient, [f.rows, f.cols])?,
            updated_weights: matrix(&updated, [f.rows, f.cols])?,
        },
    }
    .write()
}

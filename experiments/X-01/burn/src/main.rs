use burn::tensor::{DType, Device, Tensor, TensorData};
use std::time::Instant;
use violet_x01_reference::{
    Fixture, Result, Step, Values, fixture, require_cuda_environment, run_trials,
};

fn matrix(tensor: Tensor<2>, dims: [usize; 2]) -> Result<Vec<f32>> {
    if tensor.dtype() != DType::F32 || tensor.dims() != dims {
        return Err("Burn tensor dtype or shape mismatch".into());
    }
    tensor
        .into_data()
        .try_to_vec::<f32>()
        .map_err(|error| format!("{error:?}").into())
}

fn step(f: &Fixture, device: &Device) -> Result<Step> {
    let x = Tensor::<2>::from_data(TensorData::from(f.inputs), device);
    let w = Tensor::<2>::from_data(TensorData::from(f.weights), device).set_require_grad(true);
    let y = Tensor::<2>::from_data(TensorData::from(f.targets), device);
    device.sync().map_err(|error| format!("{error:?}"))?;

    let start = Instant::now();
    let prediction = x.matmul(w.clone());
    let loss = (prediction.clone() - y).square().mean();
    let gradients = loss.backward();
    let gradient = w.grad(&gradients).ok_or("Burn weight gradient missing")?;
    let updated = w.detach() - gradient.clone() * f.learning_rate;
    device.sync().map_err(|error| format!("{error:?}"))?;
    let synchronized_step_ns = u64::try_from(start.elapsed().as_nanos())?;

    Ok(Step {
        synchronized_step_ns,
        values: Values {
            forward: matrix(prediction, [f.batch, f.cols])?,
            loss: loss.into_scalar(),
            gradient: matrix(gradient, [f.rows, f.cols])?,
            updated_weights: matrix(updated, [f.rows, f.cols])?,
        },
    })
}

fn main() -> Result<()> {
    let toolkit = env!("VIOLET_X01_TOOLKIT");
    require_cuda_environment(toolkit, false)?;
    let f = fixture();
    let device = Device::cuda(0).autodiff();
    run_trials("burn-cubecl-cuda", toolkit, || step(&f, &device))?.write()
}

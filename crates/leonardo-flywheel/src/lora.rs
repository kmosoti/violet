//! Pure-Rust Candle F32 LoRA adapter over frozen BF16/F32 linear weights and
//! gradient-accumulating clipped AdamW optimizer.

use candle_core::{DType, Device, Result, Tensor, Var, backprop::GradStore};

use crate::sys_metrics::Rng64;

#[derive(Clone)]
pub struct LoraAdapter {
    pub a: Var, // [r, in_features], F32
    pub b: Var, // [out_features, r], F32
    pub scale: f64,
}

#[derive(Clone)]
pub struct LoraLinear {
    pub w_t: Tensor,          // [in_features, out_features], frozen
    pub bias: Option<Tensor>, // [out_features], frozen
    pub in_features: usize,
    pub out_features: usize,
    pub lora: Option<LoraAdapter>,
}

impl LoraLinear {
    pub fn new(
        weight: Tensor,
        bias: Option<Tensor>,
        attach_lora: bool,
        r: usize,
        alpha: f64,
        rng: &mut Rng64,
    ) -> Result<Self> {
        let (out_features, in_features) = weight.dims2()?;
        let device = weight.device().clone();
        let w_t = weight.detach().t()?.contiguous()?;
        let bias = bias.map(|b| b.detach());

        let lora = if attach_lora {
            // Kaiming uniform initialization: bound = 1 / sqrt(in_features)
            let bound = (1.0f32 / (in_features as f32).sqrt()).min(0.1);
            let mut a_data = Vec::with_capacity(r * in_features);
            for _ in 0..(r * in_features) {
                a_data.push(rng.next_f32_uniform(bound));
            }
            let a_t = Tensor::from_vec(a_data, (r, in_features), &device)?;
            let b_t = Tensor::zeros((out_features, r), DType::F32, &device)?;
            Some(LoraAdapter {
                a: Var::from_tensor(&a_t)?,
                b: Var::from_tensor(&b_t)?,
                scale: alpha / (r as f64),
            })
        } else {
            None
        };

        Ok(Self {
            w_t,
            bias,
            in_features,
            out_features,
            lora,
        })
    }

    pub fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let dims = x.dims();
        let last = *dims.last().unwrap_or(&0);
        let batch_rows: usize = dims[..dims.len() - 1].iter().product();
        let x2 = x.reshape((batch_rows, last))?;
        let mut out = x2.matmul(&self.w_t)?;
        if let Some(bias) = &self.bias {
            out = out.broadcast_add(bias)?;
        }
        if let Some(lora) = &self.lora {
            let out_dt = out.dtype();
            let x_f = x2.to_dtype(DType::F32)?;
            let a_t = lora.a.as_tensor().t()?;
            let b_t = lora.b.as_tensor().t()?;
            let delta = (x_f.matmul(&a_t)?.matmul(&b_t)? * lora.scale)?;
            out = (out + delta.to_dtype(out_dt)?)?;
        }
        let mut out_dims = dims[..dims.len() - 1].to_vec();
        out_dims.push(self.out_features);
        out.reshape(out_dims)
    }

    pub fn push_trainable_vars(&self, vars: &mut Vec<Var>) {
        if let Some(lora) = &self.lora {
            vars.push(lora.a.clone());
            vars.push(lora.b.clone());
        }
    }

    /// Return merged weight `[out_features, in_features]` in the original base weight dtype.
    pub fn merged_weight(&self) -> Result<Tensor> {
        let base_w = self.w_t.t()?.contiguous()?;
        let Some(lora) = &self.lora else {
            return Ok(base_w);
        };
        let delta = (lora.b.as_tensor().matmul(lora.a.as_tensor())? * lora.scale)?;
        let merged_f32 = (base_w.to_dtype(DType::F32)? + delta)?;
        merged_f32.to_dtype(base_w.dtype())
    }
}

/// Gradient-accumulating AdamW over F32 LoRA `Var`s with global L2 norm clipping.
pub struct LoraAdamW {
    vars: Vec<Var>,
    m: Vec<Tensor>,
    v: Vec<Tensor>,
    accum: Vec<Option<Tensor>>,
    step_t: u64,
    beta1: f64,
    beta2: f64,
    eps: f64,
    weight_decay: f64,
    max_grad_norm: f64,
}

impl LoraAdamW {
    pub fn new(vars: Vec<Var>, weight_decay: f64, max_grad_norm: f64) -> Result<Self> {
        let mut m = Vec::with_capacity(vars.len());
        let mut v = Vec::with_capacity(vars.len());
        for var in &vars {
            m.push(Tensor::zeros(var.shape(), DType::F32, var.device())?);
            v.push(Tensor::zeros(var.shape(), DType::F32, var.device())?);
        }
        let accum = vec![None; vars.len()];
        Ok(Self {
            vars,
            m,
            v,
            accum,
            step_t: 0,
            beta1: 0.9,
            beta2: 0.999,
            eps: 1e-8,
            weight_decay,
            max_grad_norm,
        })
    }

    pub fn trainable_param_count(&self) -> usize {
        self.vars.iter().map(|v| v.elem_count()).sum()
    }

    pub fn accumulate(&mut self, grads: &GradStore, scale: f64) -> Result<()> {
        for (i, var) in self.vars.iter().enumerate() {
            if let Some(g) = grads.get(var) {
                let g_scaled = (g.detach().to_dtype(DType::F32)? * scale)?;
                self.accum[i] = match self.accum[i].take() {
                    Some(prev) => Some((prev + g_scaled)?.detach()),
                    None => Some(g_scaled.detach()),
                };
            }
        }
        Ok(())
    }

    pub fn step(&mut self, lr: f64) -> Result<f64> {
        self.step_t += 1;
        let mut norm_sq = 0.0f64;
        for g in self.accum.iter().flatten() {
            let s = g.sqr()?.sum_all()?.to_scalar::<f32>()? as f64;
            norm_sq += s;
        }
        let grad_norm = norm_sq.sqrt();
        let clip_scale = if grad_norm > self.max_grad_norm && grad_norm > 0.0 {
            self.max_grad_norm / grad_norm
        } else {
            1.0
        };

        let scale_m = 1.0 / (1.0 - self.beta1.powi(self.step_t as i32));
        let scale_v = 1.0 / (1.0 - self.beta2.powi(self.step_t as i32));
        let wd_factor = 1.0 - lr * self.weight_decay;

        for i in 0..self.vars.len() {
            let Some(g_raw) = self.accum[i].take() else {
                continue;
            };
            let g = if clip_scale < 1.0 {
                (g_raw * clip_scale)?
            } else {
                g_raw
            };
            let next_m = ((&self.m[i] * self.beta1)? + (&g * (1.0 - self.beta1))?)?.detach();
            let next_v =
                ((&self.v[i] * self.beta2)? + (g.sqr()? * (1.0 - self.beta2))?)?.detach();
            let m_hat = (&next_m * scale_m)?;
            let v_hat = (&next_v * scale_v)?;
            let denom = (v_hat.sqrt()? + self.eps)?;
            let update = ((m_hat / denom)? * lr)?;
            let cur = self.vars[i].as_tensor().detach();
            let next_theta = ((cur * wd_factor)? - update)?.detach();
            self.vars[i].set(&next_theta)?;
            self.m[i] = next_m;
            self.v[i] = next_v;
        }
        Ok(grad_norm)
    }

    pub fn zero_grad(&mut self) {
        for slot in &mut self.accum {
            *slot = None;
        }
    }

    pub fn device(&self) -> Device {
        self.vars
            .first()
            .map(|v| v.device().clone())
            .unwrap_or(Device::Cpu)
    }
}

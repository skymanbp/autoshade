//! Keep the fit source and one set of reusable preview buffers on the GPU.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use anyhow::{Context, Result, bail, ensure};

const WORKGROUP_SIZE: u32 = 64;
// Tone, white balance, vignette with both transfer curves, RGB curves, HSL and grading.
const MAX_LUT_VALUES: usize = 7 * super::super::LUT_N + 3 * 256 + 8 * 4 + 14;

pub(super) struct Buffers {
    params: wgpu::Buffer,
    luts: wgpu::Buffer,
    output: wgpu::Buffer,
    readback: wgpu::Buffer,
    bindings: wgpu::BindGroup,
}

pub(super) struct Worker {
    pub(super) name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    error: Arc<OnceLock<String>>,
    dispatch: Mutex<()>,
}

// wgpu can panic on native backend errors during initialization, mapping or
// submission. Only contain GPU calls, leaving CPU rendering and scoring outside.
pub(super) fn guarded<T>(call: impl FnOnce() -> Result<T>) -> Result<T> {
    let _scope = crate::panic_guard::Recoverable::enter();
    catch_unwind(AssertUnwindSafe(call)).map_err(|_| anyhow::anyhow!("GPU backend panicked"))?
}

impl Worker {
    pub(super) fn new() -> Result<Self> {
        let backends = wgpu::Instance::enabled_backend_features() & wgpu::Backends::PRIMARY;
        ensure!(!backends.is_empty(), "wgpu has no enabled native compute backend");
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..Default::default() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .context("wgpu did not find a GPU adapter")?;
        let info = adapter.get_info();
        let name = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
        ensure!(
            matches!(info.device_type, wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu),
            "expected a hardware GPU, found {name}",
        );
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("AutoShade match"),
                required_limits: wgpu::Limits::downlevel_defaults(),
                ..Default::default()
            },
            None,
        ))
        .context("could not open the AutoShade GPU device")?;

        let error = Arc::new(OnceLock::new());
        let received = Arc::clone(&error);
        device.on_uncaptured_error(Box::new(move |err| {
            let _ = received.set(err.to_string());
        }));
        let received = Arc::clone(&error);
        device.set_device_lost_callback(move |reason, message| {
            let _ = received.set(format!("device lost ({reason:?}): {message}"));
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("preview.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("AutoShade match preview"),
            layout: None,
            module: &shader,
            entry_point: "main",
            compilation_options: Default::default(),
            cache: None,
        });
        let worker = Self { name, device, queue, pipeline, error, dispatch: Mutex::new(()) };
        worker.check_error()?;
        Ok(worker)
    }

    pub(super) fn check_error(&self) -> Result<()> {
        if let Some(error) = self.error.get() {
            bail!("wgpu match: {error}");
        }
        Ok(())
    }

    // Serialize access and retire a failed device for every fit sharing it.
    pub(super) fn run<T>(&self, call: impl FnOnce() -> Result<T>) -> Result<T> {
        let _dispatch = self.dispatch.lock().map_err(|_| anyhow::anyhow!("GPU match worker failed"))?;
        self.check_error()?;
        let result = guarded(call);
        if let Err(err) = &result {
            let _ = self.error.set(format!("{err:#}"));
        }
        self.check_error()?;
        result
    }

    pub(super) fn prepare(&self, pixels: &[[f32; 3]]) -> Result<Buffers> {
        use wgpu::BufferUsages as Usage;
        let buffer = |label, bytes: usize, usage| self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: bytes as u64, usage, mapped_at_creation: false,
        });
        let input = Usage::STORAGE | Usage::COPY_DST;
        let size = std::mem::size_of_val(pixels);
        let source = buffer("source", size, input);
        let params = buffer("recipe", size_of::<super::Parameters>(), input);
        let luts = buffer("curves", MAX_LUT_VALUES * size_of::<f32>(), input);
        let packed_size = pixels.len() * size_of::<u32>();
        let output = buffer("RGB8", packed_size, Usage::STORAGE | Usage::COPY_SRC);
        let readback = buffer("readback", packed_size, Usage::MAP_READ | Usage::COPY_DST);
        self.check_error()?;
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AutoShade match preview"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: source.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: luts.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: output.as_entire_binding() },
            ],
        });
        self.check_error()?;
        self.queue.write_buffer(&source, 0, bytemuck::cast_slice(pixels));
        Ok(Buffers { params, luts, output, readback, bindings })
    }

    pub(super) fn render(&self, buffers: &Buffers, params: &super::Parameters, luts: &[f32]) -> Result<Vec<u32>> {
        self.queue.write_buffer(&buffers.params, 0, bytemuck::bytes_of(params));
        if !luts.is_empty() {
            self.queue.write_buffer(&buffers.luts, 0, bytemuck::cast_slice(luts));
        }
        let size = buffers.output.size();
        let pixel_count = size as u32 / size_of::<u32>() as u32;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &buffers.bindings, &[]);
            pass.dispatch_workgroups(pixel_count.div_ceil(WORKGROUP_SIZE), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&buffers.output, 0, &buffers.readback, 0, size);
        self.queue.submit([encoder.finish()]);
        self.check_error()?;

        let view = buffers.readback.slice(..);
        let (tx, rx) = mpsc::channel();
        view.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        self.check_error()?;
        rx.try_recv().context("GPU match readback callback did not finish")??;
        let pixels = bytemuck::cast_slice(&view.get_mapped_range()).to_vec();
        buffers.readback.unmap();
        Ok(pixels)
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a native hardware GPU"]
fn lost_device_rejects_uploads_and_stays_disabled() {
    let worker = Worker::new().expect("dedicated test device");
    worker.device.destroy();
    assert!(worker.run(|| worker.prepare(&[[0.0; 3]])).is_err());
    assert!(worker.check_error().is_err());
    assert!(worker.run(|| Ok(())).is_err());
}

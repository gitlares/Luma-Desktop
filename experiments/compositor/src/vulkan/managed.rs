use super::*;
use wgpu::hal::api::Vulkan;

pub(super) struct Buffer {
    pub raw: vk::Buffer,
    inner: wgpu::Buffer,
}

pub(super) struct Engine {
    pub gpu: Gpu,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    queue: wgpu::Queue,
    device: wgpu::Device,
}

// Native wgpu creates the adapter and device at startup. No executor on the frame path.
fn complete<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct Thread(std::thread::Thread);
    impl Wake for Thread {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let wake = Waker::from(Arc::new(Thread(std::thread::current())));
    let mut context = Context::from_waker(&wake);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(result) => return result,
            Poll::Pending => std::thread::park(),
        }
    }
}

impl Engine {
    pub fn new(node: &std::path::Path) -> Result<Self> {
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
        options.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(options);
        let adapter = complete(instance.request_adapter(&Default::default()))?;
        let (device, queue) = complete(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::IMMEDIATES,
            // Match GPUI. A desktop does not need the default 128 MiB starting block.
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            required_limits: wgpu::Limits {
                max_immediate_size: BYTES,
                ..Default::default()
            },
            ..Default::default()
        }))?;
        // SAFETY: these are borrowed Vulkan dispatch tables, kept alive by device.
        let gpu = unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or("Expected Vulkan")?;
            for name in [
                ash::khr::external_memory_fd::NAME,
                ash::ext::external_memory_dma_buf::NAME,
            ] {
                if !hal.enabled_device_extensions().contains(&name) {
                    return Err("Missing DMA-BUF extension".into());
                }
            }
            Gpu::new(
                hal.shared_instance().raw_instance(),
                hal.raw_physical_device(),
                hal.raw_device(),
                hal.queue_family_index(),
                node,
            )?
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("../vulkan.wgsl").into()),
        });
        let entries: [_; 6] = std::array::from_fn(|i| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: i != 0 },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &entries,
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: BYTES,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pl),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        eprintln!("Luma Vulkan lab: wgpu, linear DMA-BUF, synchronously fenced");
        Ok(Self {
            gpu,
            pipeline,
            layout,
            queue,
            device,
        })
    }
    pub fn buffer(&self, item: Allocation) -> Buffer {
        let raw = item.raw;
        let size = item.size;
        // SAFETY: same device, storage-only, initialized by the producer, never
        // mapped via wgpu. HAL's final callback owns the Vulkan allocation.
        let inner = unsafe {
            let buffer = wgpu::hal::vulkan::Buffer::from_raw_externally_owned(
                raw,
                Box::new(move || drop(item)),
            );
            self.device.create_buffer_from_hal::<Vulkan>(
                buffer,
                &wgpu::BufferDescriptor {
                    label: None,
                    size,
                    usage: wgpu::BufferUsages::STORAGE,
                    mapped_at_creation: false,
                },
            )
        };
        Buffer { raw, inner }
    }
    pub fn draw(&self, buffers: [&Buffer; 6], params: &Params) -> Result<()> {
        let entries: [_; 6] = std::array::from_fn(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: buffers[i].inner.as_entire_binding(),
        });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        // wgpu 31 forbids mixing HAL and safe pass encoding on one encoder.
        let transfer = |acquire| {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            // SAFETY: append ownership barriers only. wgpu retains command buffer ownership.
            unsafe {
                encoder.as_hal_mut::<Vulkan, _, _>(|hal| {
                    self.gpu
                        .ownership(hal.unwrap().raw_handle(), buffers, acquire)
                });
            }
            encoder.finish()
        };
        let acquire = transfer(true);
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_immediates(0, bytes(params));
            pass.dispatch_workgroups(
                (params[6][2] as u32).div_ceil(8),
                (params[6][3] as u32).div_ceil(8),
                1,
            );
        }
        self.queue
            .submit([acquire, encoder.finish(), transfer(false)]);
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        Ok(())
    }
}

use super::*;
pub(super) type Buffer = Allocation;
pub(super) struct Engine {
    pub gpu: Gpu,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    descriptors: vk::DescriptorPool,
    layout: vk::DescriptorSetLayout,
    set: vk::DescriptorSet,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    fence: vk::Fence,
    instance: ash::Instance,
    _entry: ash::Entry,
}

impl Engine {
    pub fn new(node: &std::path::Path) -> Result<Self> {
        // SAFETY: isolated lab with a single ICD. All pointers refer to local
        // arrays for the duration of the corresponding Vulkan calls.
        unsafe {
            let entry = ash::Entry::load()?;
            let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&application),
                None,
            )?;
            let [physical]: [vk::PhysicalDevice; 1] = instance
                .enumerate_physical_devices()?
                .try_into()
                .map_err(|_| "Select a single Vulkan GPU")?;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| {
                    q.queue_flags
                        .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                })
                .ok_or("No graphics queue")? as u32;
            let extensions = [
                ash::khr::external_memory_fd::NAME.as_ptr(),
                ash::ext::external_memory_dma_buf::NAME.as_ptr(),
            ];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.])];
            let d = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&extensions),
                None,
            )?;
            let gpu = Gpu::new(&instance, physical, &d, family, node)?;
            let queue = d.get_device_queue(family, 0);
            let pool = d.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                None,
            )?;
            let cmd = d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            let kind = vk::DescriptorType::STORAGE_BUFFER;
            let stage = vk::ShaderStageFlags::COMPUTE;
            let sizes = [vk::DescriptorPoolSize {
                ty: kind,
                descriptor_count: 6,
            }];
            let descriptors = d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            let entries: [_; 6] = std::array::from_fn(|i| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i as u32)
                    .descriptor_type(kind)
                    .descriptor_count(1)
                    .stage_flags(stage)
            });
            let layout = d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&entries),
                None,
            )?;
            let layouts = [layout];
            let set = d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(descriptors)
                    .set_layouts(&layouts),
            )?[0];
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(stage)
                .size(BYTES)];
            let pipeline_layout = d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let code = ash::util::read_spv(&mut std::io::Cursor::new(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/luma.spv"
            ))))?;
            let module =
                d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            let info = vk::ComputePipelineCreateInfo::default()
                .layout(pipeline_layout)
                .stage(
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(stage)
                        .module(module)
                        .name(c"main"),
                );
            let pipeline = d
                .create_compute_pipelines(vk::PipelineCache::null(), &[info], None)
                .map_err(|(_, err)| err)?[0];
            d.destroy_shader_module(module, None);
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
            eprintln!("Luma Vulkan lab: ash, linear DMA-BUF, synchronously fenced");
            Ok(Self {
                gpu,
                queue,
                pool,
                cmd,
                descriptors,
                layout,
                set,
                pipeline_layout,
                pipeline,
                fence,
                instance,
                _entry: entry,
            })
        }
    }
    pub fn buffer(&self, b: Allocation) -> Buffer {
        b
    }
    pub fn draw(&self, buffers: [&Buffer; 6], params: &Params) -> Result<()> {
        let d = &self.gpu.device;
        let cmd = self.cmd;
        let infos = buffers.map(|b| {
            [vk::DescriptorBufferInfo::default()
                .buffer(b.raw)
                .range(b.size)]
        });
        let writes: [_; 6] = std::array::from_fn(|i| {
            vk::WriteDescriptorSet::default()
                .dst_set(self.set)
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&infos[i])
        });
        // SAFETY: one outstanding frame. The previous fence completed before
        // reusing the pool, descriptors or external memory.
        unsafe {
            d.reset_command_pool(self.pool, vk::CommandPoolResetFlags::empty())?;
            d.update_descriptor_sets(&writes, &[]);
            d.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            self.gpu.ownership(cmd, buffers, true);
            let compute = vk::PipelineBindPoint::COMPUTE;
            d.cmd_bind_pipeline(cmd, compute, self.pipeline);
            d.cmd_bind_descriptor_sets(cmd, compute, self.pipeline_layout, 0, &[self.set], &[]);
            d.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytes(params),
            );
            d.cmd_dispatch(
                cmd,
                (params[6][2] as u32).div_ceil(8),
                (params[6][3] as u32).div_ceil(8),
                1,
            );
            self.gpu.ownership(cmd, buffers, false);
            d.end_command_buffer(cmd)?;
            d.reset_fences(&[self.fence])?;
            d.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                self.fence,
            )?;
            d.wait_for_fences(&[self.fence], true, u64::MAX)?;
        }
        Ok(())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let d = &self.gpu.device;
        // SAFETY: all submitted commands completed and allocations dropped first.
        unsafe {
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.pool, None);
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_pipeline_layout(self.pipeline_layout, None);
            d.destroy_descriptor_pool(self.descriptors, None);
            d.destroy_descriptor_set_layout(self.layout, None);
            d.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

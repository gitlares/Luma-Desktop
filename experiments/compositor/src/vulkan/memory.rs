use super::*;
use std::os::fd::IntoRawFd;

// The lab waits for implicit producers, then synchronously completes the consumer
// before releasing any surface or queuing a KMS flip. Fail closed on a lost fence.
pub(super) fn wait(buf: &Dmabuf) -> Result<()> {
    let mut event = libc::pollfd {
        fd: buf.handles().next().unwrap().as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one initialized descriptor. The DMA-BUF is held across the call.
    if unsafe { libc::poll(&mut event, 1, 500) } != 1 || event.revents != libc::POLLIN {
        return Err("DMA-BUF producer not ready".into());
    }
    Ok(())
}
pub(super) struct Allocation {
    device: ash::Device,
    pub raw: vk::Buffer,
    pub size: u64,
    memory: vk::DeviceMemory,
}
impl Allocation {
    pub fn upload(gpu: &Gpu, bytes: &[u8]) -> Result<Self> {
        let allocation = Self::allocate(gpu, bytes.len() as u64, None)?;
        // SAFETY: dedicated coherent, host-visible memory. Written once before submission.
        unsafe {
            let to = gpu.device.map_memory(
                allocation.memory,
                0,
                allocation.size,
                vk::MemoryMapFlags::empty(),
            )?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast(), bytes.len());
            gpu.device.unmap_memory(allocation.memory);
        }
        Ok(allocation)
    }
    pub fn import(gpu: &Gpu, buf: &Dmabuf) -> Result<Self> {
        if !supported(buf) {
            return Err("Unsupported DMA-BUF layout".into());
        }
        let size = buf.height() as u64 * buf.strides().next().unwrap() as u64;
        let fd = buf.handles().next().unwrap().try_clone_to_owned()?;
        Self::allocate(gpu, size, Some(fd))
    }
    fn allocate(gpu: &Gpu, size: u64, fd: Option<OwnedFd>) -> Result<Self> {
        let d = &gpu.device;
        let kind = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
        let mut external = vk::ExternalMemoryBufferCreateInfo::default().handle_types(kind);
        let mut desc = vk::BufferCreateInfo::default()
            .size(size)
            .usage(vk::BufferUsageFlags::STORAGE_BUFFER)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        if fd.is_some() {
            desc = desc.push_next(&mut external);
        }
        // SAFETY: a linear, single-plane allocation. Query both the memory type
        // mask and the FD length before importing. Only a successful allocation
        // consumes the duplicate FD. Drop handles all partially-bound buffers.
        unsafe {
            let mut item = Self {
                device: d.clone(),
                raw: d.create_buffer(&desc, None)?,
                size,
                memory: vk::DeviceMemory::null(),
            };
            let req = d.get_buffer_memory_requirements(item.raw);
            let mut mask = req.memory_type_bits;
            let mut import = vk::ImportMemoryFdInfoKHR::default();
            let mut alloc = vk::MemoryAllocateInfo::default().allocation_size(req.size);
            let mut flags =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            if let Some(file) = &fd {
                let raw = file.as_raw_fd();
                let len = libc::lseek(raw, 0, libc::SEEK_END);
                if len < 0 || (len as u64) < req.size || libc::lseek(raw, 0, libc::SEEK_SET) < 0 {
                    return Err("Short DMA-BUF".into());
                }
                let mut props = vk::MemoryFdPropertiesKHR::default();
                gpu.fd.get_memory_fd_properties(kind, raw, &mut props)?;
                mask &= props.memory_type_bits;
                flags = vk::MemoryPropertyFlags::empty();
                import = import.handle_type(kind).fd(raw);
                alloc = alloc.push_next(&mut import);
            }
            // Static sources are sampled repeatedly. Prefer CPU-visible VRAM
            // over reading the wallpaper across PCIe on every damaged tile.
            // Imported buffers must keep their advertised memory types.
            let index = (0..gpu.memory.memory_type_count)
                .filter(|&i| {
                    mask & (1 << i) != 0
                        && gpu.memory.memory_types[i as usize]
                            .property_flags
                            .contains(flags)
                })
                .min_by_key(|&i| {
                    fd.is_none()
                        && !gpu.memory.memory_types[i as usize]
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .ok_or("No compatible memory type")?;
            item.memory = d.allocate_memory(&alloc.memory_type_index(index), None)?;
            if let Some(file) = fd {
                let _ = file.into_raw_fd();
            }
            d.bind_buffer_memory(item.raw, item.memory, 0)?;
            Ok(item)
        }
    }
}
impl Drop for Allocation {
    fn drop(&mut self) {
        // SAFETY: the engine outlives allocations. Each dispatch waits for completion.
        unsafe {
            self.device.destroy_buffer(self.raw, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

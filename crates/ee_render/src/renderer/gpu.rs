//! The GPU the game draws with: the wgpu instance, adapter, device and queue, chosen once from the `EE_WGPU_*`
//! switches (Vulkan, else DX12, on Windows, but DX12 for an old NVIDIA driver; WARP or the platform's software adapter
//! when no GPU answers or `EE_WGPU_FALLBACK` asks for it; wgpu's empty backend in the headless simulation, which shows
//! nothing).

use std::time::{Duration, Instant};

use wgpu::{
    Adapter, Backend, BackendOptions, Backends, DeviceDescriptor, DeviceType, Dx12BackendOptions, Dx12Compiler,
    GlBackendOptions, Instance, InstanceDescriptor, InstanceFlags, Limits, MemoryHints, NoopBackendOptions,
    PowerPreference, RequestAdapterOptions,
};

/// What to bring the device up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuConfig {
    pub backends: Backends,
    pub flags: InstanceFlags,
    /// DX12's shader compiler: DXC instead of FXC (`EE_WGPU_DX12_COMPILER=dxc`)
    pub dxc: bool,
    /// the software adapter first (`EE_WGPU_FALLBACK`)
    pub force_fallback: bool,
}

impl GpuConfig {
    /// The `EE_WGPU_BACKEND`, `EE_WGPU_FLAGS`, `EE_WGPU_DX12_COMPILER` and `EE_WGPU_FALLBACK` switches, read through
    /// `env`.
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> GpuConfig {
        let backends = match env("EE_WGPU_BACKEND").map(|b| b.to_ascii_lowercase()).as_deref() {
            Some("dx12") => Backends::DX12,
            Some("vulkan") => Backends::VULKAN,
            Some("gl") => Backends::GL,
            Some("metal") => Backends::METAL,
            // draws nothing: a frame's work on the processor alone (tools/frame_bench.py)
            Some("noop") => Backends::NOOP,
            // a device costs a headless game 380 MB of committed memory, its threads and its start-up
            _ if ee_base::plat_core::sim::SIM_MODE.get() => Backends::NOOP,
            _ => Backends::DX12 | Backends::VULKAN | Backends::METAL,
        };
        let flags = env("EE_WGPU_FLAGS")
            .map_or(InstanceFlags::empty(), |text| instance_flags(crate::cformat::strtoul_0(&text)));
        GpuConfig {
            backends,
            flags,
            dxc: env("EE_WGPU_DX12_COMPILER").is_some_and(|c| c.eq_ignore_ascii_case("dxc")),
            force_fallback: env("EE_WGPU_FALLBACK").is_some(),
        }
    }
}

/// `EE_WGPU_FLAGS`' bits (WebGPU's instance flags: 1 debug, 2 validation, 4 no HAL labels) as wgpu's.
pub fn instance_flags(bits: u32) -> InstanceFlags {
    let mut flags = InstanceFlags::empty();
    if bits & 1 != 0 {
        flags |= InstanceFlags::DEBUG;
    }
    if bits & 2 != 0 {
        flags |= InstanceFlags::VALIDATION;
    }
    if bits & 4 != 0 {
        flags |= InstanceFlags::DISCARD_HAL_LABELS;
    }
    flags
}

/// Why there is no GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuError {
    NoAdapter,
    NoDevice,
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GpuError::NoAdapter => "no adapter",
            GpuError::NoDevice => "no device",
        })
    }
}

/// The adapter, as the log and the device identifier report it (WebGPU's numberings for the backend and type).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub backend: u32,
    pub device_type: u32,
}

/// The device and what made it. Clones share the device.
#[derive(Clone)]
pub struct Gpu {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// The first adapter the config allows (then the fallback adapter) and its device at the base limits; wgpu's
    /// errors go to `log` instead of panicking.
    pub fn new(config: &GpuConfig, log: fn(&str)) -> Result<Gpu, GpuError> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: config.backends,
            flags: config.flags,
            backend_options: BackendOptions {
                gl: GlBackendOptions::default(),
                dx12: Dx12BackendOptions {
                    shader_compiler: if config.dxc { Dx12Compiler::StaticDxc } else { Dx12Compiler::Fxc },
                    ..Dx12BackendOptions::default()
                },
                noop: NoopBackendOptions { enable: config.backends.contains(Backends::NOOP) },
            },
            ..InstanceDescriptor::default()
        });
        // Windows: Vulkan, else DX12 (WARP without a GPU); Linux: Vulkan; macOS: Metal
        let adapter = [false, true]
            .into_iter()
            .find_map(|fallback| {
                block_on(instance.request_adapter(&RequestAdapterOptions {
                    power_preference: PowerPreference::HighPerformance,
                    force_fallback_adapter: fallback || config.force_fallback,
                    compatible_surface: None,
                }))
                .ok()
            })
            .ok_or(GpuError::NoAdapter)?;
        let adapter = avoid_old_nvidia_vulkan(&instance, adapter, log);
        let (device, queue) = block_on(adapter.request_device(&DeviceDescriptor {
            label: None,
            // a texture pack's compressed files; without it they are decoded (textures.rs)
            required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
            required_limits: base_limits(&adapter.limits()),
            memory_hints: MemoryHints::default(),
            ..DeviceDescriptor::default()
        }))
        .map_err(|_| GpuError::NoDevice)?;
        device.on_uncaptured_error(std::sync::Arc::new(move |error| {
            // WGPUErrorType's numbering
            let kind = match &error {
                wgpu::Error::OutOfMemory { .. } => 3,
                wgpu::Error::Validation { .. } => 2,
                wgpu::Error::Internal { .. } => 4,
            };
            log(&format!("GX: wgpu error {kind}: {error}"));
        }));
        Ok(Gpu { instance, adapter, device, queue })
    }

    pub fn info(&self) -> AdapterInfo {
        let info = self.adapter.get_info();
        AdapterInfo {
            name: info.name,
            vendor_id: info.vendor,
            device_id: info.device,
            backend: backend_number(info.backend),
            device_type: device_type_number(info.device_type),
        }
    }
}

/// NVIDIA's Vulkan drivers before this version are left for DX12: 425.31, the last one for the mobile GTX 700 series,
/// crashes in nvoglv64.dll when a match starts.
const NVIDIA_VULKAN_MIN: u32 = 440;

/// `adapter`, or NVIDIA's DX12 one when it is that of an old NVIDIA Vulkan driver. Without DX12 (Linux, or
/// `EE_WGPU_BACKEND=vulkan`) it stays.
fn avoid_old_nvidia_vulkan(instance: &Instance, adapter: Adapter, log: fn(&str)) -> Adapter {
    let info = adapter.get_info();
    if !old_nvidia_vulkan(&info) {
        return adapter;
    }
    let dx12 = instance.enumerate_adapters(Backends::DX12).into_iter().find(|a| replaces_vulkan(&a.get_info()));
    let choice = if dx12.is_some() { "DX12 instead" } else { "no DX12 to use instead" };
    log(&format!("GX: old NVIDIA Vulkan driver {} ({}): {choice}", info.driver_info, info.name));
    dx12.unwrap_or(adapter)
}

fn old_nvidia_vulkan(info: &wgpu::AdapterInfo) -> bool {
    // the driver's version is "425.31"; one that cannot be read is not taken for an old one
    let major = info.driver_info.split('.').next().and_then(|major| major.trim().parse::<u32>().ok());
    info.backend == Backend::Vulkan && info.vendor == NVIDIA && major.is_some_and(|major| major < NVIDIA_VULKAN_MIN)
}

/// NVIDIA's own DX12 adapter, not WARP or another maker's.
fn replaces_vulkan(info: &wgpu::AdapterInfo) -> bool {
    info.backend == Backend::Dx12 && info.vendor == NVIDIA && info.device_type != DeviceType::Cpu
}

/// NVIDIA's PCI vendor number.
const NVIDIA: u32 = 0x10de;

/// How long a wait for the GPU lasts before it gives up.
pub(crate) const GPU_WAIT_MS: u64 = 10_000;

/// How long the device is waited for at a time: wgpu holds the device's locks through a blocking wait, and an event that
/// never comes must not hold the game up.
const WAIT_SLICE: Duration = Duration::from_millis(100);

/// Waits until the GPU has finished `submission` and `done` holds (what the submission's callback sets: the wait calls
/// it); false after [`GPU_WAIT_MS`]. The thread sleeps meanwhile: DX12 and Vulkan wake it when the submission is done,
/// wgpu's Metal backend looks every millisecond. The time is real time, not the game's clock: a sped-up session's clock
/// does not speed the GPU up (at 32 x the wait was shorter than WARP's first frames).
pub(crate) fn wait_for(gpu: &Gpu, submission: &wgpu::SubmissionIndex, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        let Some(left) = Duration::from_millis(GPU_WAIT_MS).checked_sub(start.elapsed()) else { return false };
        let finished = gpu.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission.clone()),
            timeout: Some(left.min(WAIT_SLICE)),
        });
        if finished.is_ok() && !done() {
            // finished, but its callback is another thread's to call
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    true
}

/// Runs a wgpu future to its end on this thread (they finish without an executor).
pub(crate) fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

/// The default limits at the adapter's texture sizes, falling back to the downlevel sets (wgpu-native's
/// `get_base_device_limits_from_adapter_limits`).
fn base_limits(adapter: &Limits) -> Limits {
    let default = Limits::default();
    let with = |base: Limits| Limits {
        max_texture_dimension_1d: adapter.max_texture_dimension_1d.min(default.max_texture_dimension_1d),
        max_texture_dimension_2d: adapter.max_texture_dimension_2d.min(default.max_texture_dimension_2d),
        max_texture_dimension_3d: adapter.max_texture_dimension_3d.min(default.max_texture_dimension_3d),
        ..base
    };
    [Limits::default(), Limits::downlevel_defaults()]
        .into_iter()
        .map(with)
        .find(|candidate| candidate.check_limits(adapter))
        .unwrap_or_else(|| with(Limits::downlevel_webgl2_defaults()))
}

fn backend_number(backend: Backend) -> u32 {
    match backend {
        Backend::Noop => 1,
        Backend::BrowserWebGpu => 2,
        Backend::Dx12 => 4,
        Backend::Metal => 5,
        Backend::Vulkan => 6,
        Backend::Gl => 7,
    }
}

fn device_type_number(device_type: DeviceType) -> u32 {
    match device_type {
        DeviceType::DiscreteGpu => 1,
        DeviceType::IntegratedGpu => 2,
        DeviceType::Cpu => 3,
        DeviceType::VirtualGpu | DeviceType::Other => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config(vars: &[(&str, &str)]) -> GpuConfig {
        let vars: HashMap<String, String> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        GpuConfig::from_env(|name| vars.get(name).cloned())
    }

    #[test]
    fn the_environment_selects_backends_and_flags() {
        let cfg = config(&[
            ("EE_WGPU_BACKEND", "VULKAN"),
            ("EE_WGPU_FLAGS", "3"),
            ("EE_WGPU_FALLBACK", "1"),
            ("EE_WGPU_DX12_COMPILER", "DXC"),
        ]);
        assert_eq!(cfg.backends, Backends::VULKAN);
        assert_eq!(cfg.flags, InstanceFlags::DEBUG | InstanceFlags::VALIDATION);
        assert!(cfg.force_fallback && cfg.dxc);
        let cfg = config(&[]);
        assert_eq!(cfg.backends, Backends::DX12 | Backends::VULKAN | Backends::METAL);
        assert_eq!(cfg.flags, InstanceFlags::empty());
        assert!(!cfg.force_fallback && !cfg.dxc);
        assert_eq!(config(&[("EE_WGPU_BACKEND", "gl")]).backends, Backends::GL);
        assert_eq!(config(&[("EE_WGPU_BACKEND", "noop")]).backends, Backends::NOOP);
        assert_eq!(config(&[("EE_WGPU_FLAGS", "0x4")]).flags, InstanceFlags::DISCARD_HAL_LABELS);
    }

    #[test]
    fn the_empty_backend_needs_no_adapter() {
        let config = GpuConfig { backends: Backends::NOOP, ..config(&[]) };
        let gpu = Gpu::new(&config, |error| panic!("{error}")).unwrap();
        assert_eq!(gpu.info().backend, backend_number(Backend::Noop));
    }

    #[test]
    fn instance_flags_translate_the_webgpu_bits() {
        assert_eq!(instance_flags(0), InstanceFlags::empty());
        assert_eq!(instance_flags(1), InstanceFlags::DEBUG);
        assert_eq!(instance_flags(2), InstanceFlags::VALIDATION);
        assert_eq!(instance_flags(3), InstanceFlags::DEBUG | InstanceFlags::VALIDATION);
        assert_eq!(instance_flags(4), InstanceFlags::DISCARD_HAL_LABELS);
    }

    #[test]
    fn limits_prefer_the_defaults_and_clamp_to_the_adapter() {
        let adapter = Limits { max_texture_dimension_2d: 4096, ..Limits::default() };
        let limits = base_limits(&adapter);
        assert_eq!(limits.max_texture_dimension_2d, 4096);
        assert_eq!(limits.max_bind_groups, Limits::default().max_bind_groups);
        let limits = base_limits(&Limits::downlevel_webgl2_defaults());
        assert_eq!(limits.max_storage_buffers_per_shader_stage, 0);
    }

    #[test]
    fn only_an_old_nvidia_vulkan_driver_gives_way_to_dx12() {
        let adapter = |backend, vendor, driver_info: &str, device_type| wgpu::AdapterInfo {
            name: String::new(),
            vendor,
            device: 0,
            device_type,
            driver: String::new(),
            driver_info: driver_info.to_owned(),
            backend,
        };
        let vulkan = |vendor, driver_info| {
            old_nvidia_vulkan(&adapter(Backend::Vulkan, vendor, driver_info, DeviceType::DiscreteGpu))
        };
        assert!(vulkan(NVIDIA, "425.31"));
        assert!(!vulkan(NVIDIA, "440.97"));
        assert!(!vulkan(NVIDIA, "560.94"));
        assert!(!vulkan(NVIDIA, "?"), "wgpu's text for an unknown version");
        assert!(!vulkan(0x1002, "2.0.106"), "AMD numbers its drivers otherwise");
        assert!(!old_nvidia_vulkan(&adapter(Backend::Dx12, NVIDIA, "425.31", DeviceType::DiscreteGpu)));
        // the adapters of a GTX 780M's computer, WARP the last
        assert!(replaces_vulkan(&adapter(Backend::Dx12, NVIDIA, "", DeviceType::DiscreteGpu)));
        assert!(!replaces_vulkan(&adapter(Backend::Vulkan, NVIDIA, "425.31", DeviceType::DiscreteGpu)));
        assert!(!replaces_vulkan(&adapter(Backend::Dx12, 0x1414, "", DeviceType::Cpu)));
    }

    #[test]
    fn numberings_are_webgpu_h_values() {
        assert_eq!(backend_number(Backend::Dx12), 4);
        assert_eq!(backend_number(Backend::Vulkan), 6);
        assert_eq!(device_type_number(DeviceType::Cpu), 3);
        assert_eq!(device_type_number(DeviceType::DiscreteGpu), 1);
    }
}

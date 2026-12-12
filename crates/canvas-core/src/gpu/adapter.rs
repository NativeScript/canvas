//! Which GPU the process renders on (Windows): the OS default, or the high-performance or
//! low-power adapter, set by `CANVAS_GPU_PREFERENCE` or [`set_preference`]. ANGLE's D3D11 device
//! (WebGL) and the Direct3D 12 device (2D) share textures, so they must be on one adapter: the
//! preference is fixed once either exists.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIAdapter1, IDXGIFactory6, DXGI_ADAPTER_FLAG, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_CREATE_FACTORY_FLAGS, DXGI_GPU_PREFERENCE, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
    DXGI_GPU_PREFERENCE_MINIMUM_POWER, DXGI_GPU_PREFERENCE_UNSPECIFIED,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GpuPreference {
    #[default]
    Default = 0,
    LowPower = 1,
    HighPerformance = 2,
}

impl GpuPreference {
    /// `"default"`, `"low-power"` or `"high-performance"`, as `powerPreference` spells them.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "" | "default" => Some(Self::Default),
            "low-power" => Some(Self::LowPower),
            "high-performance" => Some(Self::HighPerformance),
            _ => None,
        }
    }

    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::LowPower,
            2 => Self::HighPerformance,
            _ => Self::Default,
        }
    }

    pub fn dxgi(self) -> DXGI_GPU_PREFERENCE {
        match self {
            Self::Default => DXGI_GPU_PREFERENCE_UNSPECIFIED,
            Self::LowPower => DXGI_GPU_PREFERENCE_MINIMUM_POWER,
            Self::HighPerformance => DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        }
    }
}

const UNSET: u8 = u8::MAX;
static PREFERENCE: AtomicU8 = AtomicU8::new(UNSET);
static FIXED: AtomicBool = AtomicBool::new(false);

pub fn preference() -> GpuPreference {
    let value = PREFERENCE.load(Ordering::Acquire);
    if value != UNSET {
        return GpuPreference::from_u8(value);
    }
    let from_env = std::env::var("CANVAS_GPU_PREFERENCE").ok().and_then(|value| {
        let parsed = GpuPreference::parse(&value);
        if parsed.is_none() {
            log::warn!("canvas: CANVAS_GPU_PREFERENCE={value:?} is not default, low-power or high-performance");
        }
        parsed
    });
    let _ = PREFERENCE.compare_exchange(
        UNSET,
        from_env.unwrap_or_default() as u8,
        Ordering::AcqRel,
        Ordering::Acquire,
    );
    GpuPreference::from_u8(PREFERENCE.load(Ordering::Acquire))
}

/// Sets the preference for devices made from now on. Once one exists it cannot change, and this
/// returns whether the one in use already matches.
pub fn set_preference(preference: GpuPreference) -> bool {
    if FIXED.load(Ordering::Acquire) {
        return self::preference() == preference;
    }
    PREFERENCE.store(preference as u8, Ordering::Release);
    true
}

/// For device creation: the preference, fixed from now on.
pub(crate) fn fix() -> GpuPreference {
    let preference = preference();
    FIXED.store(true, Ordering::Release);
    preference
}

/// The first hardware adapter in `preference` order; `None` leaves the choice to the OS.
pub(crate) fn adapter(preference: GpuPreference) -> Option<IDXGIAdapter1> {
    if preference == GpuPreference::Default {
        return None;
    }
    let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }.ok()?;
    (0..)
        .map_while(|index| unsafe { factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(index, preference.dxgi()) }.ok())
        .find(|adapter| {
            unsafe { adapter.GetDesc1() }
                .is_ok_and(|desc| !DXGI_ADAPTER_FLAG(desc.Flags as i32).contains(DXGI_ADAPTER_FLAG_SOFTWARE))
        })
}

/// `adapter` as the base interface D3D11CreateDevice takes.
pub(crate) fn dxgi_adapter(
    adapter: &IDXGIAdapter1,
) -> Option<windows::Win32::Graphics::Dxgi::IDXGIAdapter> {
    adapter.cast().ok()
}

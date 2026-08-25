//! GPU-facing data contracts. Concrete render pipelines belong in vertical slices.

#[cfg(feature = "backend")]
pub use wgpu;

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuPoint {
    pub position: [f32; 2],
    pub intensity: f32,
    pub _padding: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FramePolicy {
    /// Render only after state, viewport, or visibility changes.
    #[default]
    OnDemand,
    /// Match the host's animation frame cadence while interaction is active.
    Interactive,
    /// Lower-frequency ambient motion. The host chooses the exact cadence.
    Ambient,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameBudget {
    pub active_hz: u16,
    pub ambient_hz: u16,
    pub max_cpu_ms: f32,
}

impl Default for FrameBudget {
    fn default() -> Self {
        Self {
            active_hz: 60,
            ambient_hz: 20,
            max_cpu_ms: 4.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_point_is_a_stable_16_byte_record() {
        assert_eq!(std::mem::size_of::<GpuPoint>(), 16);
    }

    #[test]
    fn idle_rendering_is_on_demand() {
        assert_eq!(FramePolicy::default(), FramePolicy::OnDemand);
    }
}

//! Portable compute-dispatch planning and reference compositing for GPU adapters.

/// Workgroup dimensions used by the compositing compute shader.
pub const COMPOSITE_WORKGROUP_SIZE: u32 = 8;

/// A checked two-dimensional compute dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuDispatchPlan {
    pub width: u32,
    pub height: u32,
    pub workgroups_x: u32,
    pub workgroups_y: u32,
    pub invocation_capacity: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuComputeError {
    ZeroDimension,
    DimensionOverflow,
    DispatchLimitExceeded,
    BufferSizeOverflow,
    InvalidPixel,
}

impl GpuDispatchPlan {
    /// Plan a ceil-divided 8x8 dispatch without overflowing intermediate arithmetic.
    pub fn composite(
        width: u32,
        height: u32,
        max_workgroups_per_axis: u32,
    ) -> Result<Self, GpuComputeError> {
        if width == 0 || height == 0 {
            return Err(GpuComputeError::ZeroDimension);
        }
        let groups_x = width
            .checked_add(COMPOSITE_WORKGROUP_SIZE - 1)
            .ok_or(GpuComputeError::DimensionOverflow)?
            / COMPOSITE_WORKGROUP_SIZE;
        let groups_y = height
            .checked_add(COMPOSITE_WORKGROUP_SIZE - 1)
            .ok_or(GpuComputeError::DimensionOverflow)?
            / COMPOSITE_WORKGROUP_SIZE;
        if groups_x > max_workgroups_per_axis || groups_y > max_workgroups_per_axis {
            return Err(GpuComputeError::DispatchLimitExceeded);
        }
        let invocation_capacity = u64::from(groups_x)
            .checked_mul(u64::from(groups_y))
            .and_then(|value| {
                value.checked_mul(u64::from(
                    COMPOSITE_WORKGROUP_SIZE * COMPOSITE_WORKGROUP_SIZE,
                ))
            })
            .ok_or(GpuComputeError::DimensionOverflow)?;
        Ok(Self {
            width,
            height,
            workgroups_x: groups_x,
            workgroups_y: groups_y,
            invocation_capacity,
        })
    }

    /// Number of bytes required by one tightly packed vec4<f32> per pixel.
    pub fn rgba32f_buffer_bytes(self) -> Result<u64, GpuComputeError> {
        u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .and_then(|pixels| pixels.checked_mul(16))
            .ok_or(GpuComputeError::BufferSizeOverflow)
    }

    /// Check whether a global invocation belongs to the image.
    pub fn contains_invocation(self, x: u32, y: u32) -> bool {
        x < self.width && y < self.height
    }
}

/// Linear-light, premultiplied RGBA pixel used at the GPU storage-buffer boundary.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct PremultipliedRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl PremultipliedRgba {
    pub fn validate(self) -> bool {
        [self.r, self.g, self.b, self.a]
            .iter()
            .all(|value| value.is_finite())
            && (0.0..=1.0).contains(&self.a)
            && self.r >= 0.0
            && self.g >= 0.0
            && self.b >= 0.0
            && self.r <= self.a + 1e-6
            && self.g <= self.a + 1e-6
            && self.b <= self.a + 1e-6
    }

    /// Porter-Duff source-over in premultiplied linear-light space.
    pub fn source_over(self, destination: Self) -> Result<Self, GpuComputeError> {
        if !self.validate() || !destination.validate() {
            return Err(GpuComputeError::InvalidPixel);
        }
        let remaining = 1.0 - self.a;
        Ok(Self {
            r: self.r + destination.r * remaining,
            g: self.g + destination.g * remaining,
            b: self.b + destination.b * remaining,
            a: self.a + destination.a * remaining,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_ceil_divides_odd_dimensions() {
        let plan = GpuDispatchPlan::composite(17, 9, 65_535).unwrap();
        assert_eq!((plan.workgroups_x, plan.workgroups_y), (3, 2));
        assert_eq!(plan.invocation_capacity, 384);
        assert_eq!(plan.rgba32f_buffer_bytes().unwrap(), 17 * 9 * 16);
    }

    #[test]
    fn dispatch_rejects_zero_and_device_limit_overflow() {
        assert_eq!(
            GpuDispatchPlan::composite(0, 10, 10),
            Err(GpuComputeError::ZeroDimension)
        );
        assert_eq!(
            GpuDispatchPlan::composite(1024, 8, 4),
            Err(GpuComputeError::DispatchLimitExceeded)
        );
    }

    #[test]
    fn edge_invocations_are_guarded_by_image_dimensions() {
        let plan = GpuDispatchPlan::composite(9, 9, 65_535).unwrap();
        assert!(plan.contains_invocation(8, 8));
        assert!(!plan.contains_invocation(9, 8));
        assert!(!plan.contains_invocation(8, 9));
    }

    #[test]
    fn premultiplied_source_over_matches_porter_duff() {
        let source = PremultipliedRgba {
            r: 0.5,
            g: 0.0,
            b: 0.0,
            a: 0.5,
        };
        let destination = PremultipliedRgba {
            r: 0.0,
            g: 0.0,
            b: 0.25,
            a: 0.5,
        };
        let result = source.source_over(destination).unwrap();
        assert!((result.r - 0.5).abs() < 1e-6);
        assert!((result.b - 0.125).abs() < 1e-6);
        assert!((result.a - 0.75).abs() < 1e-6);
    }

    #[test]
    fn invalid_premultiplied_values_are_rejected() {
        let invalid = PremultipliedRgba {
            r: 0.8,
            g: 0.0,
            b: 0.0,
            a: 0.5,
        };
        assert_eq!(
            invalid.source_over(invalid),
            Err(GpuComputeError::InvalidPixel)
        );
    }
}

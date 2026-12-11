//! Foundational library for the Creative Studio editing engine.
//! The mathematical core is deliberately independent of UI and platform code.

pub mod colour;
pub mod curves;
pub mod geometry;
pub mod math;
pub mod numerics;
pub mod polygon;
pub mod spatial;

pub use geometry::{CubicBezier, Rect};
pub use math::{Mat3, Vec2};
pub use spatial::{Mat4, Quaternion, Vec3};

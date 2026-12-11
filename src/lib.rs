//! Foundational library for the Creative Studio editing engine.
//! The mathematical core is deliberately independent of UI and platform code.
pub mod advanced_geometry;
pub mod calculus;
pub mod camera;
pub mod colour;
pub mod colour_science;
pub mod curves;
pub mod geometry;
pub mod image_math;
pub mod math;
pub mod numerics;
pub mod optimisation;
pub mod polygon;
pub mod projective;
pub mod spatial;
pub mod typography_math;
pub use geometry::{CubicBezier, Rect};
pub use math::{Mat3, Vec2};
pub use spatial::{Mat4, Quaternion, Vec3};

//! Foundational library for the Creative Studio editing engine.
//!
//! This crate starts with deterministic, dependency-free 2D mathematics.
//! Higher-level document, command, rendering, and platform systems will build
//! on these tested primitives.

pub mod geometry;
pub mod math;

pub use geometry::{CubicBezier, Rect};
pub use math::{Mat3, Vec2};

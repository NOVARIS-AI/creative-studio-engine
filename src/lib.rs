//! Foundational library for the Creative Studio editing engine.
//! The mathematical core is deliberately independent of UI and platform code.
pub mod adaptive_stroke;
pub mod advanced_geometry;
pub mod animation;
pub mod autodiff;
pub mod calculus;
pub mod camera;
pub mod colour;
pub mod colour_difference;
pub mod colour_science;
pub mod curves;
pub mod document_format;
pub mod document_history;
pub mod document_tree;
pub mod editor;
pub mod engines;
pub mod geometry;
pub mod geometry_robust;
pub mod gpu;
#[cfg(feature = "wgpu-backend")]
pub mod gpu_blend;
pub mod gpu_compute;
pub mod gpu_conformance;
#[cfg(feature = "wgpu-backend")]
pub mod gpu_shadow;
pub mod image_2d;
pub mod image_math;
pub mod image_pipeline;
pub mod interaction;
pub mod layout_solver;
pub mod math;
pub mod numerics;
pub mod optimisation;
pub mod polygon;
pub mod projective;
pub mod render;
pub mod render_advanced;
pub mod resource_store;
pub mod runtime;
pub mod snapping;
pub mod spatial;
pub mod spatial_index;
pub mod svg_export;
pub mod text_layout;
pub mod tool_contracts;
pub mod tool_execution;
pub mod tool_registry;
pub mod tool_roadmap;
pub mod typography_math;
pub mod vector_path;
#[cfg(feature = "wgpu-backend")]
pub mod wgpu_backend;
pub use geometry::{CubicBezier, Rect};
pub use math::{Mat3, Vec2};
pub use spatial::{Mat4, Quaternion, Vec3};

//! Typed, permission-aware adapters for deterministic foundation operations.
//!
//! This layer deliberately accepts typed inputs rather than untrusted JSON. API
//! and UI adapters should validate/deserialize into these types before execution.
use crate::{
    colour::Lab,
    colour_difference, colour_science,
    editor::GraphicObject,
    image_math::{self, Plane},
    math::Vec2,
    optimisation::{self, LayoutItem},
    snapping::SnapSettings,
    tool_registry::{find_tool, ToolStatus},
    typography_math::{self, FontMetrics, GlyphAdvance},
    vector_path::VectorPath,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Compute,
    ReadDocument,
    EditDocument,
    Gpu,
    ExternalProvider,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPolicy {
    pub allowed_capabilities: Vec<Capability>,
    pub max_input_elements: usize,
}
impl Default for ExecutionPolicy {
    fn default() -> Self {
        Self {
            allowed_capabilities: vec![Capability::Compute, Capability::ReadDocument],
            max_input_elements: 1_000_000,
        }
    }
}
impl ExecutionPolicy {
    fn permits(&self, capability: Capability) -> bool {
        self.allowed_capabilities.contains(&capability)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolInput {
    FlattenPath {
        path: VectorPath,
        tolerance: f64,
        max_depth: u8,
    },
    ColourDifference76 {
        a: Lab,
        b: Lab,
    },
    ColourDifference2000 {
        a: Lab,
        b: Lab,
    },
    ScaleFontMetrics {
        metrics: FontMetrics,
        font_size: f64,
    },
    BreakTextLines {
        glyphs: Vec<GlyphAdvance>,
        max_width: f64,
    },
    ConvolveImage {
        plane: Plane,
        kernel: Vec<f32>,
        kernel_width: usize,
        kernel_height: usize,
    },
    ResampleImage {
        plane: Plane,
        width: usize,
        height: usize,
    },
    DistributeLayout {
        items: Vec<LayoutItem>,
        start: f64,
        end: f64,
    },
    SnapPoint {
        settings: SnapSettings,
        point: Vec2,
    },
    ReadObjectBounds {
        object: GraphicObject,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolOutput {
    Contours(Vec<Vec<Vec2>>),
    ColourDifference(f64),
    FontMetrics(typography_math::ScaledMetrics),
    TextLines(Vec<std::ops::Range<usize>>),
    ImagePlane(Plane),
    Positions(Vec<f64>),
    SnappedPoint(crate::snapping::SnapResult),
    ObjectBounds(Option<crate::geometry::Rect>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolExecutionError {
    UnknownTool,
    ToolNotImplemented,
    CapabilityDenied(Capability),
    InputLimitExceeded,
    OperationMismatch,
    InvalidInput,
}

fn require(policy: &ExecutionPolicy, capability: Capability) -> Result<(), ToolExecutionError> {
    if policy.permits(capability) {
        Ok(())
    } else {
        Err(ToolExecutionError::CapabilityDenied(capability))
    }
}

/// Execute a currently supported pure operation through its stable registry ID.
/// Mutating document operations remain routed through StudioRuntime so that
/// transactions, revisions, and undo/redo cannot be bypassed.
pub fn execute_registered(
    tool_id: &str,
    input: ToolInput,
    policy: &ExecutionPolicy,
) -> Result<ToolOutput, ToolExecutionError> {
    require(policy, Capability::Compute)?;
    let tool = find_tool(tool_id).ok_or(ToolExecutionError::UnknownTool)?;
    if tool.status != ToolStatus::Implemented {
        return Err(ToolExecutionError::ToolNotImplemented);
    }

    match (tool.operation, input) {
        (
            Some("curves.flatten_bezier"),
            ToolInput::FlattenPath {
                path,
                tolerance,
                max_depth,
            },
        ) => {
            if path.commands.len() > policy.max_input_elements {
                return Err(ToolExecutionError::InputLimitExceeded);
            }
            path.flatten(tolerance, max_depth)
                .map(ToolOutput::Contours)
                .map_err(|_| ToolExecutionError::InvalidInput)
        }
        (Some("colour.delta_e_76"), ToolInput::ColourDifference76 { a, b }) => {
            let value = colour_science::delta_e_76(a, b);
            value
                .is_finite()
                .then_some(ToolOutput::ColourDifference(value))
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (Some("colour.delta_e_2000"), ToolInput::ColourDifference2000 { a, b }) => {
            colour_difference::delta_e_2000(a, b)
                .map(ToolOutput::ColourDifference)
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (
            Some("typography.scale_metrics"),
            ToolInput::ScaleFontMetrics { metrics, font_size },
        ) => metrics
            .scale(font_size)
            .map(ToolOutput::FontMetrics)
            .ok_or(ToolExecutionError::InvalidInput),
        (Some("typography.line_break"), ToolInput::BreakTextLines { glyphs, max_width }) => {
            if glyphs.len() > policy.max_input_elements {
                return Err(ToolExecutionError::InputLimitExceeded);
            }
            typography_math::break_lines(&glyphs, max_width)
                .map(ToolOutput::TextLines)
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (
            Some("image.convolve"),
            ToolInput::ConvolveImage {
                plane,
                kernel,
                kernel_width,
                kernel_height,
            },
        ) => {
            if plane.data.len() > policy.max_input_elements
                || kernel.len() > policy.max_input_elements
            {
                return Err(ToolExecutionError::InputLimitExceeded);
            }
            image_math::convolve(&plane, &kernel, kernel_width, kernel_height)
                .map(ToolOutput::ImagePlane)
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (
            Some("image.bilinear_resample"),
            ToolInput::ResampleImage {
                plane,
                width,
                height,
            },
        ) => {
            let output_size = width
                .checked_mul(height)
                .ok_or(ToolExecutionError::InvalidInput)?;
            if plane.data.len() > policy.max_input_elements
                || output_size > policy.max_input_elements
            {
                return Err(ToolExecutionError::InputLimitExceeded);
            }
            image_math::resample_bilinear(&plane, width, height)
                .map(ToolOutput::ImagePlane)
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (
            Some("optimisation.distribute"),
            ToolInput::DistributeLayout { items, start, end },
        ) => {
            if items.len() > policy.max_input_elements {
                return Err(ToolExecutionError::InputLimitExceeded);
            }
            optimisation::distribute_evenly(&items, start, end)
                .map(ToolOutput::Positions)
                .ok_or(ToolExecutionError::InvalidInput)
        }
        (Some("snapping.snap"), ToolInput::SnapPoint { settings, point }) => settings
            .snap(point)
            .map(ToolOutput::SnappedPoint)
            .ok_or(ToolExecutionError::InvalidInput),
        (Some("geometry.bounds"), ToolInput::ReadObjectBounds { object }) => {
            require(policy, Capability::ReadDocument)?;
            Ok(ToolOutput::ObjectBounds(object.world_bounds()))
        }
        _ => Err(ToolExecutionError::OperationMismatch),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{geometry::Rect, math::Vec2, vector_path::PathCommand};

    fn policy() -> ExecutionPolicy {
        ExecutionPolicy::default()
    }

    #[test]
    fn dispatches_real_registered_colour_and_typography_operations() {
        let lab = Lab {
            l: 50.0,
            a: 0.0,
            b: 0.0,
        };
        assert_eq!(
            execute_registered(
                "color.delta_e_76",
                ToolInput::ColourDifference76 { a: lab, b: lab },
                &policy()
            )
            .unwrap(),
            ToolOutput::ColourDifference(0.0)
        );
        let metrics = FontMetrics {
            units_per_em: 1000.0,
            ascender: 800.0,
            descender: -200.0,
            line_gap: 0.0,
        };
        assert!(matches!(
            execute_registered(
                "type.metrics",
                ToolInput::ScaleFontMetrics {
                    metrics,
                    font_size: 20.0
                },
                &policy()
            ),
            Ok(ToolOutput::FontMetrics(_))
        ));
    }

    #[test]
    fn rejects_planned_unknown_and_mismatched_tools() {
        let lab = Lab {
            l: 50.0,
            a: 0.0,
            b: 0.0,
        };
        assert_eq!(
            execute_registered(
                "shape.star",
                ToolInput::ColourDifference76 { a: lab, b: lab },
                &policy()
            ),
            Err(ToolExecutionError::ToolNotImplemented)
        );
        assert_eq!(
            execute_registered(
                "not.real",
                ToolInput::ColourDifference76 { a: lab, b: lab },
                &policy()
            ),
            Err(ToolExecutionError::UnknownTool)
        );
        assert_eq!(
            execute_registered(
                "color.delta_e_76",
                ToolInput::SnapPoint {
                    settings: SnapSettings::default(),
                    point: Vec2::ZERO
                },
                &policy()
            ),
            Err(ToolExecutionError::OperationMismatch)
        );
    }

    #[test]
    fn enforces_capabilities_and_input_budgets() {
        let denied = ExecutionPolicy {
            allowed_capabilities: vec![],
            max_input_elements: 10,
        };
        let lab = Lab {
            l: 0.0,
            a: 0.0,
            b: 0.0,
        };
        assert_eq!(
            execute_registered(
                "color.delta_e_76",
                ToolInput::ColourDifference76 { a: lab, b: lab },
                &denied
            ),
            Err(ToolExecutionError::CapabilityDenied(Capability::Compute))
        );
        let path = VectorPath {
            commands: vec![PathCommand::MoveTo(Vec2::ZERO)],
        };
        let tiny = ExecutionPolicy {
            allowed_capabilities: vec![Capability::Compute],
            max_input_elements: 0,
        };
        assert_eq!(
            execute_registered(
                "path.flatten_bezier",
                ToolInput::FlattenPath {
                    path,
                    tolerance: 0.1,
                    max_depth: 8
                },
                &tiny
            ),
            Err(ToolExecutionError::InputLimitExceeded)
        );
    }

    #[test]
    fn dispatches_image_and_layout_operations() {
        let plane = Plane::new(1, 1, vec![0.5]).unwrap();
        assert!(matches!(
            execute_registered(
                "image.convolve",
                ToolInput::ConvolveImage {
                    plane,
                    kernel: vec![1.0],
                    kernel_width: 1,
                    kernel_height: 1
                },
                &policy()
            ),
            Ok(ToolOutput::ImagePlane(_))
        ));
        let items = vec![LayoutItem {
            position: 0.0,
            size: 10.0,
        }];
        assert!(matches!(
            execute_registered(
                "layout.distribute",
                ToolInput::DistributeLayout {
                    items,
                    start: 0.0,
                    end: 20.0
                },
                &policy()
            ),
            Ok(ToolOutput::Positions(_))
        ));
    }

    #[test]
    fn rejects_non_finite_colour_values() {
        let a = Lab {
            l: f64::NAN,
            a: 0.0,
            b: 0.0,
        };
        assert_eq!(
            execute_registered(
                "color.delta_e_2000",
                ToolInput::ColourDifference2000 { a, b: a },
                &policy()
            ),
            Err(ToolExecutionError::InvalidInput)
        );
    }

    #[test]
    fn reads_transformed_object_bounds() {
        let geometry = crate::editor::Geometry::Rectangle(
            Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 5.0)).unwrap(),
        );
        let object = GraphicObject::new(crate::editor::ObjectId(1), "box", geometry).unwrap();
        assert!(matches!(
            execute_registered(
                "shape.bounds",
                ToolInput::ReadObjectBounds { object },
                &policy()
            ),
            Ok(ToolOutput::ObjectBounds(Some(_)))
        ));
    }
}

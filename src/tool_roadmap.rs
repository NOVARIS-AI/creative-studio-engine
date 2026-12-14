//! Canonical 208-operation roadmap taxonomy from the approved planning pass.
//! Counts are tool-operation slots, not content items, presets, shapes or formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoadmapCategory {
    pub id: &'static str,
    pub name: &'static str,
    pub planned_tools: usize,
}

pub const ROADMAP_CATEGORIES: &[RoadmapCategory] = &[
    RoadmapCategory {
        id: "canvas_navigation",
        name: "Canvas and navigation",
        planned_tools: 10,
    },
    RoadmapCategory {
        id: "selection_transformation",
        name: "Selection and transformation",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "shapes_vector_geometry",
        name: "Shapes and vector geometry",
        planned_tools: 16,
    },
    RoadmapCategory {
        id: "drawing_vector_paths",
        name: "Drawing and vector paths",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "colour_painting",
        name: "Colour and painting operations",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "image_editing",
        name: "Image editing",
        planned_tools: 18,
    },
    RoadmapCategory {
        id: "effects_compositing",
        name: "Effects and compositing",
        planned_tools: 14,
    },
    RoadmapCategory {
        id: "layout_design_systems",
        name: "Layout and design systems",
        planned_tools: 14,
    },
    RoadmapCategory {
        id: "layers_components",
        name: "Layers and components",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "documents_publishing",
        name: "Documents and publishing",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "illustration_brushes",
        name: "Illustration and brushes",
        planned_tools: 10,
    },
    RoadmapCategory {
        id: "photo_retouching",
        name: "Photo retouching",
        planned_tools: 10,
    },
    RoadmapCategory {
        id: "ai_creation_assistance",
        name: "AI creation and assistance",
        planned_tools: 12,
    },
    RoadmapCategory {
        id: "branding_content",
        name: "Branding and content operations",
        planned_tools: 8,
    },
    RoadmapCategory {
        id: "collaboration_version_control",
        name: "Collaboration and version control",
        planned_tools: 8,
    },
    RoadmapCategory {
        id: "automation_workflows",
        name: "Automation and workflows",
        planned_tools: 8,
    },
    RoadmapCategory {
        id: "accessibility_quality",
        name: "Accessibility and quality control",
        planned_tools: 8,
    },
    RoadmapCategory {
        id: "integration_interoperability",
        name: "Integration and interoperability",
        planned_tools: 12,
    },
];

pub const fn roadmap_tool_count() -> usize {
    let mut total = 0;
    let mut i = 0;
    while i < ROADMAP_CATEGORIES.len() {
        total += ROADMAP_CATEGORIES[i].planned_tools;
        i += 1;
    }
    total
}

pub const TOTAL_ROADMAP_TOOLS: usize = 208;
const _: () = assert!(roadmap_tool_count() == TOTAL_ROADMAP_TOOLS);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn roadmap_has_eighteen_unique_categories_and_208_slots() {
        assert_eq!(ROADMAP_CATEGORIES.len(), 18);
        assert_eq!(roadmap_tool_count(), 208);
        let ids: HashSet<_> = ROADMAP_CATEGORIES
            .iter()
            .map(|category| category.id)
            .collect();
        assert_eq!(ids.len(), ROADMAP_CATEGORIES.len());
    }

    #[test]
    fn every_category_has_a_nonzero_tool_allocation() {
        assert!(ROADMAP_CATEGORIES
            .iter()
            .all(|category| category.planned_tools > 0));
    }
}

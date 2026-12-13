# Creative Studio Engine — 208-tool roadmap

The approved product roadmap contains **208 genuine executable operations across 18 categories**. These are operations a designer or an authorized AI agent can invoke. Colours, shapes, palettes, presets, templates, fonts, file formats and other selectable content are not counted as tools.

## Category allocation

| # | Category | Tool operations |
|---:|---|---:|
| 1 | Canvas and navigation | 10 |
| 2 | Selection and transformation | 12 |
| 3 | Shapes and vector geometry | 16 |
| 4 | Drawing and vector paths | 12 |
| 5 | Colour and painting operations | 12 |
| 6 | Image editing | 18 |
| 7 | Effects and compositing | 14 |
| 8 | Layout and design systems | 14 |
| 9 | Layers and components | 12 |
| 10 | Documents and publishing | 12 |
| 11 | Illustration and brushes | 10 |
| 12 | Photo retouching | 10 |
| 13 | AI creation and assistance | 12 |
| 14 | Branding and content operations | 8 |
| 15 | Collaboration and version control | 8 |
| 16 | Automation and workflows | 8 |
| 17 | Accessibility and quality control | 8 |
| 18 | Integration and interoperability | 12 |
| | **Total** | **208** |

The sum is enforced by `src/tool_roadmap.rs` at compile time and covered by tests.

## Implementation status

The existing `src/tool_registry.rs` is an **initial 100-entry implementation tranche**, not the full product target. It currently distinguishes implemented entries from planned entries; the 208-slot roadmap is the authoritative scope. The 100-entry registry must be expanded in controlled batches with stable IDs, typed input/output schemas, validation, permissions, real engine execution and tests before entries are marked implemented.

The roadmap taxonomy does not invent missing tool names. Individual operation IDs are added only when their operation contract is specified and implemented. This avoids treating content items as tools or manufacturing a false 208-entry completion claim.

## Execution requirements

Every executable operation must have:
- A stable namespaced ID and a single documented purpose.
- Typed input and output contracts with bounds and validation.
- Capability checks for document reads/writes, GPU access and external providers.
- Transactional document mutation through the unified runtime, preserving revisions and undo/redo.
- Deterministic unit tests, negative tests and integration tests for its real engine adapter.
- A clear status: planned, implemented, or unavailable because a required backend is not configured.

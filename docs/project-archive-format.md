# Creative Studio project archive (NVCSAR01)

## Purpose

The project archive is the portable persistence boundary for editable Creative Studio documents. It stores source data rather than rendered previews, so a project can be reopened and edited on another supported client.

## Versioning and safety

- Magic: eight bytes, `NVCSAR01`.
- Version: unsigned 16-bit little-endian integer; current version is `3`. Version 1 and 2 archives remain readable; versions 1/2 migrate in memory with an empty first-class scene matching the document dimensions.
- All integers and IEEE-754 f64 values are little-endian.
- Boolean values are encoded strictly as 0 or 1.
- Strings are UTF-8 with a u32 byte length.
- Collections use u32 element counts.
- Resource payloads use a u32 byte length followed by raw bytes.
- The decoder rejects unsupported versions, malformed UTF-8, invalid enum tags, non-finite geometry/transforms/opacity, duplicate IDs, invalid layer edges, dangling object-to-layer references, dangling SVG resource references, invalid resource revisions, over-budget resources, truncation and trailing bytes.
- The current archive limit is 256 MiB. Object, layer, resource, polygon-point and string counts are bounded before allocation.

## Section order

1. Header magic and format version.
2. Canvas width and height.
3. Graphic objects in document stacking order.
4. Layer/group nodes in stable ID order.
5. Root layer IDs in visual stacking order.
6. Object-to-layer assignments in stable object-ID order.
7. Resource-store byte budget.
8. Embedded resources in stable resource-ID order.\n9. Ordered placed assets (version 2+), with SVG assets referencing embedded vector-image resources and vector paths storing editable commands, affine transforms, fill/stroke styles, opacity and tessellation tolerance.
10. First-class scene (version 3+): scene dimensions, then bottom-to-top ordered scene nodes. Each node stores stable ID, name, affine transform, visibility, lock state, opacity, and a typed payload for raster image, shaped text, shape geometry, SVG placement, or editable vector path. Resource-backed image/SVG nodes must reference compatible embedded resources. Scene node counts and path commands are bounded.

## Graphic object record

Each object stores its stable u64 ID, UTF-8 name, geometry tag and geometry payload, nine row-major f64 transform values, visibility, lock state and opacity.

Geometry tags are:
- 0: rectangle, two 2D points (minimum and maximum).
- 1: ellipse, two 2D points (minimum and maximum).
- 2: polygon, a bounded point count followed by 2D points.

## Layer and group record

A layer/group stores its stable u64 ID, name, optional parent ID, ordered child IDs, local visibility, local lock state and local opacity. A node with children acts as a group; groups and leaf layers share the same stable tree representation. Parent/child links and root order are both stored and cross-validated.

The runtime supports nested creation, reparenting, sibling reordering, renaming, local state changes and atomic subtree deletion. Deleting a group also clears assignments that point into the removed subtree. Effective visibility, lock and opacity are inherited through ancestors.

## Resources

Each resource stores a stable ID, typed kind, MIME type, revision and bytes. The decoder rebuilds the bounded resource store and verifies that IDs are unique, revisions are nonzero, metadata is valid and the aggregate byte count does not exceed the archive's declared budget.

## Runtime integration

- `StudioRuntime::save_project()` produces the versioned archive.
- `StudioRuntime::load_project(bytes)` validates the archive and rebuilds the spatial index and initial document history.
- Runtime indexes are derived state and are never serialized as authoritative data.
- The loaded runtime starts a fresh in-memory history at the restored document state; historical undo stacks and collaboration sessions are not included in version 1.

## Compatibility policy

Future format changes must increment the version when the binary layout changes. Readers must reject unknown versions rather than guessing. Migration code should be explicit and tested with fixtures for each supported historical version.
\n## Placed assets (version 2)\n\nAssets are stored in stable visual order. An SVG placement references a `VectorImage` resource with MIME type `image/svg+xml` and stores document-pixel origin, destination size and opacity. Vector placements store editable path commands (`MoveTo`, `LineTo`, `CubicTo`, `Close`), a row-major affine transform, optional fill and stroke colors, stroke width, opacity and Lyon tessellation tolerance. Asset counts and path-command counts are bounded. SVG bytes remain subject to the resource-store byte budget; no external files or URLs are fetched while rendering. Version 1 projects load with no placed assets.\n
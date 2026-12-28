//! Headless document and editing model shared by manual tools and AI commands.
use crate::{
    geometry::Rect,
    math::{Mat3, Vec2},
    polygon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    Rectangle(Rect),
    Ellipse(Rect),
    Polygon(Vec<Vec2>),
}

impl Geometry {
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Self::Rectangle(r) | Self::Ellipse(r) => Some(*r),
            Self::Polygon(points) => polygon::bounds(points),
        }
    }
    pub fn validate(&self) -> bool {
        match self {
            Self::Rectangle(r) | Self::Ellipse(r) => r.min.is_finite() && r.max.is_finite(),
            Self::Polygon(p) => p.len() >= 3 && p.iter().all(|v| v.is_finite()),
        }
    }
    /// Test a point in object-local coordinates against the actual geometry.\n    pub fn contains_point(&self, p: Vec2) -> bool {\n        p.is_finite() && self.contains_local(p)\n    }\n\n    fn contains_local(&self, p: Vec2) -> bool {
        match self {
            Self::Rectangle(r) => r.contains(p),
            Self::Ellipse(r) => {
                let rx = r.width() * 0.5;
                let ry = r.height() * 0.5;
                if rx <= 0.0 || ry <= 0.0 {
                    return false;
                }
                let c = (r.min + r.max) * 0.5;
                let x = (p.x - c.x) / rx;
                let y = (p.y - c.y) / ry;
                x * x + y * y <= 1.0
            }
            Self::Polygon(points) => polygon::contains_point(points, p),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphicObject {
    pub id: ObjectId,
    pub name: String,
    pub geometry: Geometry,
    pub transform: Mat3,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f64,
}
impl GraphicObject {
    pub fn new(id: ObjectId, name: impl Into<String>, geometry: Geometry) -> Option<Self> {
        if !geometry.validate() {
            return None;
        }
        Some(Self {
            id,
            name: name.into(),
            geometry,
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
        })
    }
    pub fn validate(&self) -> bool {
        self.geometry.validate()
            && self.transform.is_finite()
            && self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
    }
    pub fn world_bounds(&self) -> Option<Rect> {
        let b = self.geometry.bounds()?;
        let pts = [
            b.min,
            Vec2::new(b.max.x, b.min.y),
            b.max,
            Vec2::new(b.min.x, b.max.y),
        ]
        .map(|p| self.transform.transform_point(p));
        if pts.iter().any(|p| !p.is_finite()) {
            return None;
        }
        let (mut lo, mut hi) = (pts[0], pts[0]);
        for p in &pts[1..] {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        }
        Rect::new(lo, hi)
    }
    pub fn hit_test(&self, world: Vec2) -> bool {
        if !self.visible || !world.is_finite() {
            return false;
        }
        let Some(local) = inverse_affine(self.transform).map(|m| m.transform_point(world)) else {
            return false;
        };
        self.geometry.contains_local(local)
    }
}

/// Inverse for affine 3x3 matrices. Perspective matrices are deliberately rejected.
pub fn inverse_affine(m: Mat3) -> Option<Mat3> {
    if !m.is_finite()
        || m.m[2][0].abs() > 1e-12
        || m.m[2][1].abs() > 1e-12
        || (m.m[2][2] - 1.0).abs() > 1e-12
    {
        return None;
    }
    let (a, b, tx) = (m.m[0][0], m.m[0][1], m.m[0][2]);
    let (c, d, ty) = (m.m[1][0], m.m[1][1], m.m[1][2]);
    let det = a * d - b * c;
    if !det.is_finite() || det.abs() <= f64::EPSILON {
        return None;
    }
    let inv = 1.0 / det;
    Some(Mat3::new([
        [d * inv, -b * inv, (b * ty - d * tx) * inv],
        [-c * inv, a * inv, (c * tx - a * ty) * inv],
        [0.0, 0.0, 1.0],
    ]))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub objects: Vec<GraphicObject>,
    next_id: u64,
}
impl Document {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self {
            width,
            height,
            objects: Vec::new(),
            next_id: 1,
        })
    }
    pub fn allocate_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }
    pub fn get(&self, id: ObjectId) -> Option<&GraphicObject> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn get_mut(&mut self, id: ObjectId) -> Option<&mut GraphicObject> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    pub fn validate(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.objects.iter().all(GraphicObject::validate)
            && self
                .objects
                .iter()
                .enumerate()
                .all(|(i, o)| self.objects[..i].iter().all(|p| p.id != o.id))
    }
    pub fn hit_test(&self, point: Vec2) -> Option<ObjectId> {
        self.objects
            .iter()
            .rev()
            .find(|o| !o.locked && o.hit_test(point))
            .map(|o| o.id)
    }
    pub fn selection_bounds(&self, ids: &[ObjectId]) -> Option<Rect> {
        let mut it = ids.iter().filter_map(|id| self.get(*id)?.world_bounds());
        let first = it.next()?;
        Some(it.fold(first, Rect::union))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditCommand {
    Add(GraphicObject),
    Delete(ObjectId),
    Transform { id: ObjectId, transform: Mat3 },
    SetVisibility { id: ObjectId, visible: bool },
    Reorder { id: ObjectId, index: usize },
    Batch(Vec<EditCommand>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    MissingObject,
    DuplicateId,
    InvalidObject,
    LockedObject,
    InvalidTransform,
    InvalidIndex,
}

impl Document {
    /// Applies one atomic edit and returns its inverse for undo.
    pub fn apply(&mut self, command: EditCommand) -> Result<EditCommand, EditError> {
        match command {
            EditCommand::Add(object) => {
                if !object.validate() {
                    return Err(EditError::InvalidObject);
                }
                if self.get(object.id).is_some() {
                    return Err(EditError::DuplicateId);
                }
                let id = object.id;
                self.objects.push(object);
                self.next_id = self.next_id.max(id.0.saturating_add(1));
                Ok(EditCommand::Delete(id))
            }
            EditCommand::Delete(id) => {
                let i = self
                    .objects
                    .iter()
                    .position(|o| o.id == id)
                    .ok_or(EditError::MissingObject)?;
                if self.objects[i].locked {
                    return Err(EditError::LockedObject);
                }
                let object = self.objects.remove(i);
                Ok(EditCommand::Add(object))
            }
            EditCommand::Transform { id, transform } => {
                if !transform.is_finite() {
                    return Err(EditError::InvalidTransform);
                }
                let object = self.get_mut(id).ok_or(EditError::MissingObject)?;
                if object.locked {
                    return Err(EditError::LockedObject);
                }
                let old = object.transform;
                object.transform = transform;
                Ok(EditCommand::Transform { id, transform: old })
            }
            EditCommand::SetVisibility { id, visible } => {
                let object = self.get_mut(id).ok_or(EditError::MissingObject)?;
                let old = object.visible;
                object.visible = visible;
                Ok(EditCommand::SetVisibility { id, visible: old })
            }
            EditCommand::Batch(commands) => {
                let mut inverses = Vec::new();
                for item in commands {
                    match self.apply(item) {
                        Ok(inv) => inverses.push(inv),
                        Err(e) => {
                            for inv in inverses.into_iter().rev() {
                                let _ = self.apply(inv);
                            }
                            return Err(e);
                        }
                    }
                }
                inverses.reverse();
                Ok(EditCommand::Batch(inverses))
            }
            EditCommand::Reorder { id, index } => {
                let old = self
                    .objects
                    .iter()
                    .position(|o| o.id == id)
                    .ok_or(EditError::MissingObject)?;
                if index >= self.objects.len() {
                    return Err(EditError::InvalidIndex);
                }
                let object = self.objects.remove(old);
                self.objects.insert(index, object);
                Ok(EditCommand::Reorder { id, index: old })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditorState {
    pub document: Document,
    pub selection: Vec<ObjectId>,
    undo: Vec<EditCommand>,
    redo: Vec<EditCommand>,
}
impl EditorState {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            selection: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
    pub fn select(&mut self, ids: Vec<ObjectId>) {
        self.selection = ids
            .into_iter()
            .filter(|id| self.document.get(*id).is_some())
            .collect();
        self.selection.sort();
        self.selection.dedup();
    }
    pub fn execute(&mut self, command: EditCommand) -> Result<(), EditError> {
        let inverse = self.document.apply(command)?;
        self.undo.push(inverse);
        self.redo.clear();
        Ok(())
    }
    pub fn undo(&mut self) -> Result<bool, EditError> {
        let Some(inverse) = self.undo.pop() else {
            return Ok(false);
        };
        match self.document.apply(inverse) {
            Ok(redo) => {
                self.redo.push(redo);
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }
    pub fn redo(&mut self) -> Result<bool, EditError> {
        let Some(command) = self.redo.pop() else {
            return Ok(false);
        };
        match self.document.apply(command) {
            Ok(inverse) => {
                self.undo.push(inverse);
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }
    pub fn transform_selection(&mut self, delta: Mat3) -> Result<(), EditError> {
        if !delta.is_finite() {
            return Err(EditError::InvalidTransform);
        }
        let edits: Vec<_> = self
            .selection
            .iter()
            .filter_map(|id| self.document.get(*id).map(|o| (*id, delta * o.transform)))
            .collect();
        if edits.len() != self.selection.len() {
            return Err(EditError::MissingObject);
        }
        let mut inverses = Vec::new();
        for (id, transform) in edits {
            match self
                .document
                .apply(EditCommand::Transform { id, transform })
            {
                Ok(inv) => inverses.push(inv),
                Err(e) => {
                    for inv in inverses.into_iter().rev() {
                        let _ = self.document.apply(inv);
                    }
                    return Err(e);
                }
            }
        }
        if !inverses.is_empty() {
            inverses.reverse();
            self.undo.push(EditCommand::Batch(inverses));
            self.redo.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect_object(id: u64, x: f64) -> GraphicObject {
        GraphicObject::new(
            ObjectId(id),
            format!("Rectangle {id}"),
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(x, 0.0), Vec2::new(10.0, 10.0)).unwrap(),
            ),
        )
        .unwrap()
    }
    #[test]
    fn hit_testing_respects_transform_and_topmost_order() {
        let mut d = Document::new(100, 100).unwrap();
        let a = rect_object(1, 0.0);
        let b = rect_object(2, 0.0);
        d.apply(EditCommand::Add(a)).unwrap();
        d.apply(EditCommand::Add(b)).unwrap();
        assert_eq!(d.hit_test(Vec2::new(5.0, 5.0)), Some(ObjectId(2)));
        d.apply(EditCommand::Transform {
            id: ObjectId(2),
            transform: Mat3::translation(20.0, 0.0),
        })
        .unwrap();
        assert_eq!(d.hit_test(Vec2::new(5.0, 5.0)), Some(ObjectId(1)));
        assert_eq!(d.hit_test(Vec2::new(25.0, 5.0)), Some(ObjectId(2)));
    }
    #[test]
    fn undo_redo_restores_object_transform() {
        let d = Document::new(100, 100).unwrap();
        let object = rect_object(1, 0.0);
        let id = object.id;
        let mut state = EditorState::new(d);
        state.execute(EditCommand::Add(object)).unwrap();
        state
            .execute(EditCommand::Transform {
                id,
                transform: Mat3::translation(12.0, 4.0),
            })
            .unwrap();
        assert_eq!(
            state.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(12.0, 4.0)
        );
        assert!(state.undo().unwrap());
        assert_eq!(
            state.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::ZERO
        );
        assert!(state.redo().unwrap());
        assert_eq!(
            state.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(12.0, 4.0)
        );
    }
    #[test]
    fn selection_transform_is_atomic_when_one_object_is_locked() {
        let mut d = Document::new(100, 100).unwrap();
        let a = rect_object(1, 0.0);
        let b = rect_object(2, 20.0);
        d.apply(EditCommand::Add(a)).unwrap();
        d.apply(EditCommand::Add(b)).unwrap();
        d.get_mut(ObjectId(2)).unwrap().locked = true;
        let mut state = EditorState::new(d);
        state.select(vec![ObjectId(1), ObjectId(2)]);
        assert_eq!(
            state.transform_selection(Mat3::translation(5.0, 0.0)),
            Err(EditError::LockedObject)
        );
        assert_eq!(
            state
                .document
                .get(ObjectId(1))
                .unwrap()
                .world_bounds()
                .unwrap()
                .min,
            Vec2::ZERO
        );
    }
    #[test]
    fn ellipse_hit_testing_uses_ellipse_not_its_bounding_box() {
        let geometry =
            Geometry::Ellipse(Rect::from_origin_size(Vec2::ZERO, Vec2::new(20.0, 10.0)).unwrap());
        let object = GraphicObject::new(ObjectId(1), "Ellipse", geometry).unwrap();
        assert!(object.hit_test(Vec2::new(10.0, 5.0)));
        assert!(!object.hit_test(Vec2::new(0.0, 0.0)));
    }
}

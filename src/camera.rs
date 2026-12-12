//! 3D camera, view and projection mathematics.
use crate::spatial::{Mat4, Vec3};
pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Option<Mat4> {
    let f = (target - eye).normalized()?;
    let s = f.cross(up).normalized()?;
    let u = s.cross(f);
    Some(Mat4::new([
        [s.x, s.y, s.z, -s.dot(eye)],
        [u.x, u.y, u.z, -u.dot(eye)],
        [-f.x, -f.y, -f.z, f.dot(eye)],
        [0., 0., 0., 1.],
    ]))
}
pub fn perspective(vertical_fov_radians: f64, aspect: f64, near: f64, far: f64) -> Option<Mat4> {
    if !vertical_fov_radians.is_finite()
        || !aspect.is_finite()
        || !near.is_finite()
        || !far.is_finite()
        || vertical_fov_radians <= 0.
        || vertical_fov_radians >= core::f64::consts::PI
        || aspect <= 0.
        || near <= 0.
        || far <= near
    {
        return None;
    }
    let f = 1.0 / (vertical_fov_radians * 0.5).tan();
    Some(Mat4::new([
        [f / aspect, 0., 0., 0.],
        [0., f, 0., 0.],
        [0., 0., far / (near - far), (far * near) / (near - far)],
        [0., 0., -1., 0.],
    ]))
}
pub fn orthographic(
    left: f64,
    right: f64,
    bottom: f64,
    top: f64,
    near: f64,
    far: f64,
) -> Option<Mat4> {
    if [left, right, bottom, top, near, far]
        .iter()
        .any(|v| !v.is_finite())
        || right == left
        || top == bottom
        || far == near
    {
        return None;
    }
    Some(Mat4::new([
        [
            2. / (right - left),
            0.,
            0.,
            -(right + left) / (right - left),
        ],
        [
            0.,
            2. / (top - bottom),
            0.,
            -(top + bottom) / (top - bottom),
        ],
        [0., 0., 1. / (near - far), near / (near - far)],
        [0., 0., 0., 1.],
    ]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn view_maps_eye_to_origin() {
        let v = look_at(Vec3::new(0., 0., 5.), Vec3::ZERO, Vec3::new(0., 1., 0.)).unwrap();
        let p = v.transform_point(Vec3::new(0., 0., 5.)).unwrap();
        assert!(p.length() < 1e-10);
    }
    #[test]
    fn projection_validation() {
        assert!(perspective(1., 16. / 9., 0.1, 100.).is_some());
        assert!(perspective(0., 1., 0.1, 10.).is_none());
    }
}

use base64::Engine as _;

fn main() {
    // Keep the source tree lightweight while ensuring Tauri's default bundle icon
    // exists before its build-time config validation runs.
    const ICON: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAABoklEQVR4nO2bQRaDIAxEa18P0G669n4ewbVH8H7epF258VkSyITBkr9WGMYYEOLwfL0/t465swWwCQPYAtiEAWwBbMIAtgA2j9odztMmXrOso7uOncF7IaQZsISnIW4GIAZ+xMMIuAEeAz+CNAKaBGsMHt0PJAJyBGmeHrq9FGYDvLO6d/smAyRxKWFn9+Zer703RXEOSAla1hGesaU2S/NCkQHS4D1BmwCdBWqt4KjT4C+Xay5fU/3lRkGWAa0MXuo3xwTzK8AaPKp/tQG1VnkotHpNEcB++jsWHSoDrvb0dzS6iyOglae/U30l+C+EAdIFuR8tTM50SXmg+wgw7QqjZwdLe5EECwkD2ALYdG+AKQmiNzsZ02v3ESAaULK4YFESVREBbAFsXM4FGLieC7T68SOh0W16BVqJAosOtQFXiwKtXnMSZEeBtf8sA1CnMSgQBzXZEdCKCahTqu5LZIoM8Din14I+mnc5F5inzWW7zKMuIWqEokoMWChZcyZALcy6L5GJWuGoFq/832B3/wu0TmyJsQWwCQPYAtiEAWwBbL5lK79tMvdq8QAAAABJRU5ErkJggg==";
    let icon_dir = std::path::Path::new("icons");
    std::fs::create_dir_all(icon_dir).expect("create Tauri icon directory");
    let icon = base64::engine::general_purpose::STANDARD
        .decode(ICON)
        .expect("decode embedded Creative Studio icon");
    std::fs::write(icon_dir.join("icon.png"), icon).expect("write Tauri bundle icon");
    tauri_build::build();
}

pub mod camera;
pub mod renderer;
pub mod app;

pub use app::{IridiumApp, Game};
pub use camera::{Camera3D, Camera2D, CameraUniform};

/// Reeksportuj gpucube::prelude i glam żeby użytkownik silnika
/// nie musiał dodawać ich osobno jako zależności.
pub mod prelude {
    pub use crate::{IridiumApp, Game};
    pub use crate::camera::{Camera3D, Camera2D, CameraUniform};
    pub use gpucube::prelude::*;
    pub use glam::{Vec2, Vec3, Vec4, Mat4, Quat};
}
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec2};
use gpucube::prelude::*;

// ─── Uniform wysyłany do shadera ──────────────────────────────────────────────

/// Dane kamery wyrównane do 16 bajtów — bezpośrednio do uniform buffera.
/// W WGSL: `struct CameraUniform { view_proj: mat4x4<f32> }`
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CameraUniform {
    /// view * projection — gotowe do mnożenia w vertex shaderze.
    pub view_proj: [[f32; 4]; 4],
}

impl Default for CameraUniform {
    fn default() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

// ─── Camera3D ─────────────────────────────────────────────────────────────────

/// Kamera perspektywiczna 3D.
///
/// ```rust
/// let mut cam = Camera3D::new(surface.aspect());
/// cam.position = Vec3::new(0.0, 2.0, 5.0);
/// cam.look_at = Vec3::ZERO;
///
/// // w init():
/// let cam_buf = cam.create_buffer(ctx);
///
/// // w update():
/// cam.aspect = surface.aspect();
/// cam_buf.write(ctx, &[cam.uniform()]);
/// ```
#[derive(Debug, Clone)]
pub struct Camera3D {
    /// Pozycja kamery w przestrzeni świata.
    pub position: Vec3,
    /// Punkt na który patrzy kamera.
    pub look_at: Vec3,
    /// Wektor "góry" — zazwyczaj Vec3::Y.
    pub up: Vec3,
    /// Pionowy kąt widzenia w radianach.
    pub fov_y: f32,
    /// Stosunek szerokości do wysokości — aktualizuj przy resize.
    pub aspect: f32,
    /// Bliska płaszczyzna odcinania.
    pub near: f32,
    /// Daleka płaszczyzna odcinania.
    pub far: f32,
}

impl Camera3D {
    pub fn new(aspect: f32) -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, 5.0),
            look_at: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: std::f32::consts::FRAC_PI_4, // 45°
            aspect,
            near: 0.1,
            far: 1000.0,
        }
    }

    /// Oblicza macierz view * projection.
    pub fn view_proj(&self) -> Mat4 {
        let view = Mat4::look_at_rh(self.position, self.look_at, self.up);
        let proj = Mat4::perspective_rh(self.fov_y, self.aspect, self.near, self.far);
        proj * view
    }

    /// Buduje CameraUniform gotowy do wrzucenia w bufor.
    pub fn uniform(&self) -> CameraUniform {
        CameraUniform {
            view_proj: self.view_proj().to_cols_array_2d(),
        }
    }

    /// Tworzy TypedBuffer<CameraUniform> z aktualnymi danymi.
    pub fn create_buffer(&self, ctx: &GpuContext) -> TypedBuffer<CameraUniform> {
        TypedBuffer::uniform(ctx, &[self.uniform()], Some("camera3d_uniform"))
    }

    /// Przesuwa kamerę wzdłuż wektora "do przodu" (look_at - position).
    pub fn dolly(&mut self, delta: f32) {
        let forward = (self.look_at - self.position).normalize_or_zero();
        self.position += forward * delta;
        self.look_at += forward * delta;
    }

    /// Obrót wokół look_at w poziomie (yaw) i pionie (pitch), w radianach.
    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        let offset = self.position - self.look_at;
        let radius = offset.length();

        let yaw = Mat4::from_rotation_y(delta_yaw);
        let right = offset.cross(self.up).normalize_or_zero();
        let pitch = Mat4::from_axis_angle(right, delta_pitch);

        let new_offset = (pitch * yaw).transform_vector3(offset);

        // Zapobiegamy przewróceniu kamery (gimbal lock przy ±90°)
        let new_up = new_offset.normalize_or_zero().cross(right);
        if new_up.y.abs() > 0.01 {
            self.position = self.look_at + new_offset.normalize() * radius;
        }
    }
}

// ─── Camera2D ─────────────────────────────────────────────────────────────────

/// Kamera ortograficzna 2D.
///
/// Układ współrzędnych: Y w górę, środek ekranu to (0, 0).
///
/// ```rust
/// let mut cam = Camera2D::new(1280.0, 720.0);
/// cam.position = Vec2::new(100.0, 0.0); // przesuń viewport
/// cam.zoom = 2.0;                        // przybliż
/// ```
#[derive(Debug, Clone)]
pub struct Camera2D {
    /// Pozycja centrum viewportu w przestrzeni świata.
    pub position: Vec2,
    /// Mnożnik zoom — >1 przybliża, <1 oddala.
    pub zoom: f32,
    /// Szerokość viewportu w pikselach — aktualizuj przy resize.
    pub width: f32,
    /// Wysokość viewportu w pikselach — aktualizuj przy resize.
    pub height: f32,
    /// Głębokość near (domyślnie -1.0 — wystarczy dla 2D).
    pub near: f32,
    /// Głębokość far (domyślnie 1.0).
    pub far: f32,
}

impl Camera2D {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            position: Vec2::ZERO,
            zoom: 1.0,
            width,
            height,
            near: -1.0,
            far: 1.0,
        }
    }

    /// Oblicza macierz ortograficzną view * projection.
    pub fn view_proj(&self) -> Mat4 {
        let half_w = (self.width / 2.0) / self.zoom;
        let half_h = (self.height / 2.0) / self.zoom;

        let proj = Mat4::orthographic_rh(
            self.position.x - half_w,
            self.position.x + half_w,
            self.position.y - half_h,
            self.position.y + half_h,
            self.near,
            self.far,
        );
        proj // view jest zawarty w przesunięciu projekcji
    }

    /// Buduje CameraUniform gotowy do wrzucenia w bufor.
    pub fn uniform(&self) -> CameraUniform {
        CameraUniform {
            view_proj: self.view_proj().to_cols_array_2d(),
        }
    }

    /// Tworzy TypedBuffer<CameraUniform> z aktualnymi danymi.
    pub fn create_buffer(&self, ctx: &GpuContext) -> TypedBuffer<CameraUniform> {
        TypedBuffer::uniform(ctx, &[self.uniform()], Some("camera2d_uniform"))
    }

    /// Aktualizuje rozmiar viewportu (wywołaj w resized()).
    pub fn resize(&mut self, w: f32, h: f32) {
        self.width = w;
        self.height = h;
    }

    /// Konwertuje pozycję ekranową (piksele, lewy górny = 0,0)
    /// na współrzędne świata.
    pub fn screen_to_world(&self, screen_pos: Vec2) -> Vec2 {
        let half_w = (self.width / 2.0) / self.zoom;
        let half_h = (self.height / 2.0) / self.zoom;
        Vec2::new(
            self.position.x + (screen_pos.x / self.width - 0.5) * half_w * 2.0,
            self.position.y + (0.5 - screen_pos.y / self.height) * half_h * 2.0,
        )
    }
}

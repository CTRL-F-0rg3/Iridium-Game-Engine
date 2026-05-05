use gpucube::prelude::*;

/// Trait implementowany przez użytkownika silnika.
/// Odpowiednik AppHandler z gpucube, ale wyżej poziomowy.
///
/// Przykład:
/// ```rust
/// struct MyGame { mesh: Mesh }
///
/// impl Game for MyGame {
///     fn init(&mut self, ctx: &GpuContext, surface: &GpuSurface) { ... }
///     fn update(&mut self, dt: f32) { ... }
///     fn render(&mut self, ctx: &GpuContext, surface: &mut GpuSurface) { ... }
/// }
/// ```
pub trait Game: 'static {
    /// Jednorazowo po starcie — tutaj twórz meshe, shadery, pipeline.
    fn init(&mut self, ctx: &GpuContext, surface: &GpuSurface) {}

    /// Wywoływane co klatkę przed render(). `dt` to delta-time w sekundach.
    fn update(&mut self, dt: f32) {}

    /// Wymagane — rysuj tutaj.
    fn render(&mut self, ctx: &GpuContext, surface: &mut GpuSurface);

    /// Opcjonalne — reaguj na resize. Surface jest już zaktualizowany.
    fn resized(&mut self, ctx: &GpuContext, surface: &GpuSurface, w: u32, h: u32) {}

    /// Opcjonalne — surowe eventy z winit.
    /// Zwróć true jeśli chcesz skonsumować event (gpucube go nie dostanie).
    fn event(&mut self, ctx: &GpuContext, event: &winit::event::WindowEvent) -> bool {
        false
    }

    /// Opcjonalne — sprzątanie przed zamknięciem.
    fn exit(&mut self, ctx: &GpuContext) {}
}

// ─── Wewnętrzny adapter ───────────────────────────────────────────────────────

/// Wrapper który trzyma implementację `Game` użytkownika
/// i tłumaczy wywołania gpucube::AppHandler → Game.
pub(crate) struct IridiumAdapter<G: Game> {
    game: G,
    last_frame: std::time::Instant,
}

impl<G: Game> IridiumAdapter<G> {
    pub fn new(game: G) -> Self {
        Self {
            game,
            last_frame: std::time::Instant::now(),
        }
    }
}

impl<G: Game> AppHandler for IridiumAdapter<G> {
    fn init(&mut self, ctx: &GpuContext, surface: &GpuSurface) {
        self.last_frame = std::time::Instant::now();
        self.game.init(ctx, surface);
    }

    fn render(&mut self, ctx: &GpuContext, surface: &mut GpuSurface) {
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        self.game.update(dt);
        self.game.render(ctx, surface);
    }

    fn resized(&mut self, ctx: &GpuContext, surface: &GpuSurface, w: u32, h: u32) {
        self.game.resized(ctx, surface, w, h);
    }

    fn event(&mut self, ctx: &GpuContext, event: winit::event::WindowEvent) -> bool {
        self.game.event(ctx, &event)
    }

    fn exit(&mut self, ctx: &GpuContext) {
        self.game.exit(ctx);
    }
}

// ─── Publiczny builder ────────────────────────────────────────────────────────

/// Punkt wejścia silnika. Konfiguruje okno i startuje pętlę gry.
///
/// ```rust
/// IridiumApp::new(MyGame::default())
///     .title("Moja Gra")
///     .size(1280, 720)
///     .run();
/// ```
pub struct IridiumApp<G: Game> {
    game: G,
    window: WindowConfig,
    gpu: GpuContextConfig,
}

impl<G: Game> IridiumApp<G> {
    pub fn new(game: G) -> Self {
        Self {
            game,
            window: WindowConfig::default(),
            gpu: GpuContextConfig::default(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.window.title = title.into();
        self
    }

    pub fn size(mut self, w: u32, h: u32) -> Self {
        self.window.width = w;
        self.window.height = h;
        self
    }

    pub fn vsync(mut self, enabled: bool) -> Self {
        self.window.vsync = enabled;
        self
    }

    pub fn resizable(mut self, r: bool) -> Self {
        self.window.resizable = r;
        self
    }

    /// Startuje pętlę gry. Blokuje wątek do zamknięcia okna.
    pub fn run(self) -> GpuResult<()> {
        env_logger::init();
        let adapter = IridiumAdapter::new(self.game);
        gpucube::run(adapter, self.window, self.gpu)
    }
}

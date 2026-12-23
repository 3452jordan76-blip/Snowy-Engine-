use miniquad::*;
use std::path::PathBuf;
use ReyliEngine::input::{InputButton, InputDevice};

use ReyliEngine::core::{boot::prepare_active_mods, Engine};
use ReyliEngine::mods::ModManager;
use ReyliEngine::logging;
use ReyliEngine::perf::{append_line, PerfMonitor};
use ReyliEngine::ui::touch::{HitboxLayout, TouchKind, TouchTracker, Zone};
use ReyliEngine::platform::{engine_data_dir, storage_permission_granted};
use ReyliEngine::ui::diagnostic::Diagnostic;
use ReyliEngine::ui::intro::{IntroLoadState, IntroScreen};
use ReyliEngine::ui::screen::{Screen, ScreenManager};
use ReyliEngine::ui::title::{TitleLoadState, TitleScreen};

struct SnowyApp {
    graphics: Box<dyn RenderingBackend>,
    engine: Engine,

    intro: Option<IntroScreen>,
    title: Option<TitleScreen>,
    screens: ScreenManager,

    diagnostic: Option<Diagnostic>,
    diagnostic_message: Option<String>,

    music_path: Option<PathBuf>,
    music_started: bool,
    music_attempted: bool,
    music_failed: bool,
    music_fade_elapsed: f32,

    last_update: f64,
    intro_error_reported: bool,
    title_error_reported: bool,
    storage_initialized: bool,

    perf: PerfMonitor,
    perf_log_path: Option<PathBuf>,

    accept_touch: TouchTracker,
}

impl SnowyApp {
    fn new() -> Self {
        let mut engine = Engine::new();
        engine.initialize();

        let mut mod_manager = ModManager::new();

        let mut storage_error = None;

        let engine_root = match engine_data_dir() {
            Ok(root) => {
                println!("Carpeta de datos: {}", root.display());
                attach_log(&root);

                match prepare_active_mods(&root.to_string_lossy(), &mut mod_manager, &mut engine) {
                    Ok(mods) => {
                        println!("Mods preparados: {}", mods.len());
                        println!("Personajes: {}", engine.characters.count());
                    }
                    Err(error) => {
                        eprintln!("Error preparando mods: {error}");
                    }
                }

                Some(root)
            }
            Err(error) => {
                eprintln!("Error obteniendo carpeta de datos: {error}");
                storage_error = Some(error);
                None
            }
        };

        let music_path = engine_root
            .as_ref()
            .map(|root| root.join("Assets/PsychEngine/shared/music/freakyMenu.ogg"));

        engine.audio.set_music_fade_volume(0.0);

        let mut graphics = window::new_rendering_backend();
        let (width, height) = window::screen_size();

        let mut diagnostic_message =
            storage_error.map(|error| format!("ERROR DE ALMACENAMIENTO: {error}"));

        let intro = engine_root.as_ref().and_then(|root| {
            match IntroScreen::new(graphics.as_mut(), root, &mut engine.resources) {
                Ok(intro) => {
                    println!("Intro Screen iniciado");
                    Some(intro)
                }
                Err(error) => {
                    eprintln!("Error iniciando Intro Screen: {error}");
                    diagnostic_message = Some(format!("ERROR INICIANDO INTRO: {error}"));
                    None
                }
            }
        });

        let title = engine_root.as_ref().and_then(|root| {
            match TitleScreen::new(graphics.as_mut(), root, &mut engine.resources) {
                Ok(title) => {
                    println!("Title Screen iniciado");
                    Some(title)
                }
                Err(error) => {
                    eprintln!("Error iniciando Title Screen: {error}");
                    diagnostic_message = Some(format!("ERROR INICIANDO TITLE: {error}"));
                    None
                }
            }
        });

        let diagnostic = match Diagnostic::new(graphics.as_mut()) {
            Ok(diagnostic) => Some(diagnostic),
            Err(error) => {
                eprintln!("Error creando diagnóstico: {error}");
                None
            }
        };

        let mut app = Self {
            graphics,
            engine,
            intro,
            title,
            screens: ScreenManager::new(),
            diagnostic,
            diagnostic_message,
            music_path,
            music_started: false,
            music_attempted: false,
            music_failed: false,
            music_fade_elapsed: 0.0,
            last_update: date::now(),
            intro_error_reported: false,
            title_error_reported: false,
            storage_initialized: engine_root.is_some(),
            perf: PerfMonitor::new(5.0, 33.0),
            perf_log_path: engine_root
                .as_ref()
                .map(|root| root.join("Logs").join("perf.log")),
            accept_touch: TouchTracker::new(HitboxLayout::new(vec![Zone {
                left: f32::NEG_INFINITY,
                top: f32::NEG_INFINITY,
                right: f32::INFINITY,
                bottom: f32::INFINITY,
            }])),
        };

        if let Some(intro) = app.intro.as_mut() {
            if let Err(error) = intro.resize(app.graphics.as_mut(), width, height) {
                eprintln!("Error ajustando Intro: {error}");
                app.diagnostic_message = Some(format!("ERROR AJUSTANDO INTRO: {error}"));
            }
        }

        if let Some(title) = app.title.as_mut() {
            if let Err(error) = title.resize(app.graphics.as_mut(), width, height) {
                eprintln!("Error ajustando Title: {error}");
                app.diagnostic_message = Some(format!("ERROR AJUSTANDO TITLE: {error}"));
            }
        }

        app
    }

    fn initialize_storage(&mut self) {
        if self.storage_initialized {
            return;
        }

        let root = match engine_data_dir() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("Error inicializando almacenamiento: {error}");
                self.diagnostic_message = Some(format!("ERROR DE ALMACENAMIENTO: {error}"));
                return;
            }
        };

        println!("Carpeta de datos: {}", root.display());
        self.perf_log_path = Some(root.join("Logs").join("perf.log"));
        attach_log(&root);
        logging::info("boot", "almacenamiento disponible: inicializando mods");

        let mut mod_manager = ModManager::new();

        match prepare_active_mods(&root.to_string_lossy(), &mut mod_manager, &mut self.engine) {
            Ok(mods) => {
                println!("Mods preparados: {}", mods.len());
                println!("Personajes: {}", self.engine.characters.count());
            }
            Err(error) => {
                eprintln!("Error preparando mods: {error}");
            }
        }

        self.music_path = Some(root.join("Assets/PsychEngine/shared/music/freakyMenu.ogg"));

        let (width, height) = window::screen_size();

        match IntroScreen::new(self.graphics.as_mut(), &root, &mut self.engine.resources) {
            Ok(mut intro) => {
                println!("Intro Screen iniciado");
                if let Err(error) = intro.resize(self.graphics.as_mut(), width, height) {
                    eprintln!("Error ajustando Intro: {error}");
                }
                self.intro = Some(intro);
            }
            Err(error) => {
                eprintln!("Error iniciando Intro Screen: {error}");
                self.diagnostic_message = Some(format!("ERROR INICIANDO INTRO: {error}"));
            }
        }

        match TitleScreen::new(self.graphics.as_mut(), &root, &mut self.engine.resources) {
            Ok(mut title) => {
                println!("Title Screen iniciado");
                if let Err(error) = title.resize(self.graphics.as_mut(), width, height) {
                    eprintln!("Error ajustando Title: {error}");
                }
                self.title = Some(title);
            }
            Err(error) => {
                eprintln!("Error iniciando Title Screen: {error}");
                self.diagnostic_message = Some(format!("ERROR INICIANDO TITLE: {error}"));
            }
        }

        self.storage_initialized = true;
        if self.diagnostic_message.as_deref().is_some_and(|message| {
            message.starts_with("ERROR DE ALMACENAMIENTO")
                || message == "ERROR: NO SE PUDO OBTENER LA CARPETA DE DATOS"
        }) {
            self.diagnostic_message = None;
        }
    }
}

impl EventHandler for SnowyApp {
    fn window_restored_event(&mut self) {
        println!("Snowy Engine reanudado desde Android");
        if !self.storage_initialized {
            self.initialize_storage();
        }
    }

    fn update(&mut self) {
        if !self.storage_initialized {
            match storage_permission_granted() {
                Ok(true) => self.initialize_storage(),
                Ok(false) => {}
                Err(error) => {
                    if self.diagnostic_message.is_none() {
                        self.diagnostic_message = Some(format!("ERROR DE ALMACENAMIENTO: {error}"));
                    }
                }
            }
        }
        let now = date::now();

        if let Some(report) = self.perf.frame(now) {
            let line = format!("t={now:.0} {}", report.to_line());
            println!("[perf] {line}");
            if let Some(path) = self.perf_log_path.as_ref() {
                if let Err(error) = append_line(path, &line) {
                    eprintln!("No se pudo escribir perf.log: {error}");
                }
            }
        }

        let delta = (now - self.last_update) as f32;
        self.last_update = now;

        self.engine.graphics.update_frame_time(delta);
        self.engine.characters.update(delta);

        let (width, height) = window::screen_size();

        if let Some(intro) = self.intro.as_mut() {
            intro.update(
                self.graphics.as_mut(),
                &mut self.engine.resources,
                self.engine.audio.music_position_seconds(),
                width,
                height,
            );

            if !self.intro_error_reported {
                if let IntroLoadState::Failed(error) = intro.state() {
                    eprintln!("ERROR CARGANDO INTRO: {error}");
                    logging::error("update", &format!("ERROR CARGANDO INTRO: {error}"));
                    self.diagnostic_message = Some(format!("ERROR CARGANDO INTRO: {error}"));
                    self.intro_error_reported = true;
                }
            }

            if !self.music_attempted && matches!(intro.state(), IntroLoadState::Ready) {
                self.music_attempted = true;

                if let Some(path) = self.music_path.as_ref() {
                    if path.is_file() {
                        match self.engine.audio.play_music_file(path, true) {
                            Ok(()) => {
                                println!("Música de intro iniciada");
                                self.music_started = true;
                            }
                            Err(error) => {
                                eprintln!("Error reproduciendo música: {error}");
                                self.diagnostic_message = Some(format!("ERROR DE AUDIO: {error}"));
                                self.music_failed = true;
                            }
                        }
                    } else {
                        eprintln!("No se encontró la música: {}", path.display());
                        self.diagnostic_message = Some("NO SE ENCONTRÓ freakyMenu.ogg".to_string());
                        self.music_failed = true;
                    }
                } else {
                    eprintln!("No se pudo determinar la ruta de freakyMenu.ogg");
                    self.music_failed = true;
                }
            }
        }

        if self.music_started {
            self.music_fade_elapsed = (self.music_fade_elapsed + delta.max(0.0)).min(4.0);

            self.engine
                .audio
                .set_music_fade_volume(self.music_fade_elapsed / 4.0);
        }

        if let Some(title) = self.title.as_mut() {
            title.update(
                self.graphics.as_mut(),
                &mut self.engine.resources,
                delta,
                width,
                height,
            );

            if !self.title_error_reported {
                if let TitleLoadState::Failed(error) = title.state() {
                    eprintln!("ERROR CARGANDO TITLE SCREEN: {error}");
                    logging::error("update", &format!("ERROR CARGANDO TITLE SCREEN: {error}"));
                    self.diagnostic_message = Some(format!("ERROR CARGANDO TITLE: {error}"));
                    self.title_error_reported = true;
                }
            }
        }

        let intro_finished = self.intro.as_ref().is_none_or(|intro| {
            intro.is_finished() || matches!(intro.state(), IntroLoadState::Failed(_))
        });

        let title_ready = self
            .title
            .as_ref()
            .is_some_and(|title| matches!(title.state(), TitleLoadState::Ready));

        if self.screens.current() == Screen::Intro
            && (intro_finished || self.music_failed)
            && title_ready
        {
            println!("Intro terminada o fallida. Entrando al Title Screen.");
            self.screens.change(Screen::Title);
        }
        self.engine.input.update_frame();
    }

    fn draw(&mut self) {
        self.graphics
            .begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));

        let (screen_w, screen_h) = window::screen_size();

        let target = 16.0 / 9.0;
        let aspect = screen_w / screen_h;

        let (vp_w, vp_h) = if aspect > target {
            (screen_h * target, screen_h)
        } else {
            (screen_w, screen_w / target)
        };

        let vp_x = (screen_w - vp_w) * 0.5;
        let vp_y = (screen_h - vp_h) * 0.5;

        self.graphics
            .apply_viewport(vp_x as i32, vp_y as i32, vp_w as i32, vp_h as i32);

        match self.screens.current() {
            Screen::Intro => {
                if let Some(intro) = self.intro.as_mut() {
                    intro.draw(self.graphics.as_mut());
                }
            }
            Screen::Title => {
                if let Some(title) = self.title.as_mut() {
                    title.draw(self.graphics.as_mut());
                }
            }
            _ => {}
        }

        if let (Some(diagnostic), Some(message)) =
            (self.diagnostic.as_ref(), self.diagnostic_message.as_ref())
        {
            diagnostic.draw(self.graphics.as_mut(), screen_w, screen_h, message);
        }

        self.graphics.end_render_pass();
        self.graphics.commit_frame();
    }

    fn key_down_event(&mut self, keycode: KeyCode, _mods: KeyMods, repeat: bool) {
        if keycode == KeyCode::Enter && !repeat {
            self.engine
                .input
                .press_button(InputDevice::Keyboard, InputButton::Enter);
        }
    }

    fn key_up_event(&mut self, keycode: KeyCode, _mods: KeyMods) {
        if keycode == KeyCode::Enter {
            self.engine
                .input
                .release_button(InputDevice::Keyboard, InputButton::Enter);
        }
    }

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let kind = match phase {
            TouchPhase::Started => TouchKind::Started,
            TouchPhase::Moved => TouchKind::Moved,
            TouchPhase::Ended => TouchKind::Ended,
            TouchPhase::Cancelled => TouchKind::Cancelled,
        };

        // Aceptar se pulsa con el primer dedo y se suelta con el ultimo.
        for change in self.accept_touch.handle(kind, id, x, y) {
            if change.down {
                self.engine
                    .input
                    .press_button(InputDevice::Touch, InputButton::TouchAccept);
            } else {
                self.engine
                    .input
                    .release_button(InputDevice::Touch, InputButton::TouchAccept);
            }
        }
    }

    fn resize_event(&mut self, width: f32, height: f32) {
        if let Some(intro) = self.intro.as_mut() {
            if let Err(error) = intro.resize(self.graphics.as_mut(), width, height) {
                eprintln!("Error redimensionando Intro: {error}");
                self.diagnostic_message = Some(format!("ERROR REDIMENSIONANDO INTRO: {error}"));
            }
        }

        if let Some(title) = self.title.as_mut() {
            if let Err(error) = title.resize(self.graphics.as_mut(), width, height) {
                eprintln!("Error redimensionando Title: {error}");
                self.diagnostic_message = Some(format!("ERROR REDIMENSIONANDO TITLE: {error}"));
            }
        }
    }
}

fn attach_log(root: &std::path::Path) {
    match logging::attach_dir(&root.join("Logs")) {
        Ok(path) => logging::info("boot", &format!("registro en {}", path.display())),
        Err(error) => eprintln!("No se pudo abrir el registro: {error}"),
    }
}

fn main() {
    logging::install_panic_hook();
    logging::info("main", "Snowy Engine inicia");

    let config = conf::Conf {
        window_title: "Snowy Engine".to_string(),
        ..Default::default()
    };

    miniquad::start(config, || Box::new(SnowyApp::new()));
}

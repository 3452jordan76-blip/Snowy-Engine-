use miniquad::*;

struct SnowyApp {
    graphics: Box<dyn RenderingBackend>,
    frames: u64,
}

impl SnowyApp {
    fn new() -> Self {
        Self {
            graphics: window::new_rendering_backend(),
            frames: 0,
        }
    }
}

impl EventHandler for SnowyApp {
    fn update(&mut self) {
        self.frames += 1;
    }

    fn draw(&mut self) {
        self.graphics.begin_default_pass(
            PassAction::clear_color(0.035, 0.020, 0.075, 1.0)
        );

        self.graphics.end_render_pass();
        self.graphics.commit_frame();
    }
}

fn main() {
    let config = conf::Conf {
        window_title: "Snowy Engine".to_string(),
        ..Default::default()
    };

    miniquad::start(config, || Box::new(SnowyApp::new()));
}

use std::thread;
use std::time::{Duration, Instant};

use crate::core::{Engine, EngineState};

#[derive(Debug, Default)]
pub struct GameLoop {
    pub frame_count: u64,
    pub elapsed_time: f32,
    pub last_delta: f32,
    pub running: bool,
}

impl GameLoop {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, engine: &mut Engine, max_frames: u64) {
        if engine.state != EngineState::Running {
            println!("No se puede iniciar el Game Loop: motor detenido");
            return;
        }

        self.running = true;
        self.frame_count = 0;
        self.elapsed_time = 0.0;

        println!("\n--- GAME LOOP ---");

        let mut previous_time = Instant::now();
        let mut first_frame = true;

        while self.running && self.frame_count < max_frames {
            let frame_start = Instant::now();

            let target_fps = engine.graphics.config.target_fps.max(1);
            let target_time = Duration::from_secs_f64(
                1.0 / target_fps as f64
            );

            let delta = if first_frame {
                first_frame = false;
                target_time.as_secs_f32()
            } else {
                frame_start.duration_since(previous_time).as_secs_f32()
            };

            previous_time = frame_start;

            self.last_delta = delta;
            self.elapsed_time += delta;

            // 1. Actualizar controles.
            // 2. Actualizar tiempo gráfico.
            engine.graphics.update_frame_time(delta);
            engine.characters.update(delta);

            // 3. Actualizar gameplay.
            // 4. Actualizar audio.
            // 5. Renderizar.

            // Preparar los controles para el siguiente fotograma.
            engine.input.update_frame();

            self.frame_count += 1;

            // Mantener el límite de FPS configurado.
            let frame_elapsed = frame_start.elapsed();

            if frame_elapsed < target_time {
                thread::sleep(target_time - frame_elapsed);
            }
        }

        self.running = false;

        println!("Fotogramas procesados: {}", self.frame_count);
        println!("Tiempo transcurrido: {:.4} segundos", self.elapsed_time);
        println!("Ultimo delta: {:.6} segundos", self.last_delta);
        println!("FPS medidos: {:.2}", engine.graphics.current_fps);
        println!("Game Loop finalizado");
    }

    pub fn stop(&mut self) {
        self.running = false;
    }
}

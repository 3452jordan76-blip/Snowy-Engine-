//! Medición de rendimiento: frame time y memoria del proceso.
//!
//! Solo usa la biblioteca estándar y no altera el comportamiento del juego:
//! quien lo use decide cuándo llamar a `frame` y dónde guardar el informe.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

/// Máximo de frames que se guardan por ventana de medición.
/// Si se supera, los frames extra no entran en las estadísticas.
const FRAME_CAPACITY: usize = 16_384;

#[derive(Debug, Clone, PartialEq)]
pub struct PerfReport {
    pub frames: usize,
    pub avg_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub avg_fps: f64,
    /// Frames más lentos que el umbral de tirón.
    pub stutters: usize,
    /// Memoria residente del proceso en KB (solo Linux/Android).
    pub rss_kb: Option<u64>,
}

impl PerfReport {
    pub fn to_line(&self) -> String {
        let ram = match self.rss_kb {
            Some(kb) => format!("{:.1}MB", kb as f64 / 1024.0),
            None => "n/d".to_string(),
        };

        format!(
            "frames={} fps_prom={:.1} ms_prom={:.2} ms_p99={:.2} ms_max={:.2} tirones={} ram={}",
            self.frames, self.avg_fps, self.avg_ms, self.p99_ms, self.max_ms, self.stutters, ram
        )
    }
}

pub struct PerfMonitor {
    frame_times_ms: Vec<f32>,
    last_frame_at: Option<f64>,
    window_started_at: Option<f64>,
    report_interval: f64,
    stutter_threshold_ms: f32,
}

impl PerfMonitor {
    /// `report_interval_secs`: cada cuántos segundos se genera un informe (mínimo 1).
    /// `stutter_threshold_ms`: un frame más lento que esto cuenta como tirón.
    pub fn new(report_interval_secs: f64, stutter_threshold_ms: f32) -> Self {
        let interval = if report_interval_secs.is_finite() {
            report_interval_secs.max(1.0)
        } else {
            5.0
        };

        Self {
            frame_times_ms: Vec::with_capacity(FRAME_CAPACITY),
            last_frame_at: None,
            window_started_at: None,
            report_interval: interval,
            stutter_threshold_ms,
        }
    }

    /// Llamar una vez por frame con el tiempo actual en segundos.
    /// Devuelve un informe cuando termina la ventana de medición.
    pub fn frame(&mut self, now: f64) -> Option<PerfReport> {
        if !now.is_finite() {
            return None;
        }

        let window_start = *self.window_started_at.get_or_insert(now);

        if let Some(last) = self.last_frame_at {
            let dt_ms = ((now - last) * 1000.0) as f32;
            if dt_ms >= 0.0 && self.frame_times_ms.len() < FRAME_CAPACITY {
                self.frame_times_ms.push(dt_ms);
            }
        }
        self.last_frame_at = Some(now);

        if now - window_start >= self.report_interval {
            let report = self.build_report(process_rss_kb());
            self.frame_times_ms.clear();
            self.window_started_at = Some(now);
            return Some(report);
        }

        None
    }

    fn build_report(&self, rss_kb: Option<u64>) -> PerfReport {
        let frames = self.frame_times_ms.len();

        if frames == 0 {
            return PerfReport {
                frames: 0,
                avg_ms: 0.0,
                p99_ms: 0.0,
                max_ms: 0.0,
                avg_fps: 0.0,
                stutters: 0,
                rss_kb,
            };
        }

        let mut sorted = self.frame_times_ms.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));

        let sum: f64 = sorted.iter().map(|&v| f64::from(v)).sum();
        let avg_ms = sum / frames as f64;
        let p99_index = ((frames as f64 * 0.99).ceil() as usize)
            .saturating_sub(1)
            .min(frames - 1);
        let stutters = self
            .frame_times_ms
            .iter()
            .filter(|&&v| v > self.stutter_threshold_ms)
            .count();

        PerfReport {
            frames,
            avg_ms,
            p99_ms: f64::from(sorted[p99_index]),
            max_ms: f64::from(sorted[frames - 1]),
            avg_fps: if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 },
            stutters,
            rss_kb,
        }
    }
}

/// Extrae `VmRSS` (en KB) del texto de `/proc/self/status`.
pub fn parse_vm_rss_kb(status: &str) -> Option<u64> {
    status.lines().find_map(|line| {
        let rest = line.strip_prefix("VmRSS:")?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn process_rss_kb() -> Option<u64> {
    parse_vm_rss_kb(&fs::read_to_string("/proc/self/status").ok()?)
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub fn process_rss_kb() -> Option<u64> {
    None
}

/// Añade una línea al archivo, creando las carpetas que falten.
pub fn append_line(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(monitor: &mut PerfMonitor, deltas_ms: &[f64]) -> Vec<PerfReport> {
        let mut reports = Vec::new();
        let mut now = 0.0;
        if let Some(r) = monitor.frame(now) {
            reports.push(r);
        }
        for dt in deltas_ms {
            now += dt / 1000.0;
            if let Some(r) = monitor.frame(now) {
                reports.push(r);
            }
        }
        reports
    }

    #[test]
    fn lee_vmrss_del_estado_del_proceso() {
        let texto = "Name:\tsnowy\nVmPeak:\t  900000 kB\nVmRSS:\t  123456 kB\nThreads:\t8\n";
        assert_eq!(parse_vm_rss_kb(texto), Some(123456));
        assert_eq!(parse_vm_rss_kb("Name:\tsnowy\n"), None);
        assert_eq!(parse_vm_rss_kb("VmRSS:\tabc kB\n"), None);
    }

    #[test]
    fn genera_informe_al_terminar_la_ventana() {
        let mut monitor = PerfMonitor::new(1.0, 33.0);
        let reports = run(&mut monitor, &[16.0; 70]);

        assert_eq!(reports.len(), 1);
        let r = &reports[0];
        assert_eq!(r.frames, 63);
        assert!((r.avg_ms - 16.0).abs() < 0.1);
        assert_eq!(r.stutters, 0);
        assert!((r.avg_fps - 62.5).abs() < 0.5);
    }

    #[test]
    fn detecta_un_tiron() {
        let mut monitor = PerfMonitor::new(1.0, 33.0);
        let mut deltas = vec![16.0; 10];
        deltas.push(100.0);
        deltas.extend(vec![16.0; 60]);

        let reports = run(&mut monitor, &deltas);

        assert_eq!(reports.len(), 1);
        let r = &reports[0];
        assert_eq!(r.stutters, 1);
        assert!((r.max_ms - 100.0).abs() < 0.5);
        assert!(r.p99_ms > 90.0);
    }

    #[test]
    fn ignora_tiempos_no_validos_sin_fallar() {
        let mut monitor = PerfMonitor::new(1.0, 33.0);
        assert!(monitor.frame(f64::NAN).is_none());
        assert!(monitor.frame(f64::INFINITY).is_none());
        assert_eq!(monitor.build_report(None).frames, 0);
    }

    #[test]
    fn escribe_lineas_en_el_archivo() {
        let base = std::env::temp_dir().join(format!("snowy_perf_test_{}", std::process::id()));
        let file = base.join("Logs").join("perf.log");

        append_line(&file, "primera").unwrap();
        append_line(&file, "segunda").unwrap();

        let contenido = fs::read_to_string(&file).unwrap();
        assert_eq!(contenido.lines().collect::<Vec<_>>(), vec!["primera", "segunda"]);

        let _ = fs::remove_dir_all(&base);
    }
}

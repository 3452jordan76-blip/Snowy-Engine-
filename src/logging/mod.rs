//! Registro de eventos para saber qué falló y por qué, también en el teléfono.
//!
//! - Escribe en `Logs/snowy.log` y conserva las 2 sesiones anteriores
//!   (`snowy.1.log`, `snowy.2.log`), así un cierre inesperado no pierde su registro.
//! - Antes de tener carpeta (p. ej. sin permiso de almacenamiento) guarda los
//!   mensajes en memoria y los vuelca al archivo cuando se conecta.
//! - Limita el tamaño del archivo y captura los `panic` con su ubicación.
//!
//! Solo usa la biblioteca estándar.

use std::any::Any;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Tamaño máximo de un archivo de registro (1 MB).
pub const MAX_FILE_BYTES: u64 = 1_048_576;
/// Mensajes que se guardan en memoria mientras no hay archivo.
const MAX_PENDING_LINES: usize = 1000;
/// Cuántas sesiones se conservan (actual + anteriores).
const KEEP_FILES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    fn tag(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
        }
    }
}

struct Inner {
    max_level: Level,
    max_bytes: u64,
    file: Option<File>,
    path: Option<PathBuf>,
    written: u64,
    truncated: bool,
    pending: Vec<String>,
    dropped: usize,
}

impl Inner {
    fn write_line(&mut self, line: String) {
        if self.file.is_none() {
            if self.pending.len() < MAX_PENDING_LINES {
                self.pending.push(line);
            } else {
                self.dropped += 1;
            }
            return;
        }

        if self.truncated {
            return;
        }

        let bytes = line.len() as u64 + 1;
        if self.written + bytes > self.max_bytes {
            self.truncated = true;
            let note = format!("[registro truncado: limite de {} bytes]\n", self.max_bytes);
            if let Some(file) = self.file.as_mut() {
                let _ = file.write_all(note.as_bytes());
            }
            return;
        }

        if let Some(file) = self.file.as_mut() {
            if writeln!(file, "{line}").is_ok() {
                self.written += bytes;
            }
        }
    }
}

pub struct Logger {
    started: Instant,
    inner: Mutex<Inner>,
}

impl Logger {
    pub fn new(max_level: Level) -> Self {
        Self::with_max_bytes(max_level, MAX_FILE_BYTES)
    }

    pub fn with_max_bytes(max_level: Level, max_bytes: u64) -> Self {
        Self {
            started: Instant::now(),
            inner: Mutex::new(Inner {
                max_level,
                max_bytes,
                file: None,
                path: None,
                written: 0,
                truncated: false,
                pending: Vec::new(),
                dropped: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Si otro hilo falló con el candado tomado, seguimos usando el registro.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn log(&self, level: Level, target: &str, message: &str) {
        let elapsed = self.started.elapsed().as_secs_f64();
        let mut inner = self.lock();
        if level > inner.max_level {
            return;
        }
        inner.write_line(format_line(elapsed, level, target, message));
    }

    /// Conecta el archivo `dir/snowy.log`, rotando las sesiones anteriores, y
    /// vuelca lo guardado en memoria. Si ya hay archivo conectado no hace nada.
    pub fn attach_dir(&self, dir: &Path) -> io::Result<PathBuf> {
        if let Some(path) = self.lock().path.clone() {
            return Ok(path);
        }

        fs::create_dir_all(dir)?;
        rotate(dir)?;

        let path = dir.join(file_name(0));
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)?;

        let elapsed = self.started.elapsed().as_secs_f64();
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let mut inner = self.lock();
        inner.file = Some(file);
        inner.path = Some(path.clone());
        inner.written = 0;
        inner.truncated = false;

        let header = format!(
            "=== Snowy Engine {} | {} {} | unix={} | sesion iniciada hace {:.3}s ===",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            unix,
            elapsed
        );
        inner.write_line(header);

        let pending = std::mem::take(&mut inner.pending);
        for line in pending {
            inner.write_line(line);
        }
        if inner.dropped > 0 {
            let note = format!("[se descartaron {} mensajes previos por falta de espacio]", inner.dropped);
            inner.dropped = 0;
            inner.write_line(note);
        }

        Ok(path)
    }

    /// Fuerza la escritura a disco (útil justo antes de un cierre).
    pub fn sync(&self) {
        if let Some(file) = self.lock().file.as_mut() {
            let _ = file.sync_all();
        }
    }
}

fn file_name(index: usize) -> String {
    if index == 0 {
        "snowy.log".to_string()
    } else {
        format!("snowy.{index}.log")
    }
}

/// snowy.log -> snowy.1.log -> snowy.2.log (el más antiguo se borra).
fn rotate(dir: &Path) -> io::Result<()> {
    let oldest = dir.join(file_name(KEEP_FILES - 1));
    if oldest.exists() {
        fs::remove_file(&oldest)?;
    }
    for index in (0..KEEP_FILES - 1).rev() {
        let from = dir.join(file_name(index));
        if from.exists() {
            fs::rename(&from, dir.join(file_name(index + 1)))?;
        }
    }
    Ok(())
}

fn format_line(elapsed: f64, level: Level, target: &str, message: &str) -> String {
    format!("[{:>9.3}s] {} {}: {}", elapsed, level.tag(), target, message)
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "(sin mensaje)".to_string()
    }
}

// ---------------------------------------------------------------------------
// Registro global (el que usa la app)
// ---------------------------------------------------------------------------

static GLOBAL: OnceLock<Logger> = OnceLock::new();

fn global() -> &'static Logger {
    GLOBAL.get_or_init(|| {
        let level = if cfg!(debug_assertions) { Level::Debug } else { Level::Info };
        Logger::new(level)
    })
}

pub fn attach_dir(dir: &Path) -> io::Result<PathBuf> {
    global().attach_dir(dir)
}

pub fn log(level: Level, target: &str, message: &str) {
    eprintln!("[{}] {}: {}", level.tag().trim_end(), target, message);
    global().log(level, target, message);
}

pub fn error(target: &str, message: &str) {
    log(Level::Error, target, message);
}

pub fn warn(target: &str, message: &str) {
    log(Level::Warn, target, message);
}

pub fn info(target: &str, message: &str) {
    log(Level::Info, target, message);
}

pub fn debug(target: &str, message: &str) {
    log(Level::Debug, target, message);
}

/// Registra cada `panic` (mensaje, hilo y archivo:línea) antes de que la app se cierre.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "ubicacion desconocida".to_string());
        let message = panic_message(info.payload());
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("sin nombre");

        log(
            Level::Error,
            "panic",
            &format!("hilo '{name}' en {location}: {message}"),
        );
        global().sync();
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("snowy_log_test_{}_{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn formato_de_linea() {
        let line = format_line(12.3456, Level::Error, "boot", "algo fallo");
        assert!(line.starts_with("["));
        assert!(line.contains("12.346s"));
        assert!(line.contains("ERROR boot: algo fallo"));
    }

    #[test]
    fn guarda_en_memoria_hasta_tener_archivo() {
        let dir = temp_dir("memoria");
        let logger = Logger::new(Level::Debug);
        logger.log(Level::Info, "boot", "antes del archivo");

        let path = logger.attach_dir(&dir).unwrap();
        logger.log(Level::Info, "boot", "despues del archivo");

        let text = read(&path);
        assert!(text.starts_with("=== Snowy Engine"));
        let antes = text.find("antes del archivo").unwrap();
        let despues = text.find("despues del archivo").unwrap();
        assert!(antes < despues);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filtra_por_nivel() {
        let dir = temp_dir("nivel");
        let logger = Logger::new(Level::Warn);
        let path = logger.attach_dir(&dir).unwrap();
        logger.log(Level::Info, "t", "mensaje info");
        logger.log(Level::Warn, "t", "mensaje warn");
        logger.log(Level::Error, "t", "mensaje error");

        let text = read(&path);
        assert!(!text.contains("mensaje info"));
        assert!(text.contains("mensaje warn") && text.contains("mensaje error"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rota_conservando_tres_sesiones() {
        let dir = temp_dir("rotacion");
        for run in 1..=4 {
            let logger = Logger::new(Level::Info);
            logger.attach_dir(&dir).unwrap();
            logger.log(Level::Info, "t", &format!("sesion {run}"));
        }

        assert!(read(&dir.join("snowy.log")).contains("sesion 4"));
        assert!(read(&dir.join("snowy.1.log")).contains("sesion 3"));
        assert!(read(&dir.join("snowy.2.log")).contains("sesion 2"));
        assert!(!dir.join("snowy.3.log").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limita_el_tamano_del_archivo() {
        let dir = temp_dir("limite");
        let logger = Logger::with_max_bytes(Level::Info, 1000);
        let path = logger.attach_dir(&dir).unwrap();
        for i in 0..100 {
            logger.log(Level::Info, "t", &format!("linea numero {i:03} de relleno"));
        }
        logger.log(Level::Error, "t", "ULTIMO");

        let text = read(&path);
        assert!(text.contains("registro truncado"));
        assert!(!text.contains("ULTIMO"));
        assert!(fs::metadata(&path).unwrap().len() < 1000 + 200);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn descarta_lo_pendiente_si_se_llena_la_memoria() {
        let dir = temp_dir("pendiente");
        let logger = Logger::new(Level::Info);
        for i in 0..(MAX_PENDING_LINES + 5) {
            logger.log(Level::Info, "t", &format!("n{i}"));
        }
        let path = logger.attach_dir(&dir).unwrap();
        let text = read(&path);
        assert!(text.contains("se descartaron 5 mensajes"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn segunda_conexion_no_rota_otra_vez() {
        let dir = temp_dir("doble");
        let logger = Logger::new(Level::Info);
        let first = logger.attach_dir(&dir).unwrap();
        let second = logger.attach_dir(&dir).unwrap();
        assert_eq!(first, second);
        assert!(!dir.join("snowy.1.log").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lee_el_mensaje_de_un_panic() {
        let a: Box<dyn Any + Send> = Box::new("texto fijo");
        let b: Box<dyn Any + Send> = Box::new(String::from("texto dinamico"));
        let c: Box<dyn Any + Send> = Box::new(42_u32);
        assert_eq!(panic_message(a.as_ref()), "texto fijo");
        assert_eq!(panic_message(b.as_ref()), "texto dinamico");
        assert_eq!(panic_message(c.as_ref()), "(sin mensaje)");
    }
}

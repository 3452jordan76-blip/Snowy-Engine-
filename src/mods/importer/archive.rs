use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;

const MAX_ENTRIES: usize = 10_000;
const MAX_TOTAL_SIZE: u64 = 512 * 1024 * 1024;
const MAX_FILE_SIZE: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct ArchiveInfo {
    pub entries: Vec<ArchiveEntry>,
    pub total_size: u64,
}

pub struct ArchiveReader;

impl ArchiveReader {
    pub fn inspect(path: &Path) -> Result<ArchiveInfo, String> {
        let file = File::open(path).map_err(|e| format!("No se pudo abrir el archivo: {}", e))?;

        let mut archive = ZipArchive::new(file).map_err(|e| format!("ZIP invalido: {}", e))?;

        if archive.len() > MAX_ENTRIES {
            return Err("El ZIP contiene demasiados archivos".into());
        }

        let mut entries = Vec::new();
        let mut total_size = 0u64;
        let mut paths = HashSet::new();

        for index in 0..archive.len() {
            let entry = archive
                .by_index(index)
                .map_err(|e| format!("Error leyendo ZIP: {}", e))?;

            let enclosed_path = entry
                .enclosed_name()
                .ok_or("El ZIP contiene una ruta peligrosa")?;

            let safe_path = Self::validate_path(&enclosed_path)?;

            if !paths.insert(safe_path.clone()) {
                return Err("El ZIP contiene rutas duplicadas".into());
            }

            let size = entry.size();

            if size > MAX_FILE_SIZE {
                return Err("Un archivo supera el limite de 128 MB".into());
            }

            total_size = total_size
                .checked_add(size)
                .ok_or("Tamano del ZIP fuera de limite")?;

            if total_size > MAX_TOTAL_SIZE {
                return Err("El contenido supera 512 MB".into());
            }

            entries.push(ArchiveEntry {
                path: safe_path,
                size,
                is_dir: entry.is_dir(),
            });
        }

        Ok(ArchiveInfo {
            entries,
            total_size,
        })
    }

    pub fn extract_to(archive_path: &Path, destination: &Path) -> Result<usize, String> {
        if destination.exists() {
            return Err("La carpeta de destino ya existe".into());
        }

        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear la carpeta padre: {}", e))?;

        fs::create_dir(destination).map_err(|e| format!("No se pudo crear el destino: {}", e))?;

        let result = Self::extract_inner(archive_path, destination);

        if result.is_err() {
            let _ = fs::remove_dir_all(destination);
        }

        result
    }

    fn extract_inner(archive_path: &Path, destination: &Path) -> Result<usize, String> {
        let file =
            File::open(archive_path).map_err(|e| format!("No se pudo abrir el ZIP: {}", e))?;

        let mut archive = ZipArchive::new(file).map_err(|e| format!("ZIP invalido: {}", e))?;

        if archive.len() > MAX_ENTRIES {
            return Err("El ZIP contiene demasiados archivos".into());
        }

        let mut paths = HashSet::new();
        let mut total_size = 0u64;
        let mut extracted_files = 0usize;
        let mut buffer = [0u8; 8192];

        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|e| format!("Error leyendo ZIP: {}", e))?;

            if entry
                .unix_mode()
                .map(|mode| mode & 0o170000 == 0o120000)
                .unwrap_or(false)
            {
                return Err("El ZIP contiene enlaces simbolicos".into());
            }

            let enclosed_path = entry
                .enclosed_name()
                .ok_or("El ZIP contiene una ruta peligrosa")?;

            let safe_path = Self::validate_path(&enclosed_path)?;

            if !paths.insert(safe_path.clone()) {
                return Err("El ZIP contiene rutas duplicadas".into());
            }

            let output_path = destination.join(&safe_path);

            if entry.is_dir() {
                fs::create_dir_all(&output_path)
                    .map_err(|e| format!("Error creando carpeta: {}", e))?;
                continue;
            }

            let declared_size = entry.size();

            if declared_size > MAX_FILE_SIZE {
                return Err("Un archivo supera el limite de 128 MB".into());
            }

            let parent = output_path.parent().ok_or("Ruta de archivo invalida")?;

            fs::create_dir_all(parent).map_err(|e| format!("Error creando carpeta: {}", e))?;

            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output_path)
                .map_err(|e| format!("No se pudo crear archivo: {}", e))?;

            let mut file_size = 0u64;

            loop {
                let read = entry
                    .read(&mut buffer)
                    .map_err(|e| format!("Error extrayendo archivo: {}", e))?;

                if read == 0 {
                    break;
                }

                file_size = file_size
                    .checked_add(read as u64)
                    .ok_or("Tamano de archivo invalido")?;

                total_size = total_size
                    .checked_add(read as u64)
                    .ok_or("Tamano total invalido")?;

                if file_size > MAX_FILE_SIZE {
                    return Err("Un archivo supera el limite de 128 MB".into());
                }

                if total_size > MAX_TOTAL_SIZE {
                    return Err("La extraccion supera 512 MB".into());
                }

                output
                    .write_all(&buffer[..read])
                    .map_err(|e| format!("Error escribiendo archivo: {}", e))?;
            }

            if file_size != declared_size {
                return Err("El tamano extraido no coincide con el ZIP".into());
            }

            extracted_files += 1;
        }

        Ok(extracted_files)
    }

    fn validate_path(path: &Path) -> Result<PathBuf, String> {
        if path.as_os_str().is_empty()
            || !path
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err("El ZIP contiene una ruta peligrosa".into());
        }

        Ok(path.to_path_buf())
    }
}

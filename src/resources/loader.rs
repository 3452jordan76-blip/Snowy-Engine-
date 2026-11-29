use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use crate::resources::query::ResourceQuery;

pub struct LoadedResource {
    pub path: PathBuf,
    pub data: Result<Vec<u8>, String>,
}

pub struct AsyncResourceLoader {
    sender: Option<Sender<PathBuf>>,
    receiver: Receiver<LoadedResource>,
    worker: Option<JoinHandle<()>>,
    in_flight: HashSet<PathBuf>,
    total: usize,
    finished: usize,
    failed: usize,
}

impl AsyncResourceLoader {
    pub fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel::<PathBuf>();
        let (result_tx, result_rx) = mpsc::channel::<LoadedResource>();

        let worker = thread::spawn(move || {
            while let Ok(path) = request_rx.recv() {
                let data = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()));

                if result_tx.send(LoadedResource { path, data }).is_err() {
                    break;
                }
            }
        });

        Self {
            sender: Some(request_tx),
            receiver: result_rx,
            worker: Some(worker),
            in_flight: HashSet::new(),
            total: 0,
            finished: 0,
            failed: 0,
        }
    }

    pub fn is_in_flight(&self, path: &std::path::Path) -> bool {
        self.in_flight.contains(path)
    }

    pub fn request(&mut self, query: &ResourceQuery) -> Result<usize, String> {
        let mut submitted = 0;

        for path in query.paths() {
            if self.in_flight.contains(path) {
                continue;
            }

            let sender = self.sender.as_ref().ok_or("El cargador ya está cerrado")?;

            sender
                .send(path.clone())
                .map_err(|error| error.to_string())?;

            self.in_flight.insert(path.clone());
            self.total += 1;
            submitted += 1;
        }

        Ok(submitted)
    }

    pub fn poll(&mut self) -> Vec<LoadedResource> {
        let mut results = Vec::new();

        loop {
            match self.receiver.try_recv() {
                Ok(result) => {
                    self.in_flight.remove(&result.path);
                    self.finished += 1;

                    if result.data.is_err() {
                        self.failed += 1;
                    }

                    results.push(result);
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }

        results
    }

    pub fn progress(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }

        self.finished as f32 / self.total as f32
    }

    pub fn pending(&self) -> usize {
        self.total.saturating_sub(self.finished)
    }

    pub fn failed(&self) -> usize {
        self.failed
    }

    pub fn is_finished(&self) -> bool {
        self.total > 0 && self.finished == self.total
    }
}

impl Default for AsyncResourceLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AsyncResourceLoader {
    fn drop(&mut self) {
        self.sender.take();

        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn carga_archivos_en_segundo_plano_y_detecta_errores() {
        let root = std::env::temp_dir().join(format!("snowy-loader-test-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let valid_path = root.join("existing.txt");
        let missing_path = root.join("missing.txt");

        fs::write(&valid_path, b"Snowy Engine").unwrap();

        let mut query = ResourceQuery::new();
        query.add(&valid_path);
        query.add(&missing_path);

        let mut loader = AsyncResourceLoader::new();

        assert_eq!(loader.request(&query).unwrap(), 2);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut results = Vec::new();

        while loader.pending() > 0 && Instant::now() < deadline {
            results.extend(loader.poll());
            thread::yield_now();
        }

        results.extend(loader.poll());

        assert_eq!(results.len(), 2);
        assert!(loader.is_finished());
        assert_eq!(loader.failed(), 1);
        assert!((loader.progress() - 1.0).abs() < f32::EPSILON);

        let loaded = results
            .iter()
            .find(|result| result.path == valid_path)
            .unwrap();

        assert_eq!(loaded.data.as_ref().unwrap(), b"Snowy Engine");

        let missing = results
            .iter()
            .find(|result| result.path == missing_path)
            .unwrap();

        assert!(missing.data.is_err());

        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::resources::manager::ResourceManager;
    use std::time::{Duration, Instant};

    #[test]
    fn carga_asincrona_se_integra_con_resource_manager() {
        let root = std::env::temp_dir().join(format!("snowy-cache-test-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let path = root.join("resource.txt");
        fs::write(&path, b"Snowy Engine Resource").unwrap();

        let mut manager = ResourceManager::new(1024);
        manager.register(path.clone());

        let mut query = ResourceQuery::new();
        query.add(&path);

        let mut loader = AsyncResourceLoader::new();
        assert_eq!(loader.request(&query).unwrap(), 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut loaded = Vec::new();

        while loaded.is_empty() && Instant::now() < deadline {
            loaded.extend(loader.poll());
            thread::yield_now();
        }

        assert_eq!(loaded.len(), 1);

        manager.accept_loaded(loaded.remove(0)).unwrap();

        assert!(manager.is_loaded(&path));
        assert_eq!(manager.memory_used(), b"Snowy Engine Resource".len());

        manager.acquire(&path).unwrap();

        assert_eq!(manager.get(&path).unwrap(), b"Snowy Engine Resource");

        manager.release(&path).unwrap();

        fs::remove_dir_all(root).unwrap();
    }
}

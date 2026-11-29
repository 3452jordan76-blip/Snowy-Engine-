use std::{collections::HashSet, path::PathBuf};

use crate::resources::{
    ResourceCatalog, handoff::AssetHandoff, loader::AsyncResourceLoader, manager::ResourceManager,
    query::ResourceQuery, scope::ResourceScope,
};

pub struct ResourcePipeline {
    loader: AsyncResourceLoader,
    cancelled: HashSet<PathBuf>,
    reserved: HashSet<PathBuf>,
}

impl ResourcePipeline {
    pub fn new() -> Self {
        Self {
            loader: AsyncResourceLoader::new(),
            cancelled: HashSet::new(),
            reserved: HashSet::new(),
        }
    }

    pub fn request(
        &mut self,
        query: &ResourceQuery,
        catalog: &ResourceCatalog,
        manager: &mut ResourceManager,
    ) -> Result<usize, String> {
        query.validate(catalog).map_err(|missing| {
            format!(
                "Recursos no encontrados: {}",
                missing
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;

        let mut pending = ResourceQuery::new();

        for path in query.paths() {
            manager.register(path.clone());

            if manager.is_loaded(path) {
                continue;
            }

            if self.loader.is_in_flight(path) {
                if self.cancelled.remove(path) {
                    manager.reserve(path)?;
                    self.reserved.insert(path.clone());
                }
                continue;
            }

            manager.reserve(path)?;
            self.reserved.insert(path.clone());
            pending.add(path);
        }

        match self.loader.request(&pending) {
            Ok(submitted) => Ok(submitted),
            Err(error) => {
                for path in pending.paths() {
                    if !self.loader.is_in_flight(path) && self.reserved.remove(path) {
                        let _ = manager.unreserve(path);
                    }
                }

                Err(error)
            }
        }
    }

    pub fn cancel(
        &mut self,
        path: &std::path::Path,
        manager: &mut ResourceManager,
    ) -> Result<bool, String> {
        if !self.reserved.contains(path) {
            return Ok(false);
        }

        manager.unreserve(path)?;
        self.reserved.remove(path);

        if self.loader.is_in_flight(path) {
            self.cancelled.insert(path.to_path_buf());
        }

        Ok(true)
    }

    pub fn cancel_all(&mut self, manager: &mut ResourceManager) -> Result<usize, String> {
        let paths: Vec<PathBuf> = self.reserved.iter().cloned().collect();
        let mut released = 0;

        for path in paths {
            manager.unreserve(&path)?;
            self.reserved.remove(&path);

            if self.loader.is_in_flight(&path) {
                self.cancelled.insert(path);
            }

            released += 1;
        }

        Ok(released)
    }

    pub fn update(&mut self, manager: &mut ResourceManager) -> Vec<(PathBuf, Result<(), String>)> {
        self.loader
            .poll()
            .into_iter()
            .map(|loaded| {
                let path = loaded.path.clone();

                if self.cancelled.remove(&path) {
                    return (path, Err("Carga cancelada".into()));
                }

                let result = manager.accept_loaded(loaded);

                if result.is_err() {
                    if self.reserved.remove(&path) {
                        let _ = manager.unreserve(&path);
                    }
                }

                (path, result)
            })
            .collect()
    }

    pub fn transition(
        &mut self,
        handoff: &mut AssetHandoff,
        next: &ResourceScope,
        manager: &mut ResourceManager,
    ) -> Result<(), String> {
        handoff.transition(next, manager)?;

        for path in next.paths() {
            self.reserved.remove(path);
        }

        Ok(())
    }

    pub fn progress(&self) -> f32 {
        self.loader.progress()
    }

    pub fn pending(&self) -> usize {
        self.loader.pending()
    }

    pub fn failed(&self) -> usize {
        self.loader.failed()
    }
}

impl Default for ResourcePipeline {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{ResourceEntry, ResourceType};
    use std::fs;
    use std::thread;
    use std::time::{Duration, Instant};

    #[test]
    fn pipeline_completa_la_carga_de_un_recurso() {
        let root = std::env::temp_dir().join(format!("snowy-pipeline-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let path = root.join("logo.png");
        fs::write(&path, b"Snowy Pipeline Test").unwrap();

        let mut catalog = ResourceCatalog::new();
        catalog.resources.push(ResourceEntry {
            category: "images".into(),
            path: path.clone(),
            extension: "png".into(),
            resource_type: ResourceType::Image,
        });

        let mut query = ResourceQuery::new();
        query.add(&path);

        let mut manager = ResourceManager::new(1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            let results = pipeline.update(&mut manager);

            for (_, result) in results {
                result.unwrap();
                completed = true;
            }

            thread::yield_now();
        }

        assert!(completed);
        assert_eq!(pipeline.failed(), 0);
        assert!(manager.is_loaded(&path));

        manager.acquire(&path).unwrap();
        assert_eq!(manager.get(&path).unwrap(), b"Snowy Pipeline Test");
        manager.release(&path).unwrap();

        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod reservation_integration_tests {
    use super::*;
    use crate::resources::{
        ResourceEntry, ResourceType, handoff::AssetHandoff, scope::ResourceScope,
    };
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    #[test]
    fn pipeline_handoff_completa_ciclo_de_reserva() {
        let root = std::env::temp_dir().join(format!("snowy-full-cycle-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let path = root.join("menu.png");
        fs::write(&path, b"Snowy Full Cycle").unwrap();

        let mut catalog = ResourceCatalog::new();
        catalog.resources.push(ResourceEntry {
            category: "images".into(),
            path: path.clone(),
            extension: "png".into(),
            resource_type: ResourceType::Image,
        });

        let mut query = ResourceQuery::new();
        query.add(&path);

        let mut manager = ResourceManager::new(1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);
        assert_eq!(manager.reservations(&path), Some(1));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            for (_, result) in pipeline.update(&mut manager) {
                result.unwrap();
                completed = true;
            }
            thread::yield_now();
        }

        assert!(completed);
        assert_eq!(manager.reservations(&path), Some(1));
        assert_eq!(manager.references(&path), Some(0));

        let mut handoff = AssetHandoff::new();
        let mut screen = ResourceScope::new();
        screen.add(&path);

        pipeline
            .transition(&mut handoff, &screen, &mut manager)
            .unwrap();

        assert_eq!(manager.reservations(&path), Some(0));
        assert_eq!(manager.references(&path), Some(1));

        assert_eq!(pipeline.cancel_all(&mut manager).unwrap(), 0);
        assert_eq!(manager.references(&path), Some(1));

        pipeline
            .transition(&mut handoff, &ResourceScope::new(), &mut manager)
            .unwrap();

        assert_eq!(manager.references(&path), Some(0));

        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod duplicate_request_tests {
    use super::*;
    use crate::resources::{ResourceEntry, ResourceType};
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    #[test]
    fn solicitudes_duplicadas_no_crean_reservas_extra() {
        let root = std::env::temp_dir().join(format!("snowy-duplicate-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let path = root.join("menu.png");
        fs::write(&path, vec![7u8; 1024 * 1024]).unwrap();

        let mut catalog = ResourceCatalog::new();
        catalog.resources.push(ResourceEntry {
            category: "images".into(),
            path: path.clone(),
            extension: "png".into(),
            resource_type: ResourceType::Image,
        });

        let mut query = ResourceQuery::new();
        query.add(&path);

        let mut manager = ResourceManager::new(2 * 1024 * 1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);
        assert_eq!(manager.reservations(&path), Some(1));

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 0);
        assert_eq!(manager.reservations(&path), Some(1));
        assert_eq!(pipeline.pending(), 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            for (_, result) in pipeline.update(&mut manager) {
                result.unwrap();
                completed = true;
            }
            thread::yield_now();
        }

        assert!(completed);
        assert_eq!(manager.reservations(&path), Some(1));
        assert_eq!(pipeline.pending(), 0);

        manager.unreserve(&path).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod failed_reservation_tests {
    use super::*;
    use crate::resources::{ResourceEntry, ResourceType};
    use std::{
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn libera_reserva_si_falla_la_lectura() {
        let root =
            std::env::temp_dir().join(format!("snowy-failed-reservation-{}", std::process::id()));

        std::fs::create_dir_all(&root).unwrap();

        let path = root.join("missing.png");

        let mut catalog = ResourceCatalog::new();
        catalog.resources.push(ResourceEntry {
            category: "images".into(),
            path: path.clone(),
            extension: "png".into(),
            resource_type: ResourceType::Image,
        });

        let mut query = ResourceQuery::new();
        query.add(&path);

        let mut manager = ResourceManager::new(1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);
        assert_eq!(manager.reservations(&path), Some(1));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut failed = false;

        while !failed && Instant::now() < deadline {
            for (_, result) in pipeline.update(&mut manager) {
                assert!(result.is_err());
                failed = true;
            }
            thread::yield_now();
        }

        assert!(failed);
        assert_eq!(manager.reservations(&path), Some(0));
        assert!(!manager.is_loaded(&path));
        assert_eq!(pipeline.failed(), 1);

        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod cancellation_tests {
    use super::*;
    use crate::resources::{ResourceEntry, ResourceType};
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    fn setup(root: &std::path::Path) -> (ResourceCatalog, ResourceQuery, PathBuf) {
        fs::create_dir_all(root).unwrap();

        let path = root.join("cancel-test.bin");
        fs::write(&path, vec![9u8; 1024 * 1024]).unwrap();

        let mut catalog = ResourceCatalog::new();
        catalog.resources.push(ResourceEntry {
            category: "data".into(),
            path: path.clone(),
            extension: "bin".into(),
            resource_type: ResourceType::Data,
        });

        let mut query = ResourceQuery::new();
        query.add(&path);

        (catalog, query, path)
    }

    #[test]
    fn cancela_carga_y_descarta_su_resultado() {
        let root = std::env::temp_dir().join(format!("snowy-cancel-{}", std::process::id()));

        let (catalog, query, path) = setup(&root);
        let mut manager = ResourceManager::new(2 * 1024 * 1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);
        assert_eq!(manager.reservations(&path), Some(1));

        assert!(pipeline.cancel(&path, &mut manager).unwrap());
        assert_eq!(manager.reservations(&path), Some(0));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            for (result_path, result) in pipeline.update(&mut manager) {
                assert_eq!(result_path, path);
                assert!(result.is_err());
                completed = true;
            }
            thread::yield_now();
        }

        assert!(completed);
        assert!(!manager.is_loaded(&path));
        assert_eq!(manager.reservations(&path), Some(0));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nueva_solicitud_recupera_una_carga_cancelada() {
        let root = std::env::temp_dir().join(format!("snowy-retry-cancel-{}", std::process::id()));

        let (catalog, query, path) = setup(&root);
        let mut manager = ResourceManager::new(2 * 1024 * 1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);
        assert!(pipeline.cancel(&path, &mut manager).unwrap());

        assert_eq!(manager.reservations(&path), Some(0));

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 0);
        assert_eq!(manager.reservations(&path), Some(1));

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            for (_, result) in pipeline.update(&mut manager) {
                result.unwrap();
                completed = true;
            }
            thread::yield_now();
        }

        assert!(completed);
        assert!(manager.is_loaded(&path));
        assert_eq!(manager.reservations(&path), Some(1));

        manager.unreserve(&path).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;
    use crate::resources::{ResourceEntry, ResourceType};
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    fn setup(
        root: &std::path::Path,
        names: &[&str],
    ) -> (ResourceCatalog, ResourceQuery, Vec<PathBuf>) {
        fs::create_dir_all(root).unwrap();

        let mut catalog = ResourceCatalog::new();
        let mut query = ResourceQuery::new();
        let mut paths = Vec::new();

        for name in names {
            let path = root.join(name);
            fs::write(&path, vec![5u8; 1024 * 1024]).unwrap();

            catalog.resources.push(ResourceEntry {
                category: "data".into(),
                path: path.clone(),
                extension: "bin".into(),
                resource_type: ResourceType::Data,
            });

            query.add(&path);
            paths.push(path);
        }

        (catalog, query, paths)
    }

    #[test]
    fn cancela_recurso_cargado_que_aun_esta_reservado() {
        let root = std::env::temp_dir().join(format!("snowy-loaded-cancel-{}", std::process::id()));

        let (catalog, query, paths) = setup(&root, &["loaded.bin"]);
        let path = &paths[0];

        let mut manager = ResourceManager::new(2 * 1024 * 1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 1);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = false;

        while !completed && Instant::now() < deadline {
            for (_, result) in pipeline.update(&mut manager) {
                result.unwrap();
                completed = true;
            }
            thread::yield_now();
        }

        assert!(completed);
        assert!(manager.is_loaded(path));
        assert_eq!(manager.reservations(path), Some(1));

        assert!(pipeline.cancel(path, &mut manager).unwrap());
        assert_eq!(manager.reservations(path), Some(0));
        assert!(manager.is_loaded(path));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancel_all_libera_todas_las_reservas_pendientes() {
        let root = std::env::temp_dir().join(format!("snowy-cancel-all-{}", std::process::id()));

        let (catalog, query, paths) = setup(&root, &["first.bin", "second.bin"]);

        let mut manager = ResourceManager::new(3 * 1024 * 1024);
        let mut pipeline = ResourcePipeline::new();

        assert_eq!(pipeline.request(&query, &catalog, &mut manager).unwrap(), 2);

        for path in &paths {
            assert_eq!(manager.reservations(path), Some(1));
        }

        assert_eq!(pipeline.cancel_all(&mut manager).unwrap(), 2);

        for path in &paths {
            assert_eq!(manager.reservations(path), Some(0));
        }

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut completed = 0;

        while completed < 2 && Instant::now() < deadline {
            for (path, result) in pipeline.update(&mut manager) {
                assert!(paths.contains(&path));
                assert!(result.is_err());
                completed += 1;
            }
            thread::yield_now();
        }

        assert_eq!(completed, 2);

        for path in &paths {
            assert!(!manager.is_loaded(path));
            assert_eq!(manager.reservations(path), Some(0));
        }

        fs::remove_dir_all(root).unwrap();
    }
}

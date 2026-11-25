use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

struct CachedResource {
    data: Option<Vec<u8>>,
    references: usize,
    last_used: u64,
}

pub struct ResourceManager {
    resources: HashMap<PathBuf, CachedResource>,
    memory_limit: usize,
    memory_used: usize,
    clock: u64,
}

impl ResourceManager {
    pub fn new(memory_limit_bytes: usize) -> Self {
        Self {
            resources: HashMap::new(),
            memory_limit: memory_limit_bytes,
            memory_used: 0,
            clock: 0,
        }
    }

    pub fn register(&mut self, path: PathBuf) {
        self.resources.entry(path).or_insert(CachedResource {
            data: None,
            references: 0,
            last_used: 0,
        });
    }

    pub fn acquire(&mut self, path: &Path) -> Result<(), String> {
        if !self.resources.contains_key(path) {
            return Err("Recurso no registrado".into());
        }

        let needs_load = self.resources.get(path).unwrap().data.is_none();

        if needs_load {
            let data = fs::read(path).map_err(|e| e.to_string())?;
            let required = data.len();

            if required > self.memory_limit {
                return Err("El recurso supera el limite de memoria".into());
            }

            self.make_room(required, path)?;
            self.memory_used += required;
            self.resources.get_mut(path).unwrap().data = Some(data);
        }

        self.clock += 1;
        let resource = self.resources.get_mut(path).unwrap();
        resource.references += 1;
        resource.last_used = self.clock;

        Ok(())
    }

    pub fn get(&self, path: &Path) -> Option<&[u8]> {
        self.resources.get(path)?.data.as_deref()
    }

    pub fn load_png(
        &mut self,
        path: &Path,
    ) -> Result<crate::graphics::image::ImageData, String> {
        if !self.resources.contains_key(path) {
            self.register(path.to_path_buf());
        }

        self.acquire(path)?;

        let result = match self.get(path) {
            Some(data) => {
                crate::graphics::image::ImageData::from_bytes(data)
            }
            None => Err("No se pudieron obtener los datos de la imagen".into()),
        };

        self.release(path)?;
        result
    }

    pub fn release(&mut self, path: &Path) -> Result<(), String> {
        let resource = self.resources.get_mut(path)
            .ok_or("Recurso no registrado")?;

        if resource.references == 0 {
            return Err("El recurso ya estaba liberado".into());
        }

        resource.references -= 1;
        Ok(())
    }

    pub fn memory_size(&self, path: &Path) -> Option<usize> {
        self.resources.get(path)?.data.as_ref().map(Vec::len)
    }

    pub fn references(&self, path: &Path) -> Option<usize> {
        Some(self.resources.get(path)?.references)
    }

    pub fn is_loaded(&self, path: &Path) -> bool {
        self.resources.get(path)
            .is_some_and(|resource| resource.data.is_some())
    }

    fn make_room(
        &mut self,
        required: usize,
        protected: &Path,
    ) -> Result<(), String> {
        while self.memory_used + required > self.memory_limit {
            let candidate = self.resources.iter()
                .filter(|(path, resource)| {
                    path.as_path() != protected
                        && resource.references == 0
                        && resource.data.is_some()
                })
                .min_by_key(|(_, resource)| resource.last_used)
                .map(|(path, _)| path.clone());

            let Some(path) = candidate else {
                return Err("No hay memoria disponible para cargar el recurso".into());
            };

            let resource = self.resources.get_mut(&path).unwrap();

            if let Some(data) = resource.data.take() {
                self.memory_used -= data.len();
            }
        }

        Ok(())
    }

    pub fn memory_used(&self) -> usize {
        self.memory_used
    }

    pub fn memory_limit(&self) -> usize {
        self.memory_limit
    }

    pub fn registered_count(&self) -> usize {
        self.resources.len()
    }
}

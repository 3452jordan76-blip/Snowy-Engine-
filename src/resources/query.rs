use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ResourceQuery {
    paths: Vec<PathBuf>,
}

impl ResourceQuery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref().to_path_buf();

        if self.paths.contains(&path) {
            return false;
        }

        self.paths.push(path);
        true
    }

    pub fn add_many<I, P>(&mut self, paths: I)
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        for path in paths {
            self.add(path);
        }
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|item| item == path)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evita_recursos_duplicados() {
        let mut query = ResourceQuery::new();

        assert!(query.add("images/logo.png"));
        assert!(!query.add("images/logo.png"));

        assert_eq!(query.len(), 1);
    }

    #[test]
    fn registra_varios_recursos() {
        let mut query = ResourceQuery::new();

        query.add_many(["images/logo.png", "images/background.png"]);

        assert_eq!(query.len(), 2);
        assert!(query.contains(Path::new("images/logo.png")));
    }
}

impl ResourceQuery {
    pub fn validate(
        &self,
        catalog: &crate::resources::ResourceCatalog,
    ) -> Result<(), Vec<PathBuf>> {
        let missing: Vec<PathBuf> = self
            .paths
            .iter()
            .filter(|requested| {
                !catalog
                    .resources
                    .iter()
                    .any(|entry| entry.path == **requested)
            })
            .cloned()
            .collect();

        if missing.is_empty() {
            Ok(())
        } else {
            Err(missing)
        }
    }
}

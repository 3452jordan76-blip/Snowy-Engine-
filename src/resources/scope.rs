use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ResourceScope {
    paths: HashSet<PathBuf>,
}

impl ResourceScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, path: impl AsRef<Path>) -> bool {
        self.paths.insert(path.as_ref().to_path_buf())
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }

    pub fn paths(&self) -> &HashSet<PathBuf> {
        &self.paths
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evita_recursos_duplicados() {
        let mut scope = ResourceScope::new();

        assert!(scope.add("Assets/FNF/logo.png"));
        assert!(!scope.add("Assets/FNF/logo.png"));
        assert_eq!(scope.len(), 1);
    }
}

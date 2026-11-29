use std::collections::HashSet;
use std::path::PathBuf;

use crate::resources::{manager::ResourceManager, scope::ResourceScope};

#[derive(Debug, Default)]
pub struct AssetHandoff {
    current: HashSet<PathBuf>,
}

impl AssetHandoff {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn transition(
        &mut self,
        next: &ResourceScope,
        manager: &mut ResourceManager,
    ) -> Result<(), String> {
        let added: Vec<PathBuf> = next.paths().difference(&self.current).cloned().collect();

        let removed: Vec<PathBuf> = self.current.difference(next.paths()).cloned().collect();

        for path in &added {
            if !manager.is_loaded(path) {
                return Err(format!("Recurso todavía no cargado: {}", path.display()));
            }
        }

        for path in &removed {
            if manager.references(path).unwrap_or(0) == 0 {
                return Err(format!(
                    "El recurso no tiene referencias activas: {}",
                    path.display()
                ));
            }
        }

        let mut acquired: Vec<(PathBuf, bool)> = Vec::new();

        for path in &added {
            let reserved = manager.reservations(path).unwrap_or(0) > 0;

            let result = if reserved {
                manager.promote_reservation(path)
            } else {
                manager.acquire(path)
            };

            if let Err(error) = result {
                for (acquired_path, was_reserved) in acquired.iter().rev() {
                    let _ = manager.release(acquired_path);

                    if *was_reserved {
                        let _ = manager.reserve(acquired_path);
                    }
                }

                return Err(error);
            }

            acquired.push((path.clone(), reserved));
        }

        for path in &removed {
            manager.release(path)?;
        }

        self.current = next.paths().clone();

        Ok(())
    }

    pub fn current_count(&self) -> usize {
        self.current.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::manager::ResourceManager;
    use std::fs;

    #[test]
    fn conserva_recursos_compartidos_y_libera_los_anteriores() {
        let root = std::env::temp_dir().join(format!("snowy-handoff-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let logo = root.join("logo.png");
        let menu = root.join("menu.png");
        let gameplay = root.join("gameplay.png");

        fs::write(&logo, b"logo").unwrap();
        fs::write(&menu, b"menu").unwrap();
        fs::write(&gameplay, b"gameplay").unwrap();

        let mut manager = ResourceManager::new(1024);

        for path in [&logo, &menu, &gameplay] {
            manager.register(path.to_path_buf());
            manager.acquire(path).unwrap();
        }

        let mut handoff = AssetHandoff::new();

        let mut first = ResourceScope::new();
        first.add(&logo);
        first.add(&menu);

        handoff.transition(&first, &mut manager).unwrap();

        let mut second = ResourceScope::new();
        second.add(&logo);
        second.add(&gameplay);

        handoff.transition(&second, &mut manager).unwrap();

        assert_eq!(manager.references(&logo), Some(2));
        assert_eq!(manager.references(&menu), Some(1));
        assert_eq!(manager.references(&gameplay), Some(2));
        assert_eq!(handoff.current_count(), 2);

        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod handoff_reservation_tests {
    use super::*;
    use std::fs;

    #[test]
    fn handoff_promueve_reserva_a_referencia() {
        let root =
            std::env::temp_dir().join(format!("snowy-handoff-reservation-{}", std::process::id()));

        fs::create_dir_all(&root).unwrap();

        let path = root.join("menu.png");
        fs::write(&path, b"menu").unwrap();

        let mut manager = ResourceManager::new(1024);
        manager.register(path.clone());

        manager.reserve(&path).unwrap();
        manager.acquire(&path).unwrap();
        manager.release(&path).unwrap();

        let mut handoff = AssetHandoff::new();
        let mut scope = ResourceScope::new();
        scope.add(&path);

        handoff.transition(&scope, &mut manager).unwrap();

        assert_eq!(manager.reservations(&path), Some(0));
        assert_eq!(manager.references(&path), Some(1));

        let empty = ResourceScope::new();
        handoff.transition(&empty, &mut manager).unwrap();

        assert_eq!(manager.references(&path), Some(0));

        fs::remove_dir_all(root).unwrap();
    }
}

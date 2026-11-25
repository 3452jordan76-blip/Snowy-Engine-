
use std::path::PathBuf;

use crate::resources::ResourceEntry;
use crate::resources::ResourceCatalog;

#[derive(Debug, Clone)]
pub struct VSliceMod {
    pub id: String,
    pub path: PathBuf,
}

impl VSliceMod {
    pub fn new(id: String, path: PathBuf) -> Self {
        Self { id, path }
    }

    pub fn format_name(&self) -> &str {
        "V-Slice"
    }

    pub fn discover_resources(
        &self,
    ) -> Result<Vec<ResourceEntry>, Box<dyn std::error::Error>> {
        ResourceCatalog::scan_path(&self.path)
    }
}

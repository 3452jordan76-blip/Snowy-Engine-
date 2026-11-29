use std::path::PathBuf;

use crate::resources::ResourceCatalog;
use crate::resources::ResourceEntry;

#[derive(Debug, Clone)]
pub struct SnowyMod {
    pub id: String,
    pub path: PathBuf,
}

impl SnowyMod {
    pub fn new(id: String, path: PathBuf) -> Self {
        Self { id, path }
    }

    pub fn format_name(&self) -> &str {
        "Snowy Engine"
    }

    pub fn discover_resources(
        &self,
    ) -> Result<Vec<ResourceEntry>, Box<dyn std::error::Error>> {
        ResourceCatalog::scan_path(&self.path)
    }
}

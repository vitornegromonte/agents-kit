//! `.agents/.agent-kit-manifest`: `hash<TAB>path<TAB>module`, sorted by path.

use crate::Result;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const PATH: &str = ".agents/.agent-kit-manifest";

pub fn hash_bytes(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_file(path: &Path) -> Result<String> {
    Ok(hash_bytes(&fs::read(path)?))
}

#[derive(Default)]
pub struct Manifest {
    /// path -> (hash, module)
    pub entries: BTreeMap<String, (String, String)>,
    dirty: bool,
}

impl Manifest {
    pub fn load() -> Result<Manifest> {
        let mut m = Manifest::default();
        if let Ok(text) = fs::read_to_string(PATH) {
            for line in text.lines() {
                let mut it = line.split('\t');
                if let (Some(h), Some(p), Some(module)) = (it.next(), it.next(), it.next()) {
                    m.entries.insert(p.to_string(), (h.to_string(), module.to_string()));
                }
            }
        }
        Ok(m)
    }

    pub fn hash(&self, path: &str) -> Option<&str> {
        self.entries.get(path).map(|(h, _)| h.as_str())
    }

    pub fn set(&mut self, path: &str, hash: &str, module: &str) {
        let new = (hash.to_string(), module.to_string());
        if self.entries.get(path) != Some(&new) {
            self.entries.insert(path.to_string(), new);
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, path: &str) {
        if self.entries.remove(path).is_some() {
            self.dirty = true;
        }
    }

    pub fn drop_module(&mut self, module: &str) {
        let before = self.entries.len();
        self.entries.retain(|_, (_, m)| m != module);
        if self.entries.len() != before {
            self.dirty = true;
        }
    }

    pub fn module_entries(&self, module: &str) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter(|(_, (_, m))| m == module)
            .map(|(p, (h, _))| (p.clone(), h.clone()))
            .collect()
    }

    /// Modules whose AGENT.md the kit owns here.
    pub fn installed_modules(&self) -> Vec<String> {
        self.entries
            .keys()
            .filter_map(|p| {
                let rest = p.strip_prefix(".agents/")?;
                let name = rest.strip_suffix("/AGENT.md")?;
                (!name.contains('/')).then(|| name.to_string())
            })
            .collect()
    }

    pub fn has_module(&self, module: &str) -> bool {
        self.entries.values().any(|(_, m)| m == module)
    }

    pub fn save(&self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        fs::create_dir_all(".agents")?;
        let mut text = String::new();
        for (p, (h, m)) in &self.entries {
            text.push_str(&format!("{h}\t{p}\t{m}\n"));
        }
        let tmp = format!("{PATH}.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, PATH)?;
        Ok(())
    }
}

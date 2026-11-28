//! The kit on disk: modules (AGENT.md + module.toml + agents/ + skills/) and generic subagents.

use crate::{Error, Result};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

/// One detection rule. All fields that are set must hold; rules of a module are OR-ed.
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub requires: Vec<String>,
    pub files: Vec<String>,
    pub and_files: Vec<String>,
    pub dirs: Vec<String>,
    pub python_deps: Vec<String>,
    pub node_deps: Vec<String>,
    pub grep_files: Vec<String>,
    pub grep: Option<String>,
}

/// A project-specific value the module needs (asked once, stored in config, rendered into Project settings).
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Ask {
    pub key: String,
    pub prompt: String,
    pub default: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct ModuleToml {
    #[serde(rename = "ask")]
    asks: Vec<Ask>,
    description: String,
    implies: Vec<String>,
    order: Option<i64>,
    always: bool,
    detect: Vec<Rule>,
    uses: std::collections::BTreeMap<String, Vec<String>>,
}

pub struct Module {
    pub name: String,
    pub dir: PathBuf,
    pub description: String,
    pub implies: Vec<String>,
    pub order: i64,
    pub always: bool,
    pub rules: Vec<Rule>,
    pub asks: Vec<Ask>,
    /// skill name -> agents it dispatches
    pub uses: std::collections::BTreeMap<String, Vec<String>>,
    /// Optional executable `detect` script (escape hatch when there are no rules).
    pub script: Option<PathBuf>,
}

impl Module {
    pub fn agents(&self) -> Vec<PathBuf> {
        md_files(&self.dir.join("agents"))
    }

    /// (skill name, files)
    /// (kind, name) of every agent and skill, e.g. ("agents", "scout").
    pub fn items(&self) -> Vec<(&'static str, String)> {
        let mut v: Vec<(&'static str, String)> = self.agents().iter().map(|p| ("agents", p.file_stem().unwrap().to_string_lossy().to_string())).collect();
        v.extend(self.skills().into_iter().map(|(n, _)| ("skills", n)));
        v
    }

    pub fn skills(&self) -> Vec<(String, Vec<PathBuf>)> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(self.dir.join("skills")) else { return out };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for d in dirs {
            let name = d.file_name().unwrap().to_string_lossy().to_string();
            let mut files: Vec<PathBuf> = fs::read_dir(&d)
                .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
                .unwrap_or_default();
            files.sort();
            out.push((name, files));
        }
        out
    }
}

fn md_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().map(|x| x == "md").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub struct Kit {
    pub dir: PathBuf,
    /// Sorted by (order, name).
    pub modules: Vec<Module>,
}

impl Kit {
    /// AGENT_KIT_DIR, else the nearest ancestor of the real executable path that has `modules/`.
    pub fn locate() -> Result<PathBuf> {
        if let Ok(d) = std::env::var("AGENT_KIT_DIR") {
            if !d.is_empty() {
                return Ok(PathBuf::from(d));
            }
        }
        let exe = std::env::current_exe()
            .and_then(fs::canonicalize)
            .map_err(|e| Error(format!("cannot resolve executable path: {e}")))?;
        for anc in exe.ancestors().skip(1).take(5) {
            if anc.join("modules").is_dir() {
                return Ok(anc.to_path_buf());
            }
        }
        Err(Error("kit not found: no 'modules/' next to the executable (set AGENT_KIT_DIR)".into()))
    }

    pub fn load(dir: PathBuf) -> Result<Kit> {
        let mdir = dir.join("modules");
        if !mdir.is_dir() {
            return Err(Error(format!("kit not found: '{}' is missing (set AGENT_KIT_DIR)", mdir.display())));
        }
        let mut modules = Vec::new();
        let mut names: Vec<PathBuf> = fs::read_dir(&mdir)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        names.sort();
        for d in names {
            if !d.join("AGENT.md").is_file() {
                continue;
            }
            let name = d.file_name().unwrap().to_string_lossy().to_string();
            let meta: ModuleToml = match fs::read_to_string(d.join("module.toml")) {
                Ok(t) => toml::from_str(&t).map_err(|e| Error(format!("{name}/module.toml: {e}")))?,
                Err(_) => ModuleToml::default(),
            };
            let script = d.join("detect");
            modules.push(Module {
                name,
                description: meta.description,
                implies: meta.implies,
                order: meta.order.unwrap_or(1000),
                always: meta.always,
                rules: meta.detect,
                asks: meta.asks,
                uses: meta.uses,
                script: script.is_file().then_some(script),
                dir: d,
            });
        }
        modules.sort_by(|a, b| (a.order, &a.name).cmp(&(b.order, &b.name)));
        Ok(Kit { dir, modules })
    }

    /// `module/item` or `module/agents/item` -> canonical `module/kind/item`.
    pub fn resolve_item(&self, spec: &str) -> Result<String> {
        let parts: Vec<&str> = spec.split('/').collect();
        let (module, kind, item) = match parts.as_slice() {
            [m, i] => (*m, None, *i),
            [m, k, i] => (*m, Some(*k), *i),
            _ => return Err(Error(format!("'{spec}': use module/item, for example ml-research/scout"))),
        };
        let m = self.get(module).ok_or_else(|| Error(format!("unknown module '{module}'")))?;
        let hits: Vec<(&'static str, String)> =
            m.items().into_iter().filter(|(k, n)| n == item && kind.map(|x| x == *k).unwrap_or(true)).collect();
        match hits.as_slice() {
            [(k, n)] => Ok(format!("{module}/{k}/{n}")),
            [] => {
                let all: Vec<String> = m.items().iter().map(|(k, n)| format!("{k}/{n}")).collect();
                Err(Error(format!("'{module}' has no item '{item}'. It ships: {}", all.join(", "))))
            }
            _ => Err(Error(format!("'{item}' is both an agent and a skill in '{module}'; write {module}/agents/{item} or {module}/skills/{item}"))),
        }
    }

    /// Warnings for skills that dispatch an agent the user skipped.
    pub fn uses_warnings(&self, skip: &[String], modules: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        for name in modules {
            let Some(m) = self.get(name) else { continue };
            for (skill, agents) in &m.uses {
                if skip.contains(&format!("{name}/skills/{skill}")) {
                    continue;
                }
                for a in agents {
                    if skip.contains(&format!("{name}/agents/{a}")) {
                        out.push(format!("skill '{skill}' dispatches agent '{a}', which is skipped"));
                    }
                }
            }
        }
        out
    }

    pub fn get(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }

    pub fn names(&self) -> Vec<String> {
        self.modules.iter().map(|m| m.name.clone()).collect()
    }

    /// Generic subagents in claude-agents/.
    pub fn subagents(&self) -> Vec<PathBuf> {
        md_files(&self.dir.join("claude-agents"))
    }

    /// Sort names by kit order; names the kit does not know keep their order, at the end.
    pub fn sort(&self, names: &[String]) -> Vec<String> {
        let mut out: Vec<String> = self.modules.iter().filter(|m| names.contains(&m.name)).map(|m| m.name.clone()).collect();
        if names.iter().any(|n| n == crate::render::PROJECT) {
            out.insert(out.len().min(1), crate::render::PROJECT.to_string());
        }
        for n in names {
            if self.get(n).is_none() && !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// Kit source file for an installed destination path, if the kit has it.
    pub fn source_for(&self, module: &str, dest: &str) -> Option<PathBuf> {
        if module == "claude-agents" {
            let name = dest.strip_prefix(".claude/agents/")?;
            return Some(self.dir.join("claude-agents").join(name)).filter(|p| p.is_file());
        }
        let m = self.get(module)?;
        let rel = if dest == format!(".agents/{module}/AGENT.md") {
            "AGENT.md".to_string()
        } else if let Some(n) = dest.strip_prefix(".claude/agents/") {
            format!("agents/{n}")
        } else if let Some(n) = dest.strip_prefix(".claude/skills/") {
            format!("skills/{n}")
        } else {
            return None;
        };
        Some(m.dir.join(rel)).filter(|p| p.is_file())
    }
}

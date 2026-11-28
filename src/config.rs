//! `.agents/config.toml`: the choices a project remembers between runs.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;

pub const PATH: &str = ".agents/config.toml";
pub const TARGETS: &[(&str, &str)] = &[
    ("claude", "CLAUDE.md (Claude Code)"),
    ("agents", "AGENTS.md (Codex and any AGENTS.md reader)"),
    ("copilot", ".github/copilot-instructions.md (GitHub Copilot)"),
    ("cursor", ".cursor/rules/*.mdc (Cursor)"),
];

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub targets: Vec<String>,
    pub subagents: bool,
    /// agents and skills left out, as `module/agents/name` or `module/skills/name`
    pub skip: Vec<String>,
    pub answers: BTreeMap<String, String>,
}

/// Canonical target name, or an error naming the valid ones.
pub fn normalize(t: &str) -> Result<String> {
    let t = t.trim().to_lowercase();
    let name = match t.as_str() {
        "claude" | "claude-code" => "claude",
        "agents" | "agents-md" | "codex" => "agents",
        "copilot" | "github-copilot" => "copilot",
        "cursor" => "cursor",
        _ => {
            return Err(Error(format!(
                "unknown target '{t}'. Valid: claude, agents (alias codex), copilot, cursor, all"
            )))
        }
    };
    Ok(name.to_string())
}

pub fn parse_targets(list: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for t in list.split(',').filter(|s| !s.trim().is_empty()) {
        if t.trim() == "all" {
            out.extend(TARGETS.iter().map(|(n, _)| n.to_string()));
        } else {
            out.push(normalize(t)?);
        }
    }
    let mut seen: Vec<String> = Vec::new();
    for t in TARGETS.iter().map(|(n, _)| n.to_string()) {
        if out.contains(&t) && !seen.contains(&t) {
            seen.push(t);
        }
    }
    Ok(seen)
}

impl Config {
    pub fn load() -> Result<Config> {
        match fs::read_to_string(PATH) {
            Ok(t) => toml::from_str(&t).map_err(|e| Error(format!("{PATH}: {e}"))),
            Err(_) => Ok(Config::default()),
        }
    }

    pub fn has(&self, target: &str) -> bool {
        self.targets.iter().any(|t| t == target)
    }

    pub fn save(&self) -> Result<()> {
        let text = format!(
            "# Remembered by agent-init. Edit freely; `agent-init set <key> <value>` changes answers.\n{}",
            toml::to_string(self).map_err(|e| Error(e.to_string()))?
        );
        if fs::read_to_string(PATH).ok().as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        fs::create_dir_all(".agents")?;
        fs::write(PATH, text)?;
        Ok(())
    }
}

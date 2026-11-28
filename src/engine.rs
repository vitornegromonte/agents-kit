//! Installing, removing, and inspecting files, with the manifest protecting local edits.

use crate::kit::Kit;
use crate::manifest::{hash_file, Manifest};
use crate::ui::{self, Answer};
use crate::{block, Error, Result};
use serde_json::json;
use std::fs;
use std::path::Path;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum State {
    /// recorded in the manifest but gone from disk
    Missing,
    /// matches the kit
    Ok,
    /// unmodified, but the kit has a newer version
    Outdated,
    /// edited locally
    Modified,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Missing => "missing",
            State::Ok => "ok",
            State::Outdated => "outdated",
            State::Modified => "modified",
        }
    }
}

pub struct Ctx<'a> {
    pub kit: &'a Kit,
    pub dry: bool,
    pub force: bool,
    pub skip: bool,
    pub interactive: bool,
    pub manifest: Manifest,
    pub changes: usize,
    pub kept: usize,
    all: Option<bool>,
    color: bool,
}

impl<'a> Ctx<'a> {
    pub fn new(kit: &'a Kit, dry: bool, force: bool, skip: bool, interactive: bool) -> Result<Ctx<'a>> {
        Ok(Ctx {
            kit,
            dry,
            force,
            skip,
            interactive,
            manifest: Manifest::load()?,
            changes: 0,
            kept: 0,
            all: None,
            color: ui::color_on(),
        })
    }

    fn act(&self, verb: &str, path: &str) {
        let v = ui::paint(self.color, "32", verb);
        if self.dry {
            println!("  would {v} {path}");
        } else {
            println!("  {v} {path}");
        }
    }

    fn write(&mut self, src: &Path, dest: &str, module: &str, kit_hash: &str) -> Result<()> {
        if !self.dry {
            if let Some(parent) = Path::new(dest).parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(src, dest)?;
            self.manifest.set(dest, kit_hash, module);
        }
        self.changes += 1;
        Ok(())
    }

    /// Copy one kit file into the project, never overwriting a local edit silently.
    pub fn install_file(&mut self, src: &Path, dest: &str, module: &str) -> Result<()> {
        let kit_hash = hash_file(src)?;
        let dpath = Path::new(dest);
        if !dpath.exists() {
            self.act("install", dest);
            return self.write(src, dest, module, &kit_hash);
        }
        let dest_hash = hash_file(dpath)?;
        let recorded = self.manifest.hash(dest).map(str::to_string);
        if dest_hash == kit_hash {
            if recorded.as_deref() != Some(kit_hash.as_str()) && !self.dry {
                self.manifest.set(dest, &kit_hash, module);
            }
            return Ok(());
        }
        if recorded.as_deref() == Some(dest_hash.as_str()) {
            self.act("update", dest);
            return self.write(src, dest, module, &kit_hash);
        }
        println!("  conflict: {dest} differs from the kit and was modified locally");
        ui::print_diff(
            &fs::read(dpath)?,
            &fs::read(src)?,
            &format!("{dest} (local)"),
            &format!("{dest} (kit)"),
            self.color,
        );
        if self.force {
            self.act("overwrite", dest);
            return self.write(src, dest, module, &kit_hash);
        }
        if !(self.skip || self.dry) {
            if self.interactive {
                let answer = match self.all {
                    Some(true) => Answer::Yes,
                    Some(false) => Answer::No,
                    None => ui::ask_overwrite(dest),
                };
                match answer {
                    Answer::Yes | Answer::AllYes => {
                        if matches!(answer, Answer::AllYes) {
                            self.all = Some(true);
                        }
                        self.act("overwrite", dest);
                        return self.write(src, dest, module, &kit_hash);
                    }
                    Answer::AllSkip => self.all = Some(false),
                    Answer::No => {}
                }
            } else {
                println!("  (non-interactive: use --force to overwrite or --skip-existing to silence)");
            }
        }
        self.kept += 1;
        println!("  kept {dest}");
        Ok(())
    }

    pub fn install_module(&mut self, name: &str) -> Result<()> {
        let kit = self.kit;
        let m = kit.get(name).ok_or_else(|| Error(format!("unknown module '{name}'")))?;
        println!("module {name}");
        self.install_file(&m.dir.join("AGENT.md"), &format!(".agents/{name}/AGENT.md"), name)?;
        for f in m.agents() {
            let dest = format!(".claude/agents/{}", f.file_name().unwrap().to_string_lossy());
            self.install_file(&f, &dest, name)?;
        }
        for (skill, files) in m.skills() {
            for f in files {
                let dest = format!(".claude/skills/{skill}/{}", f.file_name().unwrap().to_string_lossy());
                self.install_file(&f, &dest, name)?;
            }
        }
        Ok(())
    }

    pub fn install_subagents(&mut self) -> Result<()> {
        println!("generic subagents");
        for f in self.kit.subagents() {
            let dest = format!(".claude/agents/{}", f.file_name().unwrap().to_string_lossy());
            self.install_file(&f, &dest, "claude-agents")?;
        }
        Ok(())
    }

    pub fn remove_module(&mut self, name: &str) -> Result<()> {
        let entries = self.manifest.module_entries(name);
        let dir = format!(".agents/{name}");
        if !Path::new(&dir).is_dir() && entries.is_empty() {
            return Err(Error(format!("module '{name}' is not installed here")));
        }
        println!("remove {name}");
        for (path, recorded) in entries {
            if path.starts_with(&format!("{dir}/")) || !Path::new(&path).exists() {
                continue;
            }
            if hash_file(Path::new(&path))? == recorded {
                self.act("delete", &path);
                if !self.dry {
                    fs::remove_file(&path)?;
                }
            } else {
                println!("  kept {path} (modified locally)");
            }
        }
        if Path::new(&dir).is_dir() {
            self.act("delete", &format!("{dir}/"));
            if !self.dry {
                fs::remove_dir_all(&dir)?;
            }
        }
        if !self.dry {
            self.manifest.drop_module(name);
        }
        self.changes += 1;
        Ok(())
    }
}

/// State of a manifest entry on disk, and the kit source if it still exists.
fn entry_state(kit: &Kit, path: &str, recorded: &str, module: &str) -> State {
    let p = Path::new(path);
    if !p.exists() {
        return State::Missing;
    }
    let Ok(cur) = hash_file(p) else { return State::Missing };
    if cur != recorded {
        return State::Modified;
    }
    match kit.source_for(module, path).and_then(|s| hash_file(&s).ok()) {
        Some(k) if k != recorded => State::Outdated,
        _ => State::Ok,
    }
}

fn block_file() -> &'static str {
    if Path::new("CLAUDE.md").exists() && block::has_import(Path::new("CLAUDE.md")) {
        "AGENTS.md"
    } else {
        "CLAUDE.md"
    }
}

pub fn status(kit: &Kit, json: bool) -> Result<()> {
    let m = Manifest::load()?;
    let mut names: Vec<String> = m.entries.values().map(|(_, md)| md.clone()).collect();
    names.sort();
    names.dedup();
    let names = kit.sort(&names);
    let color = ui::color_on();
    let mut out = Vec::new();
    let bf = block_file();
    let wired = block::modules(Path::new(bf))?;
    if !json {
        println!("agent-kit status (kit: {})", kit.dir.display());
        if names.is_empty() {
            println!("  nothing installed here; run agent-init");
        }
    }
    for name in &names {
        let files: Vec<(String, State)> = m
            .module_entries(name)
            .into_iter()
            .map(|(p, h)| {
                let s = entry_state(kit, &p, &h, name);
                (p, s)
            })
            .collect();
        let bad: Vec<&(String, State)> = files.iter().filter(|(_, s)| *s != State::Ok).collect();
        if json {
            out.push(json!({"module": name, "files": files.iter().map(|(p, s)| json!({"path": p, "state": s.word()})).collect::<Vec<_>>()}));
            continue;
        }
        if bad.is_empty() {
            println!("  {} {name} ({} files)", ui::paint(color, "32", "ok      "), files.len());
        } else {
            println!("  {} {name} ({} files)", ui::paint(color, "33", "attention"), files.len());
            for (p, s) in bad {
                println!("      {:<9} {p}", s.word());
            }
        }
    }
    let missing_from_block: Vec<&String> = names.iter().filter(|n| *n != "claude-agents" && !wired.contains(n)).collect();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"modules": out, "block_file": bf, "missing_from_block": missing_from_block}))
                .map_err(|e| Error(e.to_string()))?
        );
        return Ok(());
    }
    if !missing_from_block.is_empty() {
        println!("  not wired into {bf}: {}", missing_from_block.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "));
    }
    let avail: Vec<String> = kit.names().into_iter().filter(|n| !names.contains(n)).collect();
    if !avail.is_empty() {
        println!("  available: {}", avail.join(" "));
    }
    Ok(())
}

pub fn diff(kit: &Kit, only: &[String]) -> Result<()> {
    let m = Manifest::load()?;
    let color = ui::color_on();
    let mut shown = 0;
    for (path, (hash, module)) in &m.entries {
        if !only.is_empty() && !only.contains(module) {
            continue;
        }
        let state = entry_state(kit, path, hash, module);
        if state != State::Modified && state != State::Outdated {
            continue;
        }
        let Some(src) = kit.source_for(module, path) else { continue };
        println!("{} {path} [{module}]", ui::paint(color, "33", state.word()));
        ui::print_diff(&fs::read(path)?, &fs::read(src)?, &format!("{path} (local)"), &format!("{path} (kit)"), color);
        shown += 1;
    }
    if shown == 0 {
        println!("no differences from the kit");
    }
    Ok(())
}

/// Returns the number of problems found.
pub fn doctor(kit: &Kit) -> Result<usize> {
    let m = Manifest::load()?;
    let mut problems: Vec<String> = Vec::new();
    for (path, (_, module)) in &m.entries {
        if !Path::new(path).exists() {
            problems.push(format!("{path}: recorded in the manifest but missing on disk (run: agent-init --update)"));
        }
        if module != "claude-agents" && kit.get(module).is_none() {
            problems.push(format!("{path}: module '{module}' no longer exists in the kit"));
        }
    }
    let bf = block_file();
    let wired = block::modules(Path::new(bf))?;
    for w in &wired {
        if !Path::new(&format!(".agents/{w}/AGENT.md")).exists() {
            problems.push(format!("{bf}: lists '{w}' but .agents/{w}/AGENT.md is missing"));
        }
    }
    for i in m.installed_modules() {
        if !wired.contains(&i) {
            problems.push(format!("{bf}: module '{i}' is installed but not in the managed block"));
        }
    }
    if Path::new("CLAUDE.md").exists() {
        if let Err(e) = block::block_lines(Path::new("CLAUDE.md")) {
            problems.push(e.0);
        }
    }
    if problems.is_empty() {
        println!("agent-kit doctor: no problems found");
    } else {
        println!("agent-kit doctor: {} problem(s)", problems.len());
        for p in &problems {
            println!("  - {p}");
        }
    }
    Ok(problems.len())
}

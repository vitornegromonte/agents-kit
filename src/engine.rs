//! Installing, merging, removing, and inspecting files, with the manifest protecting local edits.

use crate::kit::Kit;
use crate::manifest::{hash_bytes, hash_file, Manifest};
use crate::merge::merge3;
use crate::render::PROJECT;
use crate::ui::{self, Answer, Theme};
use crate::{block, config, Error, Result};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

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

#[derive(Default, Clone, Copy)]
pub struct Counts {
    pub installed: usize,
    pub updated: usize,
    pub merged: usize,
    pub overwritten: usize,
    pub removed: usize,
    pub kept: usize,
    pub wiring: usize,
}

impl Counts {
    pub fn changes(&self) -> usize {
        self.installed + self.updated + self.merged + self.overwritten + self.removed + self.wiring
    }
}

pub struct Ctx<'a> {
    pub kit: &'a Kit,
    pub dry: bool,
    pub force: bool,
    pub skip: bool,
    pub interactive: bool,
    /// show diffs for locally modified files even when the kit did not change them
    pub verbose_diff: bool,
    pub manifest: Manifest,
    pub n: Counts,
    pub th: Theme,
    /// agents and skills the project leaves out (`module/kind/name`)
    pub skip_items: Vec<String>,
    all: Option<bool>,
}

fn base_path(dest: &str) -> PathBuf {
    Path::new(".agents/.base").join(dest)
}

impl<'a> Ctx<'a> {
    pub fn new(kit: &'a Kit, dry: bool, force: bool, skip: bool, interactive: bool, verbose_diff: bool) -> Result<Ctx<'a>> {
        Ok(Ctx {
            kit,
            dry,
            force,
            skip,
            interactive,
            verbose_diff,
            manifest: Manifest::load()?,
            n: Counts::default(),
            th: Theme::detect(),
            skip_items: Vec::new(),
            all: None,
        })
    }

    fn act(&self, verb: &str, tone: &str, path: &str) {
        self.th.action(self.dry, verb, tone, path);
    }

    /// Write `content` to dest, record the kit version as the manifest hash and the merge base.
    fn write(&mut self, content: &[u8], dest: &str, module: &str, kit_content: &[u8]) -> Result<()> {
        if !self.dry {
            if let Some(parent) = Path::new(dest).parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(dest, content)?;
            self.store_base(dest, kit_content)?;
            self.manifest.set(dest, &hash_bytes(kit_content), module);
        }
        Ok(())
    }

    fn store_base(&self, dest: &str, kit_content: &[u8]) -> Result<()> {
        let bp = base_path(dest);
        if let Some(parent) = bp.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(bp, kit_content)?;
        Ok(())
    }

    /// Copy one kit file into the project, never overwriting a local edit silently.
    pub fn install_file(&mut self, src: &Path, dest: &str, module: &str) -> Result<()> {
        let content = fs::read(src)?;
        self.install_bytes(&content, dest, module)
    }

    /// Install generated or copied `content` at `dest`.
    pub fn install_bytes(&mut self, content: &[u8], dest: &str, module: &str) -> Result<()> {
        let kit_hash = hash_bytes(content);
        let dpath = Path::new(dest);
        if !dpath.exists() {
            self.act("install", "green", dest);
            self.write(content, dest, module, content)?;
            self.n.installed += 1;
            return Ok(());
        }
        let local = fs::read(dpath)?;
        let dest_hash = hash_bytes(&local);
        let recorded = self.manifest.hash(dest).map(str::to_string);
        if dest_hash == kit_hash {
            if !self.dry {
                if recorded.as_deref() != Some(kit_hash.as_str()) {
                    self.manifest.set(dest, &kit_hash, module);
                }
                if !base_path(dest).exists() {
                    self.store_base(dest, content)?;
                }
            }
            return Ok(());
        }
        if recorded.as_deref() == Some(dest_hash.as_str()) {
            self.act("update", "cyan", dest);
            self.write(content, dest, module, content)?;
            self.n.updated += 1;
            return Ok(());
        }

        // The file was edited locally.
        if recorded.as_deref() == Some(kit_hash.as_str()) {
            // the kit did not change it since install: nothing to merge
            if self.force {
                self.act("overwrite", "yellow", dest);
                self.write(content, dest, module, content)?;
                self.n.overwritten += 1;
                return Ok(());
            }
            self.n.kept += 1;
            if self.verbose_diff {
                println!("  kept {dest}: edited locally, the kit version has not changed");
                ui::print_diff(&local, content, &format!("{dest} (local)"), &format!("{dest} (kit)"), &self.th);
            } else {
                self.act("kept", "yellow", &format!("{dest} (edited locally)"));
            }
            return Ok(());
        }

        // Both sides changed. Try to merge when we still have the version the kit installed.
        if !self.force && !self.skip {
            let base = fs::read(base_path(dest)).ok().filter(|b| Some(hash_bytes(b)) == recorded);
            if let (Some(base), Ok(l), Ok(k)) = (base, std::str::from_utf8(&local), std::str::from_utf8(content)) {
                let (merged, conflicts) = merge3(&String::from_utf8_lossy(&base), l, k);
                if conflicts == 0 {
                    self.act("merge", "magenta", &format!("{dest} (your edits + kit changes)"));
                    self.write(merged.as_bytes(), dest, module, content)?;
                    self.n.merged += 1;
                    return Ok(());
                }
                println!("  conflict: {dest}: {conflicts} region(s) changed on both sides");
            }
        }
        println!("  conflict: {dest} differs from the kit and was modified locally");
        ui::print_diff(&local, content, &format!("{dest} (local)"), &format!("{dest} (kit)"), &self.th);
        if self.force {
            self.act("overwrite", "yellow", dest);
            self.write(content, dest, module, content)?;
            self.n.overwritten += 1;
            return Ok(());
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
                        self.act("overwrite", "yellow", dest);
                        self.write(content, dest, module, content)?;
                        self.n.overwritten += 1;
                        return Ok(());
                    }
                    Answer::AllSkip => self.all = Some(false),
                    Answer::No => {}
                }
            } else {
                println!("  (non-interactive: use --force to overwrite or --skip-existing to silence)");
            }
        }
        self.n.kept += 1;
        println!("  kept {dest}");
        Ok(())
    }

    pub fn install_module(&mut self, name: &str) -> Result<()> {
        let kit = self.kit;
        let m = kit.get(name).ok_or_else(|| Error(format!("unknown module '{name}'")))?;
        self.th.section("module", name);
        self.install_file(&m.dir.join("AGENT.md"), &format!(".agents/{name}/AGENT.md"), name)?;
        for f in m.agents() {
            let stem = f.file_stem().unwrap().to_string_lossy().to_string();
            if self.skip_items.contains(&format!("{name}/agents/{stem}")) {
                continue;
            }
            let dest = format!(".claude/agents/{}", f.file_name().unwrap().to_string_lossy());
            self.install_file(&f, &dest, name)?;
        }
        for (skill, files) in m.skills() {
            if self.skip_items.contains(&format!("{name}/skills/{skill}")) {
                continue;
            }
            for f in files {
                let dest = format!(".claude/skills/{skill}/{}", f.file_name().unwrap().to_string_lossy());
                self.install_file(&f, &dest, name)?;
            }
        }
        self.prune_skipped(name)
    }

    /// Delete previously installed files of skipped items; keep (and stop tracking) edited ones.
    fn prune_skipped(&mut self, module: &str) -> Result<()> {
        for (path, recorded) in self.manifest.module_entries(module) {
            let id = if let Some(n) = path.strip_prefix(".claude/agents/") {
                format!("{module}/agents/{}", n.trim_end_matches(".md"))
            } else if let Some(n) = path.strip_prefix(".claude/skills/") {
                format!("{module}/skills/{}", n.split('/').next().unwrap_or(""))
            } else {
                continue;
            };
            if !self.skip_items.contains(&id) {
                continue;
            }
            if !Path::new(&path).exists() {
                if !self.dry {
                    self.manifest.remove(&path);
                }
            } else if hash_file(Path::new(&path))? == recorded {
                self.act("delete", "red", &format!("{path} (skipped)"));
                if !self.dry {
                    fs::remove_file(&path)?;
                    let _ = fs::remove_file(base_path(&path));
                    self.manifest.remove(&path);
                    if let Some(parent) = Path::new(&path).parent() {
                        let _ = fs::remove_dir(parent); // only succeeds when empty (skill folders)
                    }
                }
                self.n.removed += 1;
            } else {
                self.th.action(self.dry, "kept", "yellow", &format!("{path} (skipped, but edited locally)"));
                if !self.dry {
                    self.manifest.remove(&path);
                }
            }
        }
        Ok(())
    }

    /// Delete unmodified generated files under `prefix` (used when a target is dropped).
    pub fn remove_matching(&mut self, prefix: &str) -> Result<()> {
        let entries: Vec<(String, String)> = self
            .manifest
            .entries
            .iter()
            .filter(|(p, _)| p.starts_with(prefix))
            .map(|(p, (h, _))| (p.clone(), h.clone()))
            .collect();
        for (path, recorded) in entries {
            if !Path::new(&path).exists() {
                if !self.dry {
                    self.manifest.remove(&path);
                }
            } else if hash_file(Path::new(&path))? == recorded {
                self.act("delete", "red", &path);
                if !self.dry {
                    fs::remove_file(&path)?;
                    let _ = fs::remove_file(base_path(&path));
                    self.manifest.remove(&path);
                }
                self.n.removed += 1;
            } else {
                self.th.action(self.dry, "kept", "yellow", &format!("{path} (modified locally)"));
                if !self.dry {
                    self.manifest.remove(&path);
                }
            }
        }
        Ok(())
    }

    pub fn install_subagents(&mut self) -> Result<()> {
        self.th.section("generic", "subagents");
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
        self.th.section("remove", name);
        for (path, recorded) in entries {
            if path.starts_with(&format!("{dir}/")) || !Path::new(&path).exists() {
                if !self.dry {
                    let _ = fs::remove_file(base_path(&path));
                }
                continue;
            }
            if hash_file(Path::new(&path))? == recorded {
                self.act("delete", "red", &path);
                if !self.dry {
                    fs::remove_file(&path)?;
                    let _ = fs::remove_file(base_path(&path));
                }
            } else {
                self.th.action(self.dry, "kept", "yellow", &format!("{path} (modified locally)"));
            }
        }
        if Path::new(&dir).is_dir() {
            self.act("delete", "red", &format!("{dir}/"));
            if !self.dry {
                fs::remove_dir_all(&dir)?;
            }
        }
        if !self.dry {
            self.manifest.drop_module(name);
        }
        self.n.removed += 1;
        Ok(())
    }

    /// One-line result, plus next steps after a first install in a terminal.
    pub fn summary(&self, first_install: bool) {
        let n = self.n;
        if n.changes() == 0 {
            println!("nothing to change");
        } else {
            let mut parts: Vec<String> = Vec::new();
            for (count, word) in [(n.installed, "installed"), (n.updated, "updated"), (n.merged, "merged"), (n.overwritten, "overwritten"), (n.removed, "removed")] {
                if count > 0 {
                    parts.push(format!("{count} {word}"));
                }
            }
            if n.wiring > 0 {
                parts.push(format!("{} instruction file(s) written", n.wiring));
            }
            let line = parts.join(", ");
            if self.dry {
                println!("\n{} {}", self.th.sym("◦"), self.th.bold(&format!("dry run: would change {line}")));
            } else {
                println!("\n{} {}", self.th.green(self.th.sym("✓")), self.th.bold(&format!("done: {line}")));
            }
        }
        if n.kept > 0 {
            println!(
                "{} {} locally modified file(s) kept; `agent-init diff` shows them, `--force` overwrites",
                self.th.yellow(self.th.sym("•")),
                n.kept
            );
        }
        if first_install && !self.dry && n.installed > 0 && self.th.unicode {
            println!("\n  {}", self.th.bold("Next steps"));
            println!("   1. Add project-specific notes under \"Project notes\" (outside the managed block)");
            println!("   2. {} shows what is installed, outdated, or edited", self.th.cyan("agent-init status"));
            println!("   3. {} changes a project value such as the test command", self.th.cyan("agent-init set <key> <value>"));
        }
    }
}

/// State of a manifest entry on disk, and whether the kit has a newer version.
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

pub fn block_files(cfg: &config::Config) -> Vec<&'static str> {
    let mut v = vec![];
    if cfg.has("claude") || cfg.targets.is_empty() {
        v.push("CLAUDE.md");
    }
    if cfg.has("agents") {
        v.push("AGENTS.md");
    }
    if cfg.has("copilot") {
        v.push(".github/copilot-instructions.md");
    }
    v
}

pub fn status(kit: &Kit, json: bool) -> Result<()> {
    let m = Manifest::load()?;
    let cfg = config::Config::load()?;
    let th = Theme::detect();
    let mut names: Vec<String> = m.entries.values().map(|(_, md)| md.clone()).collect();
    names.sort();
    names.dedup();
    let names = kit.sort(&names);
    let mut out = Vec::new();
    if !json {
        th.banner(kit);
        println!("agent-kit status (kit: {})", kit.dir.display());
        if !cfg.targets.is_empty() {
            println!("  targets: {}", cfg.targets.join(", "));
        }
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
            println!("  {} {:<16} {}", th.green(if th.unicode { "✓" } else { "ok       " }), name, th.dim(&format!("{} files", files.len())));
        } else {
            println!("  {} {:<16} {}", th.yellow(if th.unicode { "!" } else { "attention" }), name, th.dim(&format!("{} files", files.len())));
            for (p, s) in bad {
                let w = match s {
                    State::Modified => th.yellow("modified"),
                    State::Outdated => th.cyan("outdated"),
                    _ => th.red("missing"),
                };
                println!("      {w:<9} {p}");
            }
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&json!({"modules": out, "targets": cfg.targets, "answers": cfg.answers})).map_err(|e| Error(e.to_string()))?);
        return Ok(());
    }
    let avail: Vec<String> = kit.names().into_iter().filter(|n| !names.contains(n)).collect();
    if !avail.is_empty() {
        println!("  {}", th.dim(&format!("available: {}", avail.join(" "))));
    }
    Ok(())
}

pub fn diff(kit: &Kit, only: &[String]) -> Result<()> {
    let m = Manifest::load()?;
    let th = Theme::detect();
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
        println!("{} {path} [{module}]", th.yellow(state.word()));
        ui::print_diff(&fs::read(path)?, &fs::read(src)?, &format!("{path} (local)"), &format!("{path} (kit)"), &th);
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
    let cfg = config::Config::load()?;
    if m.entries.is_empty() {
        println!("agent-kit doctor: nothing installed here; run agent-init");
        return Ok(0);
    }
    let mut problems: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    for (path, (_, module)) in &m.entries {
        if !Path::new(path).exists() {
            problems.push(format!("{path}: recorded in the manifest but missing on disk (run: agent-init --update)"));
        }
        if module != "claude-agents" && module != PROJECT && kit.get(module).is_none() {
            problems.push(format!("{path}: module '{module}' no longer exists in the kit"));
        }
    }
    let files = block_files(&cfg);
    for bf in &files {
        if !Path::new(bf).exists() {
            problems.push(format!("{bf}: target is configured but the file is missing (run: agent-init)"));
            continue;
        }
        match block::block_lines(Path::new(bf)) {
            Ok(_) => {}
            Err(e) => problems.push(e.0),
        }
        let wired = block::modules(Path::new(bf))?;
        for w in &wired {
            if !Path::new(&format!(".agents/{w}/AGENT.md")).exists() {
                problems.push(format!("{bf}: lists '{w}' but .agents/{w}/AGENT.md is missing"));
            }
        }
        let inline_import = *bf == "CLAUDE.md" && cfg.has("agents");
        if !inline_import {
            for i in m.installed_modules() {
                if !wired.contains(&i) {
                    problems.push(format!("{bf}: module '{i}' is installed but not in the managed block"));
                }
            }
        }
    }
    for md in m.installed_modules() {
        if let Some(module) = kit.get(&md) {
            for a in &module.asks {
                if !cfg.answers.contains_key(&a.key) {
                    warnings.push(format!("'{}' ({}) is not set: agent-init set {} '<value>'", a.key, md, a.key));
                }
            }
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
    if !warnings.is_empty() {
        println!("warnings (project settings):");
        for w in &warnings {
            println!("  - {w}");
        }
    }
    Ok(problems.len())
}

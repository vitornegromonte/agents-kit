//! agent-init: bootstrap AI coding-agent rules and subagents into a project.

mod block;
mod config;
mod detect;
mod engine;
mod kit;
mod manifest;
mod merge;
mod render;
mod ui;

use config::Config;
use engine::{Counts, Ctx};
use kit::Kit;
use render::PROJECT;
use serde_json::json;
use std::path::Path;
use std::process::ExitCode;
use ui::Theme;

#[derive(Debug)]
pub struct Error(pub String);

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(e.to_string())
    }
}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Error(s)
    }
}
impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error(s.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

const USAGE: &str = "\
agent-init: put the right rules and subagents into a project

Usage: agent-init [command] [options]

  agent-init                      pick modules in a terminal; elsewhere detect and install
  agent-init add <module>...      install modules
  agent-init remove <module>...   remove modules (files you edited stay)
  agent-init update [module...]   re-copy from the kit; your edits are merged in
  agent-init edit                 reopen the picker with your current choices

  agent-init list                 modules, what is installed, what each ships
  agent-init detect [--why]       modules this project needs, and why
  agent-init status               what is installed, outdated, or edited
  agent-init diff [module...]     how local files differ from the kit
  agent-init doctor               check the setup; exit 1 on problems

  agent-init tools [list]         show or set the tools to write for:
                                  claude, codex, copilot, cursor, or all
  agent-init set [key value]      show or change a project setting (python_test, ...)
  agent-init skip <module/item>...     leave an agent or skill out
  agent-init include <module/item>...  bring it back
  agent-init subagents [on|off]   the generic code-reviewer subagent

Options:
  --dry-run          show what would change; change nothing
  --yes              never prompt (edited files are still kept)
  --force            overwrite edited files
  --skip-existing    keep edited files without asking
  --json             machine-readable output (detect, list, status)
  -C <dir>           run in another directory
  -h, --help         this help

In the picker: space ticks or unticks, enter continues, ctrl-c cancels.
Unticking an installed module removes it.
Environment: AGENT_KIT_DIR (kit location), NO_COLOR, AGENT_INIT_NO_ART.
";

#[derive(Default)]
struct Opts {
    list: bool,
    detect: bool,
    why: bool,
    json: bool,
    dry: bool,
    update: bool,
    with_sub: bool,
    agents_md: bool,
    force: bool,
    skip: bool,
    yes: bool,
    help: bool,
    edit: bool,
    dir: Option<String>,
    targets: Option<String>,
    remove: Vec<String>,
    mods: Vec<String>,
    sub: Option<String>,
}

fn parse(args: Vec<String>) -> Result<Opts> {
    let mut o = Opts::default();
    let mut verb: Option<String> = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--list" => o.list = true,
            "--detect" => o.detect = true,
            "--why" => o.why = true,
            "--json" => o.json = true,
            "--dry-run" => o.dry = true,
            "--update" => o.update = true,
            "--with-subagents" => o.with_sub = true,
            "--agents-md" => o.agents_md = true,
            "--force" => o.force = true,
            "--skip-existing" => o.skip = true,
            "--yes" | "-y" => o.yes = true,
            "-h" | "--help" => o.help = true,
            "--remove" => o.remove.push(it.next().ok_or("--remove needs a module name")?),
            "--targets" => o.targets = Some(it.next().ok_or("--targets needs a list")?),
            "-C" => o.dir = Some(it.next().ok_or("-C needs a directory")?),
            s if s.starts_with("--targets=") => o.targets = Some(s["--targets=".len()..].to_string()),
            s if s.starts_with('-') => return Err(Error(format!("unknown option: {s}\n\n{USAGE}"))),
            s => {
                let first = o.sub.is_none() && verb.is_none() && o.mods.is_empty();
                if first && matches!(s, "status" | "diff" | "doctor" | "set" | "skip" | "include" | "tools" | "subagents") {
                    o.sub = Some(s.to_string());
                } else if first && matches!(s, "add" | "remove" | "update" | "list" | "detect" | "edit") {
                    verb = Some(s.to_string());
                } else {
                    o.mods.push(s.to_string());
                }
            }
        }
    }
    match verb.as_deref() {
        Some("add") if o.mods.is_empty() => {
            return Err("add needs at least one module (run `agent-init` to pick from a list)".into())
        }
        Some("remove") => {
            if o.mods.is_empty() {
                return Err("remove needs at least one module".into());
            }
            let m = std::mem::take(&mut o.mods);
            o.remove.extend(m);
        }
        Some("update") => o.update = true,
        Some("list") => o.list = true,
        Some("detect") => o.detect = true,
        Some("edit") => o.edit = true,
        _ => {}
    }
    Ok(o)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("agent-init: error: {}", e.0);
            ExitCode::from(1)
        }
    }
}

struct Req {
    install: Vec<String>,
    remove: Vec<String>,
    update: bool,
    cfg: Config,
    /// targets before this run, to clean up the ones dropped
    prev_targets: Vec<String>,
}

/// Install/remove modules, then write every configured target. Returns the counts.
fn apply(kit: &Kit, o: &Opts, req: &Req, dry: bool, interactive: bool) -> Result<Counts> {
    let mut cfg = req.cfg.clone();
    let mut ctx = Ctx::new(kit, dry, o.force, o.skip, interactive, req.update)?;
    ctx.skip_items = cfg.skip.clone();
    for t in req.prev_targets.iter().filter(|t| !cfg.has(t)) {
        render::drop_target(&mut ctx, t)?;
    }

    let mut current: Vec<String> = Vec::new();
    for f in ["CLAUDE.md", "AGENTS.md", ".github/copilot-instructions.md"] {
        for m in block::modules(Path::new(f))? {
            if !current.contains(&m) {
                current.push(m);
            }
        }
    }
    for m in ctx.manifest.installed_modules() {
        if !current.contains(&m) {
            current.push(m);
        }
    }

    for m in &req.install {
        ctx.install_module(m)?;
    }
    if cfg.subagents || o.with_sub || (req.update && ctx.manifest.has_module("claude-agents")) {
        ctx.install_subagents()?;
        cfg.subagents = true;
    }
    for m in &req.remove {
        ctx.remove_module(m)?;
    }

    let mut modules = current;
    for m in &req.install {
        if (dry || Path::new(&format!(".agents/{m}/AGENT.md")).exists()) && !modules.contains(m) {
            modules.push(m.clone());
        }
    }
    modules.retain(|m| !req.remove.contains(m));
    if let Some(text) = render::project_md(kit, &modules, &cfg.answers) {
        ctx.th.section("project", "settings");
        ctx.install_bytes(text.as_bytes(), &format!(".agents/{PROJECT}/AGENT.md"), PROJECT)?;
        if !modules.iter().any(|m| m == PROJECT) {
            modules.push(PROJECT.to_string());
        }
    }
    let modules = kit.sort(&modules);
    for w in kit.uses_warnings(&cfg.skip, &modules) {
        println!("warning: {w}");
    }
    render::write_targets(&mut ctx, &cfg, &modules)?;

    if !dry {
        ctx.manifest.save()?;
        cfg.save()?;
    }
    Ok(ctx.n)
}

fn print_summary(kit: &Kit, n: Counts, dry: bool, first: bool) {
    // Reuse the Ctx summary format without reloading state.
    let mut ctx = Ctx::new(kit, dry, false, false, false, false).expect("manifest");
    ctx.n = n;
    ctx.summary(first);
}

fn sticky_agents() -> bool {
    Path::new("CLAUDE.md").exists() && block::has_import(Path::new("CLAUDE.md"))
}

/// Targets in effect before this run (empty for a fresh project).
fn previous_targets() -> Result<Vec<String>> {
    let raw = Config::load()?;
    if !raw.targets.is_empty() {
        return Ok(raw.targets);
    }
    if manifest::Manifest::load()?.installed_modules().is_empty() {
        return Ok(vec![]);
    }
    Ok(if sticky_agents() { vec!["claude".into(), "agents".into()] } else { vec!["claude".into()] })
}

fn resolve_config(o: &Opts) -> Result<Config> {
    let mut cfg = Config::load()?;
    if cfg.targets.is_empty() {
        cfg.targets = if sticky_agents() { vec!["claude".into(), "agents".into()] } else { vec!["claude".into()] };
    }
    if let Some(t) = &o.targets {
        cfg.targets = config::parse_targets(t)?;
    }
    if o.agents_md {
        cfg.targets.extend(["claude".to_string(), "agents".to_string()]);
        cfg.targets = config::parse_targets(&cfg.targets.join(","))?;
    }
    if o.with_sub {
        cfg.subagents = true;
    }
    Ok(cfg)
}

fn run() -> Result<u8> {
    let o = parse(std::env::args().skip(1).collect())?;
    if o.help {
        print!("{USAGE}");
        return Ok(0);
    }
    if o.force && o.skip {
        return Err("--force and --skip-existing are mutually exclusive".into());
    }
    let kit = Kit::load(Kit::locate()?)?;
    if let Some(dir) = &o.dir {
        std::env::set_current_dir(dir).map_err(|_| Error(format!("no such directory: {dir}")))?;
    }

    match o.sub.as_deref() {
        Some("status") => {
            engine::status(&kit, o.json)?;
            return Ok(0);
        }
        Some("diff") => {
            engine::diff(&kit, &o.mods)?;
            return Ok(0);
        }
        Some("doctor") => return Ok(if engine::doctor(&kit)? == 0 { 0 } else { 1 }),
        _ => {}
    }

    let root = std::env::current_dir()?;
    let th = Theme::detect();
    if o.list {
        return list(&kit, o.json);
    }
    if o.detect {
        let idx = detect::Index::build(&root);
        let found = detect::Detector::new(&kit, &idx).all();
        if o.json {
            let v: Vec<_> = found.iter().map(|(n, w)| json!({"module": n, "reason": w})).collect();
            println!("{}", serde_json::to_string_pretty(&json!({ "modules": v })).map_err(|e| Error(e.to_string()))?);
        } else {
            for (n, why) in &found {
                if o.why {
                    println!("{n:<16} {why}");
                } else {
                    println!("{n}");
                }
            }
        }
        return Ok(0);
    }

    for m in o.mods.iter().chain(o.remove.iter()) {
        let allowed = matches!(o.sub.as_deref(), Some("set" | "skip" | "include" | "tools" | "subagents")) || kit.get(m).is_some() || (m == PROJECT && o.remove.contains(m));
        if !allowed {
            return Err(Error(format!("unknown module '{m}'. Available: {}", kit.names().join(" "))));
        }
    }

    let interactive = ui::interactive() && !o.yes;
    let manifest = manifest::Manifest::load()?;
    let first = manifest.installed_modules().is_empty();
    let prev = previous_targets()?;
    let mut cfg = resolve_config(&o)?;

    if o.sub.as_deref() == Some("set") {
        return set_value(&kit, &o, cfg);
    }
    if matches!(o.sub.as_deref(), Some("skip" | "include")) {
        return item_command(&kit, &o, cfg);
    }
    if matches!(o.sub.as_deref(), Some("tools" | "subagents")) {
        return tools_command(&kit, &o, cfg, prev);
    }
    if o.edit && !interactive {
        return Err("edit needs a terminal; use add, remove, tools, set, skip, or include instead".into());
    }

    let mut req = Req { install: o.mods.clone(), remove: o.remove.clone(), update: o.update, cfg: cfg.clone(), prev_targets: prev };
    let wants_detect = o.mods.is_empty() && o.remove.is_empty() && !o.update;
    if o.update && o.mods.is_empty() {
        req.install = manifest.installed_modules().into_iter().filter(|m| kit.get(m).is_some()).collect();
        if req.install.is_empty() && o.remove.is_empty() {
            return Err("nothing installed here; run agent-init first".into());
        }
    } else if wants_detect {
        let idx = detect::Index::build(&root);
        let found = detect::Detector::new(&kit, &idx).all();
        if interactive {
            th.banner(&kit);
            println!("  {}\n", th.dim("space: tick / untick    enter: continue    ctrl-c: cancel (nothing is written)"));
            let installed = manifest.installed_modules();
            match ui::wizard(&kit, &found, &installed, &cfg)? {
                None => {
                    println!("cancelled; nothing changed");
                    return Ok(0);
                }
                Some(c) => {
                    req.install = kit.sort(&c.modules);
                    cfg.targets = config::parse_targets(&c.targets.join(","))?;
                    cfg.subagents = c.with_sub;
                    cfg.answers = c.answers;
                    cfg.skip = c.skip;
                    req.remove.extend(c.remove);
                    req.cfg = cfg.clone();
                }
            }
            println!();
            if !o.dry {
                println!("{}", th.bold("Preview (nothing is written yet)"));
                apply(&kit, &o, &req, true, false)?;
                if !ui::confirm("Apply these changes?", true)? {
                    println!("cancelled; nothing changed");
                    return Ok(0);
                }
            }
        } else {
            req.install = found.into_iter().map(|(n, _)| n).collect();
        }
    }

    if !interactive || !wants_detect {
        th.banner(&kit);
    }
    if o.dry {
        println!("[dry-run] no files will be changed");
    }
    let n = apply(&kit, &o, &req, o.dry, interactive)?;
    print_summary(&kit, n, o.dry, first);
    Ok(0)
}

/// `agent-init set [key value]`: show or change a project setting, then re-render the targets.
fn set_value(kit: &Kit, o: &Opts, mut cfg: Config) -> Result<u8> {
    let asks: Vec<&kit::Ask> = kit.modules.iter().flat_map(|m| m.asks.iter()).collect();
    if o.mods.is_empty() {
        for a in &asks {
            let v = cfg.answers.get(&a.key).map(String::as_str).unwrap_or("(unset)");
            println!("{:<18} {:<45} {v}", a.key, a.prompt);
        }
        return Ok(0);
    }
    if o.mods.len() != 2 {
        return Err("usage: agent-init set <key> <value>".into());
    }
    let (key, value) = (&o.mods[0], o.mods[1].trim());
    if !asks.iter().any(|a| &a.key == key) {
        let known: Vec<&str> = asks.iter().map(|a| a.key.as_str()).collect();
        return Err(Error(format!("unknown setting '{key}'. Known: {}", known.join(", "))));
    }
    if value.is_empty() {
        cfg.answers.remove(key);
    } else {
        cfg.answers.insert(key.clone(), value.to_string());
    }
    let prev = cfg.targets.clone();
    let req = Req { install: vec![], remove: vec![], update: false, cfg, prev_targets: prev };
    let n = apply(kit, o, &req, o.dry, false)?;
    print_summary(kit, n, o.dry, false);
    Ok(0)
}

fn list(kit: &Kit, json: bool) -> Result<u8> {
    let manifest = manifest::Manifest::load()?;
    let cfg = Config::load()?;
    let sub_installed = manifest.has_module("claude-agents");
    let names = |v: Vec<std::path::PathBuf>| -> Vec<String> {
        v.iter().map(|p| p.file_stem().unwrap().to_string_lossy().to_string()).collect()
    };
    if json {
        let mods: Vec<_> = kit
            .modules
            .iter()
            .map(|m| {
                json!({
                    "module": m.name,
                    "description": m.description,
                    "installed": Path::new(&format!(".agents/{}/AGENT.md", m.name)).exists(),
                    "agents": names(m.agents()),
                    "skills": m.skills().into_iter().map(|(n, _)| n).collect::<Vec<_>>(),
                    "skipped": cfg.skip.iter().filter(|s| s.starts_with(&format!("{}/", m.name))).cloned().collect::<Vec<_>>(),
                    "asks": m.asks.iter().map(|a| a.key.clone()).collect::<Vec<_>>(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json!({"modules": mods, "subagents_installed": sub_installed, "targets": cfg.targets})).map_err(|e| Error(e.to_string()))?);
        return Ok(0);
    }
    let th = Theme::detect();
    th.banner(kit);
    println!("Kit: {}", kit.dir.display());
    println!("Modules ([x] = installed here):");
    for m in &kit.modules {
        let on = Path::new(&format!(".agents/{}/AGENT.md", m.name)).exists();
        let mark = if th.unicode {
            if on { th.green("●") } else { th.dim("○") }
        } else if on {
            "[x]".to_string()
        } else {
            "[ ]".to_string()
        };
        println!("  {mark} {:<15} {}", th.bold(&m.name), th.dim(&m.description));
        let mark_skipped = |kind: &str, v: Vec<String>| -> Vec<String> {
            v.into_iter()
                .map(|n| if cfg.skip.contains(&format!("{}/{kind}/{n}", m.name)) { th.dim(&format!("{n} (skipped)")) } else { n })
                .collect()
        };
        let agents = mark_skipped("agents", names(m.agents()));
        if !agents.is_empty() {
            println!("        agents: {}", agents.join(" "));
        }
        let skills = mark_skipped("skills", m.skills().into_iter().map(|(n, _)| n).collect());
        if !skills.is_empty() {
            println!("        skills: {}", skills.join(" "));
        }
    }
    let subs = names(kit.subagents());
    println!("Generic subagents (--with-subagents): {}", if sub_installed { "[x]" } else { "[ ]" });
    if !subs.is_empty() {
        println!("        agents: {}", subs.join(" "));
    }
    Ok(0)
}

/// `agent-init skip|include <module/item>...`: leave agents and skills out, or bring them back.
fn item_command(kit: &Kit, o: &Opts, mut cfg: Config) -> Result<u8> {
    if o.mods.is_empty() {
        return Err(Error(format!("usage: agent-init {} <module/item> ...", o.sub.as_deref().unwrap_or("skip"))));
    }
    let manifest = manifest::Manifest::load()?;
    let installed = manifest.installed_modules();
    let mut touched: Vec<String> = Vec::new();
    for spec in &o.mods {
        let id = kit.resolve_item(spec)?;
        let module = id.split('/').next().unwrap_or("").to_string();
        if !installed.contains(&module) {
            return Err(Error(format!("module '{module}' is not installed here; run: agent-init {module}")));
        }
        if o.sub.as_deref() == Some("skip") {
            if !cfg.skip.contains(&id) {
                cfg.skip.push(id);
            }
        } else {
            cfg.skip.retain(|s| s != &id);
        }
        if !touched.contains(&module) {
            touched.push(module);
        }
    }
    cfg.skip.sort();
    let prev = cfg.targets.clone();
    let req = Req { install: touched, remove: vec![], update: false, cfg, prev_targets: prev };
    if o.dry {
        println!("[dry-run] no files will be changed");
    }
    let n = apply(kit, o, &req, o.dry, false)?;
    print_summary(kit, n, o.dry, false);
    Ok(0)
}

/// `agent-init tools [list]` and `agent-init subagents [on|off]`.
fn tools_command(kit: &Kit, o: &Opts, mut cfg: Config, prev: Vec<String>) -> Result<u8> {
    let mut remove: Vec<String> = Vec::new();
    if o.sub.as_deref() == Some("tools") {
        if o.mods.is_empty() {
            println!("writing for: {}", cfg.targets.join(", "));
            println!("available:   {}", config::TARGETS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "));
            return Ok(0);
        }
        cfg.targets = config::parse_targets(&o.mods.join(","))?;
        if cfg.targets.is_empty() {
            return Err("pick at least one tool: claude, codex, copilot, cursor, or all".into());
        }
    } else {
        match o.mods.first().map(String::as_str) {
            None => {
                println!("subagents: {}", if cfg.subagents { "on (code-reviewer)" } else { "off" });
                return Ok(0);
            }
            Some("on") => cfg.subagents = true,
            Some("off") => {
                cfg.subagents = false;
                if manifest::Manifest::load()?.has_module("claude-agents") {
                    remove.push("claude-agents".to_string());
                }
            }
            Some(other) => return Err(Error(format!("subagents takes on or off, not '{other}'"))),
        }
    }
    let req = Req { install: vec![], remove, update: false, cfg, prev_targets: prev };
    if o.dry {
        println!("[dry-run] no files will be changed");
    }
    let n = apply(kit, o, &req, o.dry, false)?;
    print_summary(kit, n, o.dry, false);
    Ok(0)
}

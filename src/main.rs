//! agent-init: bootstrap AI coding-agent rules and subagents into a project.

mod block;
mod detect;
mod engine;
mod kit;
mod manifest;
mod ui;

use engine::Ctx;
use kit::Kit;
use serde_json::json;
use std::path::Path;
use std::process::ExitCode;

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
Usage: agent-init [options] [module ...]
       agent-init status | diff [module ...] | doctor

With no modules, detect them from the project (base is always included).
In a terminal, with no modules given, an interactive picker opens.

Commands:
  status              installed modules, and which files are outdated or modified
  diff [module ...]   show how local files differ from the kit
  doctor              check the manifest and the managed block for problems

Options:
  --list              show modules, which are installed here, and what each ships
  --detect            print the modules auto-detection would choose, then exit
    --why             with --detect: also print the reason for each module
  --dry-run           print what would change; change nothing
  --update            re-copy installed modules (and their agents) from the kit
  --remove <module>   unwire a module, delete .agents/<module>/, delete its unmodified agents
  --with-subagents    also install the generic agents in claude-agents/
  --agents-md         also write AGENTS.md with the block; CLAUDE.md imports @AGENTS.md
  --force             overwrite locally modified files
  --skip-existing     keep locally modified files without asking
  --yes               never open the picker or prompt (local edits are still kept)
  --json              machine-readable output for --detect, --list, and status
  -C <dir>            run in <dir> instead of the current directory
  -h, --help          show this help

Environment: AGENT_KIT_DIR overrides the kit location; NO_COLOR disables colors.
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
    dir: Option<String>,
    remove: Vec<String>,
    mods: Vec<String>,
    sub: Option<String>,
}

fn parse(args: Vec<String>) -> Result<Opts> {
    let mut o = Opts::default();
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
            "-C" => o.dir = Some(it.next().ok_or("-C needs a directory")?),
            s if s.starts_with('-') => return Err(Error(format!("unknown option: {s}\n\n{USAGE}"))),
            s => {
                if o.sub.is_none() && o.mods.is_empty() && matches!(s, "status" | "diff" | "doctor") {
                    o.sub = Some(s.to_string());
                } else {
                    o.mods.push(s.to_string());
                }
            }
        }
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
    with_sub: bool,
    update: bool,
    agents_md: bool,
}

/// Install/remove modules and rewrite the managed block. Returns (changes, kept).
fn apply(kit: &Kit, o: &Opts, req: &Req, dry: bool, interactive: bool) -> Result<(usize, usize)> {
    let mut ctx = Ctx::new(kit, dry, o.force, o.skip, interactive)?;
    let (claude, agents) = (Path::new("CLAUDE.md"), Path::new("AGENTS.md"));
    let sticky = claude.exists() && block::has_import(claude);
    let agents_md = req.agents_md || sticky;
    let block_path = if agents_md { agents } else { claude };

    let mut current = block::modules(claude)?;
    for m in block::modules(agents)? {
        if !current.contains(&m) {
            current.push(m);
        }
    }

    for m in &req.install {
        ctx.install_module(m)?;
    }
    if req.with_sub || (req.update && ctx.manifest.has_module("claude-agents")) {
        ctx.install_subagents()?;
    }
    for m in &req.remove {
        ctx.remove_module(m)?;
    }

    let mut finalv = current;
    for m in &req.install {
        if (dry || Path::new(&format!(".agents/{m}/AGENT.md")).exists()) && !finalv.contains(m) {
            finalv.push(m.clone());
        }
    }
    finalv.retain(|m| !req.remove.contains(m));
    let lines: Vec<String> = kit.sort(&finalv).iter().map(|m| format!("@.agents/{m}/AGENT.md")).collect();

    println!("wiring");
    let st = block::set(block_path, &lines, dry)?;
    if st != block::Status::Unchanged {
        ctx.changes += 1;
    }
    println!("  {}: {}", block_path.display(), st.word());
    if agents_md {
        let st = block::set(claude, &["@AGENTS.md".to_string()], dry)?;
        if st != block::Status::Unchanged {
            ctx.changes += 1;
        }
        println!("  CLAUDE.md: {}", st.word());
    }
    if !dry {
        ctx.manifest.save()?;
    }
    Ok((ctx.changes, ctx.kept))
}

fn report(changes: usize, kept: usize) {
    if changes == 0 {
        println!("nothing to change");
    }
    if kept > 0 {
        println!("{kept} locally modified file(s) kept; see diffs above");
    }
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
        if kit.get(m).is_none() {
            return Err(Error(format!("unknown module '{m}'. Available: {}", kit.names().join(" "))));
        }
    }

    let interactive = ui::interactive() && !o.yes;
    let manifest = manifest::Manifest::load()?;
    let sticky = Path::new("CLAUDE.md").exists() && block::has_import(Path::new("CLAUDE.md"));
    let mut req = Req {
        install: o.mods.clone(),
        remove: o.remove.clone(),
        with_sub: o.with_sub,
        update: o.update,
        agents_md: o.agents_md,
    };

    let wizard = interactive && o.mods.is_empty() && !o.update && o.remove.is_empty();
    if o.mods.is_empty() && o.remove.is_empty() || o.update && o.mods.is_empty() {
        if o.update {
            req.install = manifest.installed_modules();
            if req.install.is_empty() && o.remove.is_empty() {
                return Err("nothing installed here; run agent-init first".into());
            }
        } else if wizard {
            let idx = detect::Index::build(&root);
            let found = detect::Detector::new(&kit, &idx).all();
            let installed = manifest.installed_modules();
            let sub = manifest.has_module("claude-agents");
            let ask_md = !(o.agents_md || sticky);
            match ui::wizard(&kit, &found, &installed, sub || o.with_sub, o.agents_md || sticky, ask_md)? {
                None => {
                    println!("cancelled; nothing changed");
                    return Ok(0);
                }
                Some(c) => {
                    req.install = kit.sort(&c.modules);
                    req.with_sub = c.with_sub;
                    req.agents_md = c.agents_md;
                }
            }
            println!();
            if !o.dry {
                println!("Preview (nothing is written yet):");
                apply(&kit, &o, &req, true, false)?;
                if !ui::confirm("Apply these changes?", true)? {
                    println!("cancelled; nothing changed");
                    return Ok(0);
                }
                println!();
            }
        } else {
            let idx = detect::Index::build(&root);
            req.install = detect::Detector::new(&kit, &idx).all().into_iter().map(|(n, _)| n).collect();
        }
    }

    if o.dry {
        println!("[dry-run] no files will be changed");
    }
    let (changes, kept) = apply(&kit, &o, &req, o.dry, interactive)?;
    report(changes, kept);
    Ok(0)
}

fn list(kit: &Kit, json: bool) -> Result<u8> {
    let manifest = manifest::Manifest::load()?;
    let sub_installed = manifest.has_module("claude-agents");
    if json {
        let mods: Vec<_> = kit
            .modules
            .iter()
            .map(|m| {
                json!({
                    "module": m.name,
                    "description": m.description,
                    "installed": Path::new(&format!(".agents/{}/AGENT.md", m.name)).exists(),
                    "agents": m.agents().iter().map(|p| p.file_stem().unwrap().to_string_lossy().to_string()).collect::<Vec<_>>(),
                    "skills": m.skills().into_iter().map(|(n, _)| n).collect::<Vec<_>>(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json!({"modules": mods, "subagents_installed": sub_installed})).map_err(|e| Error(e.to_string()))?);
        return Ok(0);
    }
    let color = ui::color_on();
    println!("Kit: {}", kit.dir.display());
    println!("Modules ([x] = installed here):");
    for m in &kit.modules {
        let mark = if Path::new(&format!(".agents/{}/AGENT.md", m.name)).exists() { "[x]" } else { "[ ]" };
        println!("  {mark} {:<15} {}", ui::paint(color, "1", &m.name), m.description);
        let agents: Vec<String> = m.agents().iter().map(|p| p.file_stem().unwrap().to_string_lossy().to_string()).collect();
        if !agents.is_empty() {
            println!("        agents: {}", agents.join(" "));
        }
        let skills: Vec<String> = m.skills().into_iter().map(|(n, _)| n).collect();
        if !skills.is_empty() {
            println!("        skills: {}", skills.join(" "));
        }
    }
    let subs: Vec<String> = kit.subagents().iter().map(|p| p.file_stem().unwrap().to_string_lossy().to_string()).collect();
    println!("Generic subagents (--with-subagents): {}", if sub_installed { "[x]" } else { "[ ]" });
    if !subs.is_empty() {
        println!("        agents: {}", subs.join(" "));
    }
    Ok(0)
}

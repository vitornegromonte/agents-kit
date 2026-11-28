//! Turn installed modules into the instruction files each tool reads.
//!
//! - claude:  CLAUDE.md, managed block of `@.agents/<m>/AGENT.md` imports (or `@AGENTS.md`)
//! - agents:  AGENTS.md (Codex and others), managed block with the rules inlined
//! - copilot: .github/copilot-instructions.md, managed block with the rules inlined
//! - cursor:  .cursor/rules/<module>.mdc, one generated file per module
//!
//! Only Claude Code expands `@imports`, so every other target gets the text itself.
//! The text comes from `.agents/<m>/AGENT.md`, so local edits to a module flow into every target.

use crate::block;
use crate::config::Config;
use crate::engine::Ctx;
use crate::kit::Kit;
use crate::Result;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Pseudo-module holding the project's answers (test command, library package, ...).
pub const PROJECT: &str = "project";
const HEADER: &str = "<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under \"Project notes\". -->";

fn strip_header(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.lines().collect();
    while lines.first().map(|l| l.trim().is_empty() || l.starts_with("<!-- Managed by agent-kit")).unwrap_or(false) {
        lines.remove(0);
    }
    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

/// Rules of a module as inlined text: the installed copy, or the kit copy when not installed yet.
pub fn module_text(kit: &Kit, name: &str) -> Option<String> {
    let raw = fs::read_to_string(format!(".agents/{name}/AGENT.md"))
        .ok()
        .or_else(|| kit.get(name).and_then(|m| fs::read_to_string(m.dir.join("AGENT.md")).ok()))?;
    Some(strip_header(&raw))
}

/// Content of `.agents/project/AGENT.md`, or None when no answer applies.
pub fn project_md(kit: &Kit, modules: &[String], answers: &BTreeMap<String, String>) -> Option<String> {
    let mut items: Vec<(String, String)> = Vec::new();
    for m in modules {
        if let Some(module) = kit.get(m) {
            for a in &module.asks {
                if let Some(v) = answers.get(&a.key).filter(|v| !v.trim().is_empty()) {
                    if !items.iter().any(|(p, _)| p == &a.prompt) {
                        items.push((a.prompt.clone(), v.trim().to_string()));
                    }
                }
            }
        }
    }
    if items.is_empty() {
        return None;
    }
    let mut s = format!("{HEADER}\n\n# Project settings\n\nValues for this project. Rules call them \"the project's ...\". Change one with `agent-init set <key> <value>`.\n\n");
    for (prompt, v) in items {
        s.push_str(&format!("- {prompt}: `{v}`\n"));
    }
    Some(s)
}

fn inline_lines(kit: &Kit, modules: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in modules {
        let Some(text) = module_text(kit, m) else { continue };
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(format!("<!-- agent-kit:module {m} -->"));
        out.extend(text.lines().map(str::to_string));
    }
    out
}

fn cursor_file(kit: &Kit, module: &str, text: &str) -> String {
    let desc = kit
        .get(module)
        .map(|m| m.description.clone())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "Project-specific settings".to_string());
    format!("---\ndescription: {}\nalwaysApply: true\n---\n\n{text}", desc.replace('\n', " "))
}

fn write_block(ctx: &mut Ctx, path: &str, lines: &[String], header: &str) -> Result<()> {
    let st = block::set(Path::new(path), lines, ctx.dry, header)?;
    if st != block::Status::Unchanged {
        ctx.n.wiring += 1;
    }
    if ctx.th.unicode {
        match st {
            block::Status::Created => ctx.th.action(ctx.dry, "install", "green", path),
            block::Status::Appended | block::Status::Updated => ctx.th.action(ctx.dry, "update", "cyan", path),
            block::Status::Unchanged => {}
        }
    } else {
        println!("  {path}: {}", st.word());
    }
    Ok(())
}

/// Write every configured target for `modules` (already in display order).
pub fn write_targets(ctx: &mut Ctx, cfg: &Config, modules: &[String]) -> Result<()> {
    let kit = ctx.kit;
    ctx.th.section("wiring", "targets");
    let inline = inline_lines(kit, modules);
    if cfg.has("agents") {
        write_block(ctx, "AGENTS.md", &inline, "# Project instructions")?;
    }
    if cfg.has("claude") {
        let lines: Vec<String> = if cfg.has("agents") {
            vec!["@AGENTS.md".to_string()]
        } else {
            modules.iter().map(|m| format!("@.agents/{m}/AGENT.md")).collect()
        };
        write_block(ctx, "CLAUDE.md", &lines, "# Project instructions")?;
    }
    if cfg.has("copilot") {
        write_block(ctx, ".github/copilot-instructions.md", &inline, "# Copilot instructions")?;
    }
    if cfg.has("cursor") {
        for m in modules {
            if let Some(text) = module_text(kit, m) {
                let content = cursor_file(kit, m, &text);
                ctx.install_bytes(content.as_bytes(), &format!(".cursor/rules/{m}.mdc"), m)?;
            }
        }
    }
    Ok(())
}

/// Undo one target: cut its managed block (deleting a file that only held it) or its generated files.
pub fn drop_target(ctx: &mut Ctx, target: &str) -> Result<()> {
    let file = match target {
        "claude" => "CLAUDE.md",
        "agents" => "AGENTS.md",
        "copilot" => ".github/copilot-instructions.md",
        "cursor" => {
            ctx.th.section("drop", "cursor");
            return ctx.remove_matching(".cursor/rules/");
        }
        _ => return Ok(()),
    };
    match block::remove(Path::new(file), ctx.dry)? {
        block::Removal::NotFound => {}
        block::Removal::Removed => {
            ctx.th.section("drop", target);
            ctx.th.action(ctx.dry, "delete", "red", &format!("{file} (managed block; your notes stay)"));
            ctx.n.removed += 1;
        }
        block::Removal::Deleted => {
            ctx.th.section("drop", target);
            ctx.th.action(ctx.dry, "delete", "red", file);
            ctx.n.removed += 1;
        }
    }
    Ok(())
}

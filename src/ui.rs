//! Terminal output: colors, diffs, prompts, and the interactive wizard.

use crate::kit::Kit;
use crate::Result;
use inquire::{Confirm, InquireError, MultiSelect};
use similar::TextDiff;
use std::fmt;
use std::io::{self, BufRead, IsTerminal, Write};

pub fn color_on() -> bool {
    io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

pub fn paint(on: bool, code: &str, text: &str) -> String {
    if on {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// Unified diff (`old` -> `new`), indented, colored when `on`.
pub fn print_diff(old: &[u8], new: &[u8], old_label: &str, new_label: &str, on: bool) {
    let (o, n) = (String::from_utf8_lossy(old), String::from_utf8_lossy(new));
    let diff = TextDiff::from_lines(o.as_ref(), n.as_ref());
    let text = diff.unified_diff().context_radius(3).header(old_label, new_label).to_string();
    for line in text.lines() {
        let code = match line.chars().next() {
            Some('+') if !line.starts_with("+++") => "32",
            Some('-') if !line.starts_with("---") => "31",
            Some('@') => "36",
            _ => "2",
        };
        println!("    {}", paint(on, code, line));
    }
}

/// Ask a y/N/a/s question on stdin. `a` = yes to all, `s` = skip all.
pub enum Answer {
    Yes,
    No,
    AllYes,
    AllSkip,
}

pub fn ask_overwrite(path: &str) -> Answer {
    print!("  Overwrite {path} with the kit version? [y/N/a(ll)/s(kip all)] ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_err() {
        return Answer::No;
    }
    match line.trim().to_lowercase().as_str() {
        "y" | "yes" => Answer::Yes,
        "a" | "all" => Answer::AllYes,
        "s" | "skip" => Answer::AllSkip,
        _ => Answer::No,
    }
}

pub struct Choice {
    pub modules: Vec<String>,
    pub with_sub: bool,
    pub agents_md: bool,
}

struct Opt {
    name: String,
    label: String,
}

impl fmt::Display for Opt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label)
    }
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>())
    }
}

fn canceled(e: &InquireError) -> bool {
    matches!(e, InquireError::OperationCanceled | InquireError::OperationInterrupted)
}

/// Interactive module picker. Ok(None) when the user cancels.
pub fn wizard(
    kit: &Kit,
    detected: &[(String, String)],
    installed: &[String],
    sub_installed: bool,
    agents_md_default: bool,
    ask_agents_md: bool,
) -> Result<Option<Choice>> {
    let opts: Vec<Opt> = kit
        .modules
        .iter()
        .map(|m| {
            let mut label = format!("{:<15} {}", m.name, trunc(&m.description, 28));
            if installed.contains(&m.name) {
                label.push_str(" (installed)");
            }
            if let Some((_, why)) = detected.iter().find(|(n, _)| n == &m.name) {
                label.push_str(&format!(" <- {why}"));
            }
            let label = trunc(&label, 70);
            Opt { name: m.name.clone(), label }
        })
        .collect();
    let defaults: Vec<usize> = opts
        .iter()
        .enumerate()
        .filter(|(_, o)| detected.iter().any(|(n, _)| n == &o.name) || installed.contains(&o.name))
        .map(|(i, _)| i)
        .collect();
    let picked = match MultiSelect::new("Modules to install", opts)
        .with_default(&defaults)
        .with_page_size(16)
        .with_help_message("space: toggle, type to filter, enter: confirm. Detected modules are pre-selected.")
        .prompt()
    {
        Ok(v) => v,
        Err(e) if canceled(&e) => return Ok(None),
        Err(e) => return Err(format!("prompt failed: {e}").into()),
    };
    let mut modules: Vec<String> = picked.into_iter().map(|o| o.name).collect();

    let mut missing: Vec<String> = Vec::new();
    for n in &modules {
        if let Some(m) = kit.get(n) {
            for i in &m.implies {
                if kit.get(i).is_some() && !modules.contains(i) && !missing.contains(i) {
                    missing.push(i.clone());
                }
            }
        }
    }
    if !missing.is_empty() {
        let msg = format!("Your selection works best with: {}. Add them?", missing.join(", "));
        match Confirm::new(&msg).with_default(true).prompt() {
            Ok(true) => modules.extend(missing),
            Ok(false) => {}
            Err(e) if canceled(&e) => return Ok(None),
            Err(e) => return Err(format!("prompt failed: {e}").into()),
        }
    }

    let ask = |msg: &str, default: bool| -> Result<Option<bool>> {
        match Confirm::new(msg).with_default(default).prompt() {
            Ok(v) => Ok(Some(v)),
            Err(e) if canceled(&e) => Ok(None),
            Err(e) => Err(format!("prompt failed: {e}").into()),
        }
    };
    let Some(with_sub) = ask("Install the generic code-reviewer subagent?", sub_installed)? else { return Ok(None) };
    let agents_md = if ask_agents_md {
        let Some(v) = ask("Also write AGENTS.md (Codex/Cursor); CLAUDE.md will import it?", agents_md_default)? else {
            return Ok(None);
        };
        v
    } else {
        agents_md_default
    };
    Ok(Some(Choice { modules, with_sub, agents_md }))
}

pub fn confirm(msg: &str, default: bool) -> Result<bool> {
    match Confirm::new(msg).with_default(default).prompt() {
        Ok(v) => Ok(v),
        Err(e) if canceled(&e) => Ok(false),
        Err(e) => Err(format!("prompt failed: {e}").into()),
    }
}

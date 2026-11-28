//! Terminal output: theme, diffs, prompts, and the interactive wizard.
//! Plain ASCII without colors when stdout is not a terminal, so output stays greppable.

use crate::config::{Config, TARGETS};
use crate::kit::Kit;
use crate::Result;
use inquire::ui::{Color, RenderConfig, StyleSheet, Styled};
use inquire::{Confirm, InquireError, MultiSelect, Select, Text};
use similar::TextDiff;
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufRead, IsTerminal, Write};

const ART: &str = r#"                            _            _         _  _
  __ _   __ _   ___  _ __  | |_         (_) _ __  (_)| |_
 / _` | / _` | / _ \| '_ \ | __| _____  | || '_ \ | || __|
| (_| || (_| ||  __/| | | || |_ |_____| | || | | || || |_
 \__,_| \__, | \___||_| |_| \__|        |_||_| |_||_| \__|
        |___/"#;

#[derive(Clone, Copy)]
pub struct Theme {
    pub color: bool,
    pub unicode: bool,
}

impl Theme {
    pub fn detect() -> Theme {
        let tty = io::stdout().is_terminal();
        let dumb = std::env::var("TERM").map(|t| t == "dumb").unwrap_or(false);
        Theme { color: tty && std::env::var_os("NO_COLOR").is_none() && !dumb, unicode: tty && !dumb }
    }

    pub fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
    pub fn bold(&self, t: &str) -> String { self.paint("1", t) }
    pub fn dim(&self, t: &str) -> String { self.paint("2", t) }
    pub fn green(&self, t: &str) -> String { self.paint("32", t) }
    pub fn red(&self, t: &str) -> String { self.paint("31", t) }
    pub fn yellow(&self, t: &str) -> String { self.paint("33", t) }
    pub fn cyan(&self, t: &str) -> String { self.paint("36", t) }

    /// A symbol in a terminal, nothing otherwise.
    pub fn sym<'a>(&self, unicode: &'a str) -> &'a str {
        if self.unicode { unicode } else { "" }
    }

    pub fn banner(&self, kit: &Kit) {
        if !self.unicode {
            return;
        }
        let info = format!("v{} · kit {}", env!("CARGO_PKG_VERSION"), kit.dir.display());
        if std::env::var_os("AGENT_INIT_NO_ART").is_some() {
            println!("\n {} {}  {}", self.cyan("▌"), self.bold("agent-init"), self.dim(&info));
            return;
        }
        println!();
        for (line, shade) in ART.lines().zip([51u8, 45, 39, 33, 27, 63]) {
            if self.color {
                println!("  \x1b[38;5;{shade}m{line}\x1b[0m");
            } else {
                println!("  {line}");
            }
        }
        println!("  {}", self.dim("rules and subagents for your AI coding agents"));
        println!("  {}\n", self.dim(&info));
    }

    /// Section line such as "module python".
    pub fn section(&self, kind: &str, name: &str) {
        if self.unicode {
            println!("\n {} {} {}", self.cyan("▸"), self.dim(kind), self.bold(name));
        } else {
            println!("{kind} {name}");
        }
    }

    /// One action line. `tone`: green/cyan/magenta/yellow/red.
    pub fn action(&self, dry: bool, verb: &str, tone: &str, path: &str) {
        if self.unicode {
            let icon = match verb {
                "install" => "+",
                "update" => "↑",
                "merge" => "⇄",
                "overwrite" => "!",
                "delete" => "−",
                _ => "•",
            };
            let v = format!("{}{verb}", if dry { "would " } else { "" });
            let code = match tone { "green" => "32", "cyan" => "36", "magenta" => "35", "yellow" => "33", _ => "31" };
            println!("   {} {} {}", self.paint(code, icon), self.paint(code, &format!("{v:<15}")), self.dim(path));
        } else if dry {
            println!("  would {verb} {path}");
        } else {
            println!("  {verb} {path}");
        }
    }
}

pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// Unified diff (`old` -> `new`), indented, colored when the theme allows.
pub fn print_diff(old: &[u8], new: &[u8], old_label: &str, new_label: &str, th: &Theme) {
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
        println!("    {}", th.paint(code, line));
    }
}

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
    /// installed modules the user unticked
    pub remove: Vec<String>,
    pub with_sub: bool,
    pub targets: Vec<String>,
    pub answers: BTreeMap<String, String>,
    pub skip: Vec<String>,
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

fn width() -> usize {
    std::env::var("COLUMNS").ok().and_then(|c| c.parse::<usize>().ok()).unwrap_or(80).saturating_sub(10).clamp(50, 110)
}

fn canceled(e: &InquireError) -> bool {
    matches!(e, InquireError::OperationCanceled | InquireError::OperationInterrupted)
}

fn fail(e: InquireError) -> crate::Error {
    crate::Error(format!("prompt failed: {e}"))
}

fn render_config() -> RenderConfig<'static> {
    let accent = Color::LightCyan;
    RenderConfig::default_colored()
        .with_prompt_prefix(Styled::new("▸").with_fg(accent))
        .with_answered_prompt_prefix(Styled::new("✓").with_fg(Color::LightGreen))
        .with_highlighted_option_prefix(Styled::new("›").with_fg(accent))
        .with_selected_checkbox(Styled::new("◉").with_fg(Color::LightGreen))
        .with_unselected_checkbox(Styled::new("○").with_fg(Color::DarkGrey))
        .with_answer(StyleSheet::new().with_fg(accent))
        .with_help_message(StyleSheet::new().with_fg(Color::DarkGrey))
}

fn ask<T>(r: std::result::Result<T, InquireError>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if canceled(&e) => Ok(None),
        Err(e) => Err(fail(e)),
    }
}

struct St {
    modules: Vec<String>,
    targets: Vec<String>,
    answers: BTreeMap<String, String>,
    with_sub: bool,
    skip: Vec<String>,
}

/// Pick modules. `first`: start from detected + installed; otherwise from the current choice.
fn step_modules(kit: &Kit, detected: &[(String, String)], installed: &[String], st: &mut St, first: bool) -> Result<bool> {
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
            Opt { name: m.name.clone(), label: trunc(&label, width()) }
        })
        .collect();
    let defaults: Vec<usize> = opts
        .iter()
        .enumerate()
        .filter(|(_, o)| {
            if first {
                detected.iter().any(|(n, _)| n == &o.name) || installed.contains(&o.name)
            } else {
                st.modules.contains(&o.name)
            }
        })
        .map(|(i, _)| i)
        .collect();
    let fmt = |v: &[inquire::list_option::ListOption<&Opt>]| {
        format!("{} modules: {}", v.len(), v.iter().map(|o| o.value.name.as_str()).collect::<Vec<_>>().join(", "))
    };
    let Some(picked) = ask(MultiSelect::new("Modules", opts)
        .with_formatter(&fmt)
        .with_default(&defaults)
        .with_page_size(16)
        .with_help_message("space: tick/untick · enter: continue · type: filter · unticking an installed module removes it")
        .prompt())?
    else {
        return Ok(false);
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
        match ask(Confirm::new(&msg).with_default(true).prompt())? {
            Some(true) => modules.extend(missing),
            Some(false) => {}
            None => return Ok(false),
        }
    }
    st.modules = kit.sort(&modules);
    Ok(true)
}

fn step_targets(st: &mut St) -> Result<bool> {
    let topts: Vec<Opt> = TARGETS.iter().map(|(n, d)| Opt { name: n.to_string(), label: format!("{n:<8} {d}") }).collect();
    let tdefaults: Vec<usize> = topts.iter().enumerate().filter(|(_, o)| st.targets.contains(&o.name)).map(|(i, _)| i).collect();
    let fmt = |v: &[inquire::list_option::ListOption<&Opt>]| {
        v.iter().map(|o| o.value.name.as_str()).collect::<Vec<_>>().join(", ")
    };
    let Some(v) = ask(MultiSelect::new("Write instructions for", topts)
        .with_formatter(&fmt)
        .with_default(&tdefaults)
        .with_help_message("space: tick/untick · enter: continue · unticking a tool removes its generated files")
        .prompt())?
    else {
        return Ok(false);
    };
    st.targets = v.into_iter().map(|o| o.name).collect();
    Ok(true)
}

fn step_settings(kit: &Kit, st: &mut St, only_missing: bool) -> Result<bool> {
    let mut keys: Vec<(String, String, String)> = Vec::new();
    for n in &st.modules {
        if let Some(m) = kit.get(n) {
            for a in &m.asks {
                if !keys.iter().any(|(k, _, _)| k == &a.key) {
                    keys.push((a.key.clone(), a.prompt.clone(), a.default.clone()));
                }
            }
        }
    }
    for (key, prompt, default) in keys {
        if only_missing && st.answers.contains_key(&key) {
            continue;
        }
        let start = st.answers.get(&key).cloned().unwrap_or(default);
        let Some(v) = ask(Text::new(&prompt).with_default(&start).with_help_message("empty skips").prompt())? else {
            return Ok(false);
        };
        if v.trim().is_empty() {
            st.answers.remove(&key);
        } else {
            st.answers.insert(key, v.trim().to_string());
        }
    }
    Ok(true)
}

/// Choose agents and skills one by one for modules that ship several.
fn step_items(kit: &Kit, st: &mut St) -> Result<bool> {
    for name in st.modules.clone() {
        let Some(m) = kit.get(&name) else { continue };
        let items = m.items();
        if items.is_empty() {
            continue;
        }
        let opts: Vec<Opt> = items
            .iter()
            .map(|(k, n)| Opt { name: format!("{name}/{k}/{n}"), label: format!("{:<6} {n}", k.trim_end_matches('s')) })
            .collect();
        let defaults: Vec<usize> = opts.iter().enumerate().filter(|(_, o)| !st.skip.contains(&o.name)).map(|(i, _)| i).collect();
        let fmt = |v: &[inquire::list_option::ListOption<&Opt>]| format!("{} of {} kept", v.len(), items.len());
        let Some(kept) = ask(MultiSelect::new(&format!("{name}: agents and skills"), opts)
            .with_formatter(&fmt)
            .with_default(&defaults)
            .with_page_size(14)
            .with_help_message("space: tick/untick · unticked items are removed if unedited and stay out on updates")
            .prompt())?
        else {
            return Ok(false);
        };
        let kept: Vec<String> = kept.into_iter().map(|o| o.name).collect();
        let prefix = format!("{name}/");
        st.skip.retain(|s| !s.starts_with(&prefix));
        for (k, n) in &items {
            let id = format!("{name}/{k}/{n}");
            if !kept.contains(&id) {
                st.skip.push(id);
            }
        }
    }
    for w in kit.uses_warnings(&st.skip, &st.modules) {
        println!("  warning: {w}");
    }
    Ok(true)
}

fn step_sub(st: &mut St) -> Result<bool> {
    match ask(Confirm::new("Install the generic code-reviewer subagent?").with_default(st.with_sub).prompt())? {
        Some(v) => {
            st.with_sub = v;
            Ok(true)
        }
        None => Ok(false),
    }
}

#[derive(Clone, Copy)]
enum Act {
    Apply,
    Modules,
    Targets,
    Settings,
    Items,
    Sub,
    Cancel,
}

struct ActOpt(Act, &'static str);

impl fmt::Display for ActOpt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.1)
    }
}

fn removals(st: &St, installed: &[String]) -> Vec<String> {
    installed
        .iter()
        .filter(|m| !st.modules.contains(m) && m.as_str() != "project" && m.as_str() != "claude-agents")
        .cloned()
        .collect()
}

fn print_review(kit: &Kit, st: &St, installed: &[String]) {
    let th = Theme::detect();
    let row = |k: &str, v: String| println!("   {} {v}", th.dim(&format!("{k:<10}")));
    println!("\n {} {}", th.cyan(th.sym("▸")), th.bold("Review"));
    row("Modules", st.modules.join(", "));
    let gone = removals(st, installed);
    if !gone.is_empty() {
        row("Remove", th.red(&gone.join(", ")));
    }
    row("Tools", st.targets.join(", "));
    let settings: Vec<String> = st.answers.iter().map(|(k, v)| format!("{k}={v}")).collect();
    row("Settings", if settings.is_empty() { th.dim("none") } else { settings.join(", ") });
    if !st.skip.is_empty() {
        row("Skipped", st.skip.join(", "));
    }
    row("Subagents", if st.with_sub { "code-reviewer".to_string() } else { th.dim("none") });
    for w in kit.uses_warnings(&st.skip, &st.modules) {
        println!("   {} {w}", th.yellow(th.sym("!")));
    }
    println!();
}

/// Interactive setup with a review screen that lets any answer be edited. Ok(None) on cancel.
pub fn wizard(kit: &Kit, detected: &[(String, String)], installed: &[String], cfg: &Config) -> Result<Option<Choice>> {
    inquire::set_global_render_config(render_config());
    let mut st = St {
        modules: vec![],
        targets: if cfg.targets.is_empty() { vec!["claude".to_string()] } else { cfg.targets.clone() },
        answers: cfg.answers.clone(),
        with_sub: cfg.subagents,
        skip: cfg.skip.clone(),
    };
    if !step_modules(kit, detected, installed, &mut st, true)? || !step_targets(&mut st)? || !step_settings(kit, &mut st, false)? {
        return Ok(None);
    }
    match ask(Confirm::new("Pick agents and skills one by one?").with_default(false).prompt())? {
        Some(true) => {
            if !step_items(kit, &mut st)? {
                return Ok(None);
            }
        }
        Some(false) => {}
        None => return Ok(None),
    }
    if !step_sub(&mut st)? {
        return Ok(None);
    }
    loop {
        print_review(kit, &st, installed);
        let menu = vec![
            ActOpt(Act::Apply, "Apply"),
            ActOpt(Act::Modules, "Edit modules"),
            ActOpt(Act::Targets, "Edit tools (Claude, Codex, Copilot, Cursor)"),
            ActOpt(Act::Settings, "Edit settings"),
            ActOpt(Act::Items, "Edit agents and skills"),
            ActOpt(Act::Sub, "Edit subagents"),
            ActOpt(Act::Cancel, "Cancel"),
        ];
        let Some(choice) = ask(Select::new("What next?", menu).prompt())? else { return Ok(None) };
        let ok = match choice.0 {
            Act::Apply => break,
            Act::Cancel => return Ok(None),
            Act::Modules => step_modules(kit, detected, installed, &mut st, false)? && step_settings(kit, &mut st, true)?,
            Act::Targets => step_targets(&mut st)?,
            Act::Settings => step_settings(kit, &mut st, false)?,
            Act::Items => step_items(kit, &mut st)?,
            Act::Sub => step_sub(&mut st)?,
        };
        if !ok {
            return Ok(None);
        }
    }
    let remove = removals(&st, installed);
    Ok(Some(Choice { modules: st.modules, remove, with_sub: st.with_sub, targets: st.targets, answers: st.answers, skip: st.skip }))
}

pub fn confirm(msg: &str, default: bool) -> Result<bool> {
    match Confirm::new(msg).with_default(default).prompt() {
        Ok(v) => Ok(v),
        Err(e) if canceled(&e) => Ok(false),
        Err(e) => Err(fail(e)),
    }
}

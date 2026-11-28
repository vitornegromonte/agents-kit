//! The managed block in CLAUDE.md / AGENTS.md. Bytes outside the markers are never touched.

use crate::Result;
use std::fs;
use std::path::Path;

const START: &[u8] = b"<!-- agent-kit:start -->";
const END: &[u8] = b"<!-- agent-kit:end -->";

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Status {
    Created,
    Appended,
    Updated,
    Unchanged,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Created => "created",
            Status::Appended => "appended",
            Status::Updated => "updated",
            Status::Unchanged => "unchanged",
        }
    }
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > hay.len() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(d) => Ok(Some(d)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Byte range between the markers, if a block exists.
fn span(data: &[u8], path: &Path) -> Result<Option<(usize, usize)>> {
    match find(data, START, 0) {
        None => {
            if find(data, END, 0).is_some() {
                return Err(format!("{} has an end marker without a start marker", path.display()).into());
            }
            Ok(None)
        }
        Some(s) => {
            let from = s + START.len();
            match find(data, END, from) {
                None => Err(format!("{} has a start marker without an end marker", path.display()).into()),
                Some(e) => Ok(Some((from, e))),
            }
        }
    }
}

pub fn block_lines(path: &Path) -> Result<Vec<String>> {
    let Some(data) = read(path)? else { return Ok(vec![]) };
    let Some((s, e)) = span(&data, path)? else { return Ok(vec![]) };
    Ok(String::from_utf8_lossy(&data[s..e]).lines().map(str::to_string).collect())
}

/// Module names referenced as `@.agents/<name>/AGENT.md` inside the block.
pub fn modules(path: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for line in block_lines(path)? {
        let l = line.trim_end();
        if let Some(name) = l.strip_prefix("<!-- agent-kit:module ").and_then(|r| r.strip_suffix(" -->")) {
            out.push(name.to_string());
            continue;
        }
        if let Some(rest) = l.strip_prefix("@.agents/") {
            if let Some(name) = rest.strip_suffix("/AGENT.md") {
                if !name.is_empty() && !name.contains('/') && !name.contains(char::is_whitespace) {
                    out.push(name.to_string());
                }
            }
        }
    }
    Ok(out)
}

pub fn has_import(path: &Path) -> bool {
    block_lines(path)
        .map(|ls| ls.iter().any(|l| l.trim() == "@AGENTS.md"))
        .unwrap_or(false)
}

/// Create, append, or replace the block with `lines`. Writes nothing when `dry`.
pub fn set(path: &Path, lines: &[String], dry: bool, header: &str) -> Result<Status> {
    let mut inner: Vec<u8> = vec![b'\n'];
    if !lines.is_empty() {
        inner.extend(lines.join("\n").as_bytes());
        inner.push(b'\n');
    }
    let data = read(path)?;
    let (new, status) = match &data {
        None => {
            let mut v = format!("{header}\n\n").into_bytes();
            v.extend(START);
            v.extend(&inner);
            v.extend(END);
            v.extend(b"\n\n## Project notes\n");
            (v, Status::Created)
        }
        Some(d) => match span(d, path)? {
            None => {
                let mut v = d.clone();
                if !v.is_empty() && !v.ends_with(b"\n") {
                    v.push(b'\n');
                }
                if !v.is_empty() {
                    v.push(b'\n');
                }
                v.extend(START);
                v.extend(&inner);
                v.extend(END);
                v.push(b'\n');
                (v, Status::Appended)
            }
            Some((s, e)) => {
                let mut v = d[..s].to_vec();
                v.extend(&inner);
                v.extend(&d[e..]);
                let st = if &v == d { Status::Unchanged } else { Status::Updated };
                (v, st)
            }
        },
    };
    if status != Status::Unchanged && !dry {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let tmp = path.with_extension("agent-kit-tmp");
        fs::write(&tmp, &new)?;
        if data.is_some() {
            if let Ok(meta) = fs::metadata(path) {
                let _ = fs::set_permissions(&tmp, meta.permissions());
            }
        }
        fs::rename(&tmp, path)?;
    }
    Ok(status)
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Removal {
    NotFound,
    /// the managed block was cut out; the rest of the file stays
    Removed,
    /// nothing but the kit's own headings was left, so the file was deleted
    Deleted,
}

/// Cut the managed block out of `path`. Deletes the file when only kit headings remain.
pub fn remove(path: &Path, dry: bool) -> Result<Removal> {
    let Some(data) = read(path)? else { return Ok(Removal::NotFound) };
    let Some((s, e)) = span(&data, path)? else { return Ok(Removal::NotFound) };
    let start = s - START.len();
    let mut end = e + END.len();
    if data.get(end) == Some(&b'\n') {
        end += 1;
    }
    let mut rest = data[..start].to_vec();
    rest.extend(&data[end..]);
    let text = String::from_utf8_lossy(&rest).to_string();
    let trivial = text.lines().map(str::trim).filter(|l| !l.is_empty()).all(|l| {
        matches!(l, "# Project instructions" | "# Copilot instructions" | "## Project notes")
    });
    if !dry {
        if trivial {
            fs::remove_file(path)?;
        } else {
            fs::write(path, rest)?;
        }
    }
    Ok(if trivial { Removal::Deleted } else { Removal::Removed })
}

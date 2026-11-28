//! Project detection from declarative rules in module.toml, with a reason for every hit.

use crate::kit::{Kit, Rule};
use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::{Regex, RegexBuilder};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use walkdir::WalkDir;

const SKIP: &[&str] = &[
    "node_modules", ".venv", "venv", "target", "build", "dist", ".git", ".agents", ".claude",
    "__pycache__", "site-packages",
];
const PY_DEP_FILES: &[&str] = &[
    "pyproject.toml", "requirements*.txt", "setup.py", "setup.cfg", "Pipfile", "environment.yml",
];

pub struct Entry {
    pub rel: String,
    pub name: String,
    pub is_dir: bool,
}

/// Files and directories of the project: the root plus two levels below it, minus vendored dirs.
pub struct Index {
    pub root: PathBuf,
    pub entries: Vec<Entry>,
}

impl Index {
    pub fn build(root: &Path) -> Index {
        let mut entries = Vec::new();
        let walker = WalkDir::new(root)
            .max_depth(3)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !SKIP.iter().any(|s| e.file_name() == std::ffi::OsStr::new(s)));
        for e in walker.flatten() {
            if e.depth() == 0 {
                continue;
            }
            let rel = e.path().strip_prefix(root).unwrap_or(e.path()).to_string_lossy().to_string();
            entries.push(Entry {
                rel,
                name: e.file_name().to_string_lossy().to_string(),
                is_dir: e.file_type().is_dir(),
            });
        }
        entries.sort_by(|a, b| a.rel.cmp(&b.rel));
        Index { root: root.to_path_buf(), entries }
    }

    fn matcher(globs: &[&str]) -> GlobSet {
        let mut b = GlobSetBuilder::new();
        for g in globs {
            if let Ok(g) = Glob::new(g) {
                b.add(g);
            }
        }
        b.build().unwrap_or_else(|_| GlobSet::empty())
    }

    fn find(&self, globs: &[&str], dir: bool) -> Option<&Entry> {
        let m = Self::matcher(globs);
        self.entries.iter().find(|e| e.is_dir == dir && m.is_match(&e.name))
    }

    fn find_all(&self, globs: &[&str]) -> Vec<&Entry> {
        let m = Self::matcher(globs);
        self.entries.iter().filter(|e| !e.is_dir && m.is_match(&e.name)).collect()
    }

    /// First file among `files` whose content matches `re`.
    fn grep(&self, files: &[&str], re: &Regex) -> Option<&Entry> {
        self.find_all(files).into_iter().find(|e| {
            fs::read(self.root.join(&e.rel))
                .map(|d| re.is_match(&String::from_utf8_lossy(&d)))
                .unwrap_or(false)
        })
    }
}

fn ci(pattern: &str) -> Option<Regex> {
    RegexBuilder::new(pattern).case_insensitive(true).multi_line(true).build().ok()
}

pub struct Detector<'a> {
    kit: &'a Kit,
    idx: &'a Index,
    memo: RefCell<HashMap<String, Option<String>>>,
    visiting: RefCell<HashSet<String>>,
}

impl<'a> Detector<'a> {
    pub fn new(kit: &'a Kit, idx: &'a Index) -> Self {
        Detector { kit, idx, memo: RefCell::new(HashMap::new()), visiting: RefCell::new(HashSet::new()) }
    }

    /// Why this module applies, or None.
    pub fn module(&self, name: &str) -> Option<String> {
        if let Some(r) = self.memo.borrow().get(name) {
            return r.clone();
        }
        if !self.visiting.borrow_mut().insert(name.to_string()) {
            return None; // dependency cycle
        }
        let result = self.eval_module(name);
        self.visiting.borrow_mut().remove(name);
        self.memo.borrow_mut().insert(name.to_string(), result.clone());
        result
    }

    fn eval_module(&self, name: &str) -> Option<String> {
        let m = self.kit.get(name)?;
        if m.always {
            return Some("always included".into());
        }
        for rule in &m.rules {
            if let Some(why) = self.rule(rule) {
                return Some(why);
            }
        }
        if m.rules.is_empty() {
            if let Some(script) = &m.script {
                let ok = Command::new(script)
                    .current_dir(&self.idx.root)
                    .env("AGENT_KIT_DIR", &self.kit.dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if ok {
                    return Some("detect script".into());
                }
            }
        }
        None
    }

    fn rule(&self, r: &Rule) -> Option<String> {
        let mut why: Vec<String> = Vec::new();
        let mut any_field = false;
        for req in &r.requires {
            any_field = true;
            self.module(req)?;
            why.push(format!("{req} detected"));
        }
        if !r.files.is_empty() {
            any_field = true;
            let g: Vec<&str> = r.files.iter().map(String::as_str).collect();
            why.push(format!("found {}", self.idx.find(&g, false)?.rel));
        }
        if !r.and_files.is_empty() {
            any_field = true;
            let g: Vec<&str> = r.and_files.iter().map(String::as_str).collect();
            why.push(format!("and {}", self.idx.find(&g, false)?.rel));
        }
        if !r.dirs.is_empty() {
            any_field = true;
            let g: Vec<&str> = r.dirs.iter().map(String::as_str).collect();
            why.push(format!("found {}/", self.idx.find(&g, true)?.rel));
        }
        if !r.python_deps.is_empty() {
            any_field = true;
            why.push(self.deps(&r.python_deps, PY_DEP_FILES, true)?);
        }
        if !r.node_deps.is_empty() {
            any_field = true;
            why.push(self.deps(&r.node_deps, &["package.json"], false)?);
        }
        if let Some(pat) = &r.grep {
            any_field = true;
            let re = ci(pat)?;
            let files: Vec<&str> = r.grep_files.iter().map(String::as_str).collect();
            let hit = self.idx.grep(&files, &re)?;
            why.push(format!("{} matches /{pat}/", hit.rel));
        }
        any_field.then(|| why.join(", "))
    }

    /// First dependency from `names` found in one of `files` (as a package name, not a substring).
    fn deps(&self, names: &[String], files: &[&str], python: bool) -> Option<String> {
        for n in names {
            let esc = regex::escape(n);
            let pat = if python {
                format!(r"(^|[^A-Za-z0-9_])({esc})([^A-Za-z0-9_-]|$)")
            } else {
                format!(r#""({esc})"\s*:"#)
            };
            let re = ci(&pat)?;
            if let Some(hit) = self.idx.grep(files, &re) {
                return Some(format!("{n} in {}", hit.rel));
            }
        }
        None
    }

    /// All modules that apply, in kit order, with reasons.
    pub fn all(&self) -> Vec<(String, String)> {
        self.kit
            .modules
            .iter()
            .filter_map(|m| self.module(&m.name).map(|why| (m.name.clone(), why)))
            .collect()
    }
}

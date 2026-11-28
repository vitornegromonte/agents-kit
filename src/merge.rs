//! Line-based three-way merge: base -> local and base -> kit edits are combined when they do not touch.

use similar::{DiffOp, TextDiff};

struct Change {
    start: usize,
    end: usize,
    new: Vec<String>,
}

fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

fn changes(base: &[&str], side: &[&str]) -> Vec<Change> {
    TextDiff::from_slices(base, side)
        .ops()
        .iter()
        .filter_map(|op| match *op {
            DiffOp::Equal { .. } => None,
            DiffOp::Delete { old_index, old_len, .. } => {
                Some(Change { start: old_index, end: old_index + old_len, new: vec![] })
            }
            DiffOp::Insert { old_index, new_index, new_len } => Some(Change {
                start: old_index,
                end: old_index,
                new: side[new_index..new_index + new_len].iter().map(|s| s.to_string()).collect(),
            }),
            DiffOp::Replace { old_index, old_len, new_index, new_len } => Some(Change {
                start: old_index,
                end: old_index + old_len,
                new: side[new_index..new_index + new_len].iter().map(|s| s.to_string()).collect(),
            }),
        })
        .collect()
}

/// base text with the side's changes inside `[from, to)` applied
fn apply(base: &[&str], chs: &[&Change], from: usize, to: usize) -> String {
    let mut out = String::new();
    let mut p = from;
    for c in chs {
        out.extend(base[p..c.start].iter().copied());
        for l in &c.new {
            out.push_str(l);
        }
        p = c.end;
    }
    out.extend(base[p..to].iter().copied());
    out
}

/// Merge `local` and `kit`, both derived from `base`. Returns the text and the number of conflicts.
/// Conflicting regions are wrapped in `<<<<<<< local` / `=======` / `>>>>>>> kit` markers.
pub fn merge3(base: &str, local: &str, kit: &str) -> (String, usize) {
    let (b, l, k) = (lines(base), lines(local), lines(kit));
    let (lc, kc) = (changes(&b, &l), changes(&b, &k));
    let (mut li, mut ki, mut pos) = (0, 0, 0);
    let mut out = String::new();
    let mut conflicts = 0;
    while li < lc.len() || ki < kc.len() {
        let next = match (lc.get(li), kc.get(ki)) {
            (Some(a), Some(c)) => a.start.min(c.start),
            (Some(a), None) => a.start,
            (None, Some(c)) => c.start,
            (None, None) => break,
        };
        out.extend(b[pos..next].iter().copied());
        let mut end = next;
        let mut seeded = false;
        let (mut mine, mut theirs): (Vec<&Change>, Vec<&Change>) = (vec![], vec![]);
        loop {
            let mut grew = false;
            if let Some(a) = lc.get(li) {
                if (!seeded && a.start == next) || (seeded && a.start <= end) {
                    end = end.max(a.end);
                    mine.push(a);
                    li += 1;
                    grew = true;
                    seeded = true;
                }
            }
            if let Some(c) = kc.get(ki) {
                if (!seeded && c.start == next) || (seeded && c.start <= end) {
                    end = end.max(c.end);
                    theirs.push(c);
                    ki += 1;
                    grew = true;
                    seeded = true;
                }
            }
            if !grew {
                break;
            }
        }
        let (mt, th) = (apply(&b, &mine, next, end), apply(&b, &theirs, next, end));
        if theirs.is_empty() {
            out.push_str(&mt);
        } else if mine.is_empty() || mt == th {
            out.push_str(&th);
        } else {
            conflicts += 1;
            out.push_str("<<<<<<< local\n");
            out.push_str(&mt);
            if !mt.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("=======\n");
            out.push_str(&th);
            if !th.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(">>>>>>> kit\n");
        }
        pos = end;
    }
    out.extend(b[pos..].iter().copied());
    (out, conflicts)
}

#[cfg(test)]
mod tests {
    use super::merge3;

    #[test]
    fn disjoint_edits_merge() {
        let base = "a\nb\nc\nd\ne\n";
        let (m, c) = merge3(base, "A\nb\nc\nd\ne\n", "a\nb\nc\nd\nE\n");
        assert_eq!((m.as_str(), c), ("A\nb\nc\nd\nE\n", 0));
    }

    #[test]
    fn same_edit_is_not_a_conflict() {
        let (m, c) = merge3("a\nb\n", "a\nX\n", "a\nX\n");
        assert_eq!((m.as_str(), c), ("a\nX\n", 0));
    }

    #[test]
    fn overlapping_edits_conflict() {
        let (m, c) = merge3("a\nb\nc\n", "a\nL\nc\n", "a\nK\nc\n");
        assert_eq!(c, 1);
        assert!(m.contains("<<<<<<< local\nL\n=======\nK\n>>>>>>> kit\n"));
    }

    #[test]
    fn appended_lines_on_one_side_each() {
        let (m, c) = merge3("a\n", "a\nlocal\n", "kit\na\n");
        assert_eq!((m.as_str(), c), ("kit\na\nlocal\n", 0));
    }
}

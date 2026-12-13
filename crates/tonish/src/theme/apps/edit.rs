//! What the edits of the apps' configs share: a line added at the end, and
//! a key set, in a section of an INI-like file or in a file without them.
//! Each changes only the lines it names, and keeps every other byte.

/// `text` with `line` after its last line.
pub(super) fn append(text: &str, line: &str) -> String {
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(line);
    out.push('\n');
    out
}

/// Whether some line of `text`, without its spaces round it, is `line`.
pub(super) fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|l| l.trim() == line)
}

/// The key a line `key = value` sets, without its spaces; none for a
/// comment, a heading or a line without `=`.
pub(super) fn key_of(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.starts_with(['#', ';', '[']) {
        return None;
    }
    line.split_once('=').map(|(k, _)| k.trim())
}

/// The section a line `[name]` opens; none for every other line.
pub(super) fn heading(line: &str) -> Option<&str> {
    let line = line.trim();
    line.strip_prefix('[')?.strip_suffix(']')
}

/// `text` with `line` setting `key` in `section`: in place of the line
/// that sets it there, or after the section's heading where none does, or
/// in a new section at the end where the file has none. Without a section,
/// for a file that has none, as btop's: in place of the line that sets
/// `key`, or at the end.
pub(super) fn set(text: &str, section: Option<&str>, key: &str, line: &str) -> String {
    let mut out = String::with_capacity(text.len() + line.len() + 1);
    let mut inside = section.is_none();
    let mut done = false;
    for each in text.split_inclusive('\n') {
        let bare = each.trim_end_matches(['\n', '\r']);
        if let Some(name) = heading(bare) {
            inside = section == Some(name);
            out.push_str(each);
            if inside && !done {
                // Where the section doesn't set the key, the line goes
                // straight under its heading.
                if !rest_sets(text, &out, key) {
                    push_line(&mut out, line);
                    done = true;
                }
            }
            continue;
        }
        if inside && !done && key_of(bare) == Some(key) {
            out.push_str(line);
            out.push_str(&each[bare.len()..]);
            done = true;
            continue;
        }
        out.push_str(each);
    }
    if done {
        return out;
    }
    match section {
        Some(name) => {
            let mut out = out;
            if !out.is_empty() {
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push('\n');
            }
            out.push_str(&format!("[{name}]\n{line}\n"));
            out
        }
        None => append(&out, line),
    }
}

/// Whether the section whose heading ends `before`, a start of `text`,
/// sets `key` further down, before the next heading.
fn rest_sets(text: &str, before: &str, key: &str) -> bool {
    (text[before.len()..].lines())
        .take_while(|l| heading(l).is_none())
        .any(|l| key_of(l) == Some(key))
}

fn push_line(out: &mut String, line: &str) {
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(line);
    out.push('\n');
}

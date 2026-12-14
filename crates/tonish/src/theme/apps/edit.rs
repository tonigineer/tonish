//! What the edits of the apps' configs share: a line added at the end, and
//! a key set, in a section of an INI-like file or in a file without them,
//! and both taken out again. Each changes only the lines it names, and
//! keeps every other byte.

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
            if inside && !done && !rest_sets(text, &out, key) {
                push_line(&mut out, line);
                done = true;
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

/// `text` without each line that sets `key` to `value` in `section`, or,
/// without a section, in a file that has none, as [`set`] finds it, the
/// value read without its quotes. None where no line does, so that a value
/// the user set in place of tonish's stays.
pub(super) fn unset(text: &str, section: Option<&str>, key: &str, value: &str) -> Option<String> {
    let mut inside = section.is_none();
    let mut found = false;
    let mut out = String::with_capacity(text.len());
    for each in text.split_inclusive('\n') {
        let bare = each.trim_end_matches(['\n', '\r']);
        if let Some(name) = heading(bare) {
            inside = section == Some(name);
        } else if inside && key_of(bare) == Some(key) && value_of(bare) == Some(value) {
            found = true;
            continue;
        }
        out.push_str(each);
    }
    found.then_some(out)
}

/// The value a line `key = value` sets, without its spaces, and without its
/// quotes and what follows them, such as a comment, where it is quoted.
pub(super) fn value_of(line: &str) -> Option<&str> {
    let value = line.split_once('=')?.1.trim();
    for quote in ['"', '\''] {
        if let Some(rest) = value.strip_prefix(quote) {
            return rest.split_once(quote).map(|(inside, _)| inside);
        }
    }
    Some(value)
}

/// `text` without each line that `matches` takes, given without its end,
/// which goes with it. None where it takes none.
pub(super) fn without(text: &str, matches: impl Fn(&str) -> bool) -> Option<String> {
    let mut found = false;
    let out = (text.split_inclusive('\n'))
        .filter(|each| {
            let gone = matches(each.trim_end_matches(['\n', '\r']));
            found |= gone;
            !gone
        })
        .collect();
    found.then_some(out)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A value the user set in place of tonish's stays, as does the key in
    /// another section, a comment, and every other byte.
    #[test]
    fn unset_takes_out_only_a_line_that_still_names_the_value() {
        let text = "[general]\ntheme = \"tonish\"\n\n[color]\ngradient = 1\r\n; theme = \"tonish\"\n\
            theme = 'tonish' ; tonish's\nforeground = red\n";
        let want = "[general]\ntheme = \"tonish\"\n\n[color]\ngradient = 1\r\n; theme = \"tonish\"\n\
            foreground = red\n";
        let unset_theme = |text| unset(text, Some("color"), "theme", "tonish");
        assert_eq!(unset_theme(text).as_deref(), Some(want));
        assert_eq!(unset_theme(want), None);
        assert_eq!(unset_theme("[color]\ntheme = \"nord\"\n"), None);
        assert_eq!(unset_theme("[color]\ntheme = \"tonish-dark\"\n"), None);
        // Without a section, in a file that has none, as btop's, where the
        // last line has no end.
        let btop = "update_ms = 1000\ncolor_theme = tonish";
        let unset_btop = unset(btop, None, "color_theme", "tonish");
        assert_eq!(unset_btop.as_deref(), Some("update_ms = 1000\n"));
        let qt = "[Appearance]\ncolor_scheme_path=/a/b=c.conf\n";
        let unset_qt = unset(qt, Some("Appearance"), "color_scheme_path", "/a/b=c.conf");
        assert_eq!(unset_qt.as_deref(), Some("[Appearance]\n"));
    }

    #[test]
    fn without_takes_out_each_matching_line_with_its_end() {
        let text = "a\r\ninclude x\r\nb\n  include x  \nc\ninclude x";
        let gone = |l: &str| l == "include x" || l == "  include x  ";
        assert_eq!(without(text, gone).as_deref(), Some("a\r\nb\nc\n"));
        assert_eq!(without("a\nb\n", gone), None);
        assert_eq!(without("", gone), None);
    }
}

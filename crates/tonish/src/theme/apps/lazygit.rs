//! lazygit: it reads no file but its own config, so tonish writes its
//! colours into `config.yml` itself, as the `theme` under `gui`, at every
//! change, and leaves the rest of the file as it is. lazygit reads it as it
//! starts.

use std::ops::Range;

use super::{Put, Target};

pub(super) const APP: Target = Target {
    name: "lazygit",
    on: |a| a.lazygit,
    folders: &["lazygit"],
    put,
    take_back,
    reload: None,
    reads_itself: None,
};

const TEMPLATE: &str = include_str!("../../../../../assets/app-colours/lazygit/theme.yml");

fn put(p: &mut Put) {
    let Some(theme) = p.render(TEMPLATE) else {
        return;
    };
    // A config that is missing is left so, as lazygit runs on its own
    // defaults without one.
    p.colours_in(&p.path("lazygit/config.yml"), |text| {
        text.map(|text| themed(text, &theme)).transpose()
    });
}

/// lazygit takes its own colours as it next starts.
fn take_back(p: &mut Put) {
    p.take_out(&p.path("lazygit/config.yml"), |text| {
        Ok(text.map(without_theme).transpose()?.flatten())
    });
}

/// The comment the template opens its theme with, which tells tonish's
/// theme from one of the user's.
fn mark() -> &'static str {
    (TEMPLATE.lines().map(str::trim))
        .find(|l| l.starts_with('#'))
        .expect("the template opens its theme with tonish's comment")
}

/// How far `line` is set in, in spaces.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Whether `line` holds nothing for YAML: blank or a comment.
fn idle(line: &str) -> bool {
    let bare = line.trim();
    bare.is_empty() || bare.starts_with('#')
}

/// Whether `line` is `key:` opening a block, set in `at` spaces; an error
/// where it is `key:` with a value on its line, such as a flow mapping,
/// which these lines can't edit.
fn opens(line: &str, key: &str, at: usize) -> Result<bool, String> {
    if indent(line) != at {
        return Ok(false);
    }
    let Some(rest) = line
        .trim()
        .strip_prefix(key)
        .and_then(|r| r.strip_prefix(':'))
    else {
        return Ok(false);
    };
    let rest = rest.trim();
    if rest.is_empty() || rest.starts_with('#') {
        Ok(true)
    } else {
        Err(format!("its {key} is on one line, which tonish can't edit"))
    }
}

/// The lines after `start` that are set in further than `at`, up to the
/// last of them: the block a key at `start` opens. Idle lines after it are
/// left outside.
fn block_end(lines: &[&str], start: usize, at: usize) -> usize {
    let mut end = start + 1;
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        if idle(line) {
            continue;
        }
        if indent(line) <= at {
            break;
        }
        end = i + 1;
    }
    end
}

/// Where `gui` and its theme are in lazygit's config, by its lines.
struct Gui {
    /// `gui:`'s line.
    line: usize,
    /// The line after its block.
    end: usize,
    /// How far its keys are set in, in spaces.
    indent: usize,
    /// The lines of its theme's block, `theme:` first.
    theme: Option<Range<usize>>,
}

/// Where `gui` and its theme are in `lines`, lazygit's config by its lines;
/// none where it has no `gui`. An error where either is on one line, as
/// [`opens`] refuses it.
fn gui(lines: &[&str]) -> Result<Option<Gui>, String> {
    let mut gui = None;
    for (i, line) in lines.iter().enumerate() {
        if opens(line, "gui", 0)? {
            gui = Some(i);
            break;
        }
    }
    let Some(gui) = gui else {
        return Ok(None);
    };
    let end = block_end(lines, gui, 0);
    let at = (lines[gui + 1..end].iter())
        .find(|l| !idle(l))
        .map_or(2, |l| indent(l));
    let mut theme = None;
    for (i, line) in lines.iter().enumerate().take(end).skip(gui + 1) {
        if opens(line, "theme", at)? {
            theme = Some(i..block_end(lines, i, at));
            break;
        }
    }
    Ok(Some(Gui {
        line: gui,
        end,
        indent: at,
        theme,
    }))
}

/// `text`, lazygit's config, with `theme`, the rendered template, as its
/// `gui`'s theme: in place of the theme it has, else first under `gui`,
/// else in a `gui` of its own at the end. The config is edited by its
/// lines rather than through a YAML parser, which would lose its comments
/// and its layout, and so it takes the block form alone, as lazygit writes
/// it, and refuses the rest.
fn themed(text: &str, theme: &str) -> Result<String, String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let Some(gui) = gui(&lines)? else {
        let block = indented(theme, 2);
        return Ok(super::edit::append(
            text,
            &format!("gui:\n{}", block.trim_end()),
        ));
    };
    let first = gui.line + 1;
    let Range { start, end } = gui.theme.unwrap_or(first..first);
    let mut out: String = lines[..start].concat();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&indented(theme, gui.indent));
    out.push_str(&lines[end..].concat());
    Ok(out)
}

/// `text`, lazygit's config, without the theme under `gui` that tonish's
/// comment opens, and without the `gui:` line too where the theme was all
/// it held, as where tonish added it. None where it has no such theme: one
/// without the comment is the user's, and stays.
fn without_theme(text: &str) -> Result<Option<String>, String> {
    // A config without the comment holds nothing of tonish's, so one in a
    // form these lines can't edit is no error, which every job would warn
    // of while lazygit is switched off.
    if !text.contains(mark()) {
        return Ok(None);
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let Some(gui) = gui(&lines)? else {
        return Ok(None);
    };
    let tonish_s =
        |theme: &Range<usize>| (lines.get(theme.start + 1)).is_some_and(|l| l.trim() == mark());
    let Some(theme) = gui.theme.filter(tonish_s) else {
        return Ok(None);
    };
    // `gui:` with nothing under it is null to YAML, at which lazygit 0.68
    // stops as it starts ("yaml node in path is not a dictionary"). The
    // comments and blank lines it held stay where they are, as YAML takes a
    // comment set in however far.
    let holds_more = (lines[gui.line + 1..theme.start].iter())
        .chain(&lines[theme.end..gui.end])
        .any(|l| !idle(l));
    let kept = (lines.iter().enumerate())
        .filter(|&(i, _)| !theme.contains(&i) && (holds_more || i != gui.line))
        .map(|(_, l)| *l);
    Ok(Some(kept.collect()))
}

/// `block` with every line set in `at` spaces more.
fn indented(block: &str, at: usize) -> String {
    let pad = " ".repeat(at);
    (block.lines())
        .map(|l| {
            if l.is_empty() {
                "\n".to_owned()
            } else {
                format!("{pad}{l}\n")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::{colours, hex};
    use super::*;
    use crate::testing::Folder;

    const THEME: &str = "theme:\n  activeBorderColor:\n    - \"#88c0d0\"\n    - bold\n";

    /// As the user's config has it: `gui` with its theme first and other
    /// keys after it, and keys of its own after `gui`.
    #[test]
    fn lazygit_s_theme_block_is_replaced_and_the_rest_kept() {
        let text = "# lazygit\ngui:\n  theme:\n    activeBorderColor:\n      - \"#8fbcbb\"\n      - bold\n\
            \n    inactiveBorderColor:\n      - \"#727d94\"\n\n  nerdFontsVersion: \"3\"\n  showIcons: true\n\
            git:\n  paging:\n    pager: delta\n";
        let want = "# lazygit\ngui:\n  theme:\n    activeBorderColor:\n      - \"#88c0d0\"\n      - bold\n\
            \n  nerdFontsVersion: \"3\"\n  showIcons: true\ngit:\n  paging:\n    pager: delta\n";
        assert_eq!(themed(text, THEME), Ok(want.into()));
        // Set in four spaces, the theme is too.
        let four = "gui:\n    theme:\n        a: 1\n    showIcons: true\n";
        let want = "gui:\n    theme:\n      activeBorderColor:\n        - \"#88c0d0\"\n        - bold\n    showIcons: true\n";
        assert_eq!(themed(four, THEME), Ok(want.into()));
    }

    /// First under `gui`, or in a `gui` of its own at the end, and each
    /// time the colours change, the theme alone.
    #[test]
    fn lazygit_without_a_theme_block_gets_one_under_gui() {
        let text = "gui:\n  showIcons: true\n";
        let want = format!("gui:\n{}  showIcons: true\n", indented(THEME, 2));
        assert_eq!(themed(text, THEME), Ok(want));
        let without = "git:\n  autoFetch: false";
        let want = format!("git:\n  autoFetch: false\ngui:\n{}", indented(THEME, 2));
        assert_eq!(themed(without, THEME), Ok(want));
        let home = Folder::new("lazygit-theme");
        let config = home.path().join("lazygit/config.yml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, text).unwrap();
        let mut c = colours("Nord");
        let put_in = |c: &super::super::Colours| {
            let mut p = Put::new("lazygit", home.path(), c, "sans-serif");
            put(&mut p);
            (p.wrote, p.edited)
        };
        assert_eq!(put_in(&c), (true, false));
        assert_eq!(put_in(&c), (false, false));
        c.shows_light = true;
        assert_eq!(put_in(&c), (true, false));
        let written = fs::read_to_string(&config).unwrap();
        assert!(written.contains(&hex(&c, "primary")), "{written}");
        assert!(written.ends_with("  showIcons: true\n"), "{written}");
        assert_eq!(written.matches("theme:").count(), 1, "{written}");
    }

    /// A theme or a `gui` in YAML's flow form, which tonish can't edit by
    /// lines, and so leaves as it is.
    #[test]
    fn a_lazygit_theme_on_one_line_is_left_as_it_is() {
        for text in [
            "gui:\n  theme: { activeBorderColor: [green] }\n",
            "gui: { showIcons: true }\n",
        ] {
            assert!(themed(text, THEME).is_err(), "{text}");
        }
        let home = Folder::new("lazygit-flow");
        let config = home.path().join("lazygit/config.yml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, "gui: {}\n").unwrap();
        let c = colours("Nord");
        let mut p = Put::new("lazygit", home.path(), &c, "sans-serif");
        put(&mut p);
        assert!(!p.wrote);
        assert_eq!(fs::read_to_string(&config).unwrap(), "gui: {}\n");
    }

    /// `take_back` from lazygit's config in `home`, and whether it edited
    /// it.
    fn take_back_in(home: &Folder) -> bool {
        let c = colours("Nord");
        let mut p = Put::new("lazygit", home.path(), &c, "sans-serif");
        take_back(&mut p);
        assert!(!p.wrote, "lazygit has no file of tonish's");
        p.edited
    }

    /// `gui`'s other keys, and the rest of the config, stay byte for byte.
    #[test]
    fn lazygit_switched_off_loses_tonish_s_theme_block() {
        let text = "# lazygit\ngui:\n  theme:\n    activeBorderColor:\n      - \"#8fbcbb\"\n\n  nerdFontsVersion: \"3\"\n\
            git:\n  paging:\n    pager: delta\n";
        let home = Folder::new("lazygit-take-back");
        let config = home.path().join("lazygit/config.yml");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, text).unwrap();
        let c = colours("Nord");
        put(&mut Put::new("lazygit", home.path(), &c, "sans-serif"));
        assert!(take_back_in(&home));
        let want =
            "# lazygit\ngui:\n\n  nerdFontsVersion: \"3\"\ngit:\n  paging:\n    pager: delta\n";
        assert_eq!(fs::read_to_string(&config).unwrap(), want);
        assert!(!take_back_in(&home), "once");
    }

    /// Though the comment is elsewhere in it. Nor is a config in a form
    /// these lines can't edit an error, where tonish's theme can't be.
    #[test]
    fn a_theme_block_without_tonish_s_comment_stays() {
        let theirs = format!(
            "gui:\n{}    {}\n  showIcons: true\n",
            indented(THEME, 2),
            mark()
        );
        assert_eq!(without_theme(&theirs), Ok(None));
        for flow in [
            "gui: { showIcons: true }\n",
            "gui:\n  theme: { a: [green] }\n",
        ] {
            assert_eq!(without_theme(flow), Ok(None), "{flow}");
        }
    }

    /// A `gui` with nothing under it would stop lazygit as it starts. The
    /// comments it held stay.
    #[test]
    fn gui_goes_too_where_the_theme_was_all_it_held() {
        let theme = format!("theme:\n  {}\n{}", mark(), &THEME["theme:\n".len()..]);
        for text in [
            "git:\n  autoFetch: false\n",
            "git:\n  autoFetch: false\ngui:\n  # mine\n",
        ] {
            let themed = themed(text, &theme).unwrap();
            let want = text.replace("gui:\n", "");
            assert_eq!(without_theme(&themed), Ok(Some(want)), "{text}");
        }
        let more = themed("gui:\n  showIcons: true\n", &theme).unwrap();
        let kept = without_theme(&more);
        assert_eq!(kept, Ok(Some("gui:\n  showIcons: true\n".into())));
    }
}

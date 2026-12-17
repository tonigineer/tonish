//! Which picture the wallpaper program that runs shows on a monitor. No
//! protocol or portal tells a client the wallpaper: the portal's Wallpaper
//! interface only sets one. So each program is asked as its own source says
//! it can be, and each reader here takes the answer's text, so that they
//! are tested without the programs. Only [`running`] reads the machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::debug;

use crate::theme::skwd_wall;

/// A wallpaper program tonish asks, in the order of [`ORDER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Skwd,
    Awww,
    Swww,
    Hyprpaper,
    Swaybg,
}

/// skwd first, since its daemon also leaves stray renderers running. The
/// others are rarely run together, and the order only settles leftovers.
const ORDER: [Program; 5] = [
    Program::Skwd,
    Program::Awww,
    Program::Swww,
    Program::Hyprpaper,
    Program::Swaybg,
];

impl Program {
    /// As the Wallpaper row and the log name it.
    pub fn name(self) -> &'static str {
        match self {
            Program::Skwd => "skwd",
            Program::Awww => "awww",
            Program::Swww => "swww",
            Program::Hyprpaper => "hyprpaper",
            Program::Swaybg => "swaybg",
        }
    }

    /// Its process's name, as `/proc/<pid>/comm` has it.
    fn process(self) -> &'static str {
        match self {
            Program::Skwd => "skwd-walld",
            Program::Awww => "awww-daemon",
            Program::Swww => "swww-daemon",
            Program::Hyprpaper => "hyprpaper",
            Program::Swaybg => "swaybg",
        }
    }
}

/// What a program says each monitor shows, by its connector's name, or `*`
/// for every monitor: a picture, or none for a video or a colour.
type Shown = Vec<(String, Option<PathBuf>)>;

/// The first program of [`ORDER`] that runs, and the picture it shows on
/// `monitor`: none where it says nothing of that monitor, shows no picture
/// there, or answers in a way tonish doesn't read. Under test, no program
/// runs, as `icons::icon` loads no icon.
pub(super) fn running(monitor: Option<&str>) -> Option<(Program, Option<PathBuf>)> {
    if cfg!(test) {
        return None;
    }
    let (program, pid) = first(&processes())?;
    let shown = match program {
        Program::Skwd => {
            let file = skwd_wall::cache()?.join("outputs.json");
            skwd(&std::fs::read_to_string(file).unwrap_or_default())
        }
        Program::Awww | Program::Swww => awww(&answer(program.name(), &["query"])),
        Program::Hyprpaper => hyprpaper(&answer("hyprctl", &["hyprpaper", "listactive"])),
        Program::Swaybg => {
            let line = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let line = String::from_utf8_lossy(&line);
            let args: Vec<&str> = line.split('\0').filter(|a| !a.is_empty()).collect();
            let folder = std::fs::read_link(format!("/proc/{pid}/cwd")).ok();
            Some(swaybg(&args, folder.as_deref()))
        }
    };
    let Some(shown) = shown else {
        debug!(
            source = program.name(),
            "a wallpaper program's answer is not understood"
        );
        return Some((program, None));
    };
    Some((program, on(shown, monitor)))
}

/// The first program of [`ORDER`] among `processes`, by their names and
/// ids, and its process's id.
fn first(processes: &[(String, u32)]) -> Option<(Program, u32)> {
    ORDER.into_iter().find_map(|program| {
        (processes.iter())
            .find(|(name, _)| name == program.process())
            .map(|&(_, pid)| (program, pid))
    })
}

/// Every process's name and id.
fn processes() -> Vec<(String, u32)> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    (entries.flatten())
        .filter_map(|e| {
            let pid = e.file_name().to_str()?.parse().ok()?;
            let name = std::fs::read_to_string(e.path().join("comm")).ok()?;
            Some((name.trim_end().to_owned(), pid))
        })
        .collect()
}

/// What `program` run with `args` prints, or nothing where it can't run.
fn answer(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// What `shown` holds for `monitor`: its own entry, else the one for every
/// monitor, else the only one, which holds for any. An entry of its own
/// that is no picture keeps it from the others.
fn on(shown: Shown, monitor: Option<&str>) -> Option<PathBuf> {
    let entry = |name: &str| shown.iter().find(|(n, _)| n == name);
    let only = (shown.len() == 1).then(|| &shown[0]);
    let found = monitor.and_then(entry).or_else(|| entry("*")).or(only)?;
    found.1.clone()
}

/// skwd's state, `outputs.json` in its cache, which skwd-walld keeps for
/// each connector, `*` spread to each: a still's `path`, a scene's `thumb`,
/// and nothing for a video. Not `skwd-wall-still`'s command line: skwd-walld
/// swaps the picture of a still that runs through its stdin, so the command
/// line still names the first.
fn skwd(text: &str) -> Option<Shown> {
    let outputs: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).ok()?;
    let path = |v: &serde_json::Value, key: &str| {
        (v.get(key)?.as_str())
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    };
    Some(
        (outputs.into_iter())
            .map(|(name, v)| {
                let picture = match v.get("type").and_then(|t| t.as_str()) {
                    Some("static") => path(&v, "path"),
                    Some("we") => path(&v, "thumb"),
                    _ => None,
                };
                (name, picture)
            })
            .collect(),
    )
}

/// `awww query`'s answer, or swww's, a line for each output:
/// `[NS: ]NAME: WxH, scale: S, currently displaying: image: PATH`, or
/// `color: RRGGBB` in place of the image. The namespace came with 0.11, as
/// `: ` for the default one. Up to swww 0.7 the image was a quoted file name
/// alone, which is no path to read.
fn awww(text: &str) -> Option<Shown> {
    let shown: Shown = (text.lines())
        .filter_map(|line| {
            let (output, shows) = line.split_once(", currently displaying: ")?;
            let (named, _) = output.split_once(", ")?;
            let (named, _) = named.rsplit_once(": ")?;
            let name = named.rsplit_once(": ").map_or(named, |(_, n)| n);
            let picture = (shows.strip_prefix("image: "))
                .map(|p| PathBuf::from(p.trim_end()))
                .filter(|p| p.is_absolute());
            Some((name.trim().to_owned(), picture))
        })
        .collect();
    (!shown.is_empty()).then_some(shown)
}

/// `hyprctl hyprpaper listactive`'s answer: `NAME: PATH` for each monitor
/// from hyprpaper 0.8.4 with Hyprland 0.54, or `NAME = PATH` up to 0.7.
/// Between them there is no answer, and hyprpaper's own settings can't say
/// either: their path may be a folder for a slideshow.
fn hyprpaper(text: &str) -> Option<Shown> {
    let shown: Shown = (text.lines())
        .filter_map(|line| {
            let (name, path) = line.split_once(" = ").or_else(|| line.split_once(": "))?;
            let path = PathBuf::from(path.trim());
            path.is_absolute()
                .then(|| (name.trim().to_owned(), Some(path)))
        })
        .collect();
    (!shown.is_empty()).then_some(shown)
}

/// swaybg's command line, `args` after its own name, and the folder it runs
/// in, which a relative path is from, read as its `getopt_long("c:hi:m:o:v")`
/// reads them: `-o NAME` starts an output's options, those before any are
/// for every output, and a later option for an output wins. sway starts
/// swaybg again at every change, so its command line is always the one in
/// use.
fn swaybg(args: &[&str], folder: Option<&Path>) -> Shown {
    const LONG: [(&str, char); 6] = [
        ("color", 'c'),
        ("help", 'h'),
        ("image", 'i'),
        ("mode", 'm'),
        ("output", 'o'),
        ("version", 'v'),
    ];
    /// An output's options, the last of each.
    struct Output<'a> {
        name: &'a str,
        image: Option<&'a str>,
        mode: Option<&'a str>,
        named: bool,
    }
    let mut outputs = vec![Output {
        name: "*",
        image: None,
        mode: None,
        named: false,
    }];
    let mut current = 0;
    let mut rest = args.iter().skip(1);
    while let Some(&arg) = rest.next() {
        if arg == "--" {
            break;
        }
        let (option, attached) = if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(n, v)| (n, Some(v)));
            // Each long option has a first letter of its own, so any part of
            // its name from the start names it.
            match LONG
                .iter()
                .find(|(full, _)| !name.is_empty() && full.starts_with(name))
            {
                Some(&(_, c)) => (c, value),
                None => continue,
            }
        } else if let Some(short) = arg.strip_prefix('-')
            && let Some(c) = short.chars().next()
        {
            let attached = &short[c.len_utf8()..];
            (c, (!attached.is_empty()).then_some(attached))
        } else {
            continue;
        };
        if !matches!(option, 'c' | 'i' | 'm' | 'o') {
            continue;
        }
        let Some(value) = attached.or_else(|| rest.next().copied()) else {
            break;
        };
        if option == 'o' {
            current = match outputs.iter().position(|o| o.name == value) {
                Some(i) => i,
                None => {
                    outputs.push(Output {
                        name: value,
                        image: None,
                        mode: None,
                        named: true,
                    });
                    outputs.len() - 1
                }
            };
            continue;
        }
        let output = &mut outputs[current];
        output.named = true;
        match option {
            'i' => output.image = Some(value),
            'm' => output.mode = Some(value),
            _ => {}
        }
    }
    (outputs.into_iter())
        .filter(|o| o.named)
        .map(|o| {
            let picture = o.image.filter(|_| o.mode != Some("solid_color")).map(|p| {
                let p = Path::new(p);
                match folder {
                    Some(f) if p.is_relative() => f.join(p),
                    _ => p.to_owned(),
                }
            });
            (o.name.to_owned(), picture)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(path: &str) -> Option<PathBuf> {
        Some(PathBuf::from(path))
    }

    /// `shown` in the order of its monitors' names.
    fn sorted(mut shown: Shown) -> Shown {
        shown.sort();
        shown
    }

    /// Shaped as skwd-walld writes it, with more than tonish reads.
    #[test]
    fn skwd_s_state_gives_each_output_its_still_or_a_scene_s_thumb_and_a_video_none() {
        let text = r#"{
            "DP-1": {"type": "static", "path": "/data/walls/neon-room.jpg", "we_id": ""},
            "DP-3": {"type": "we", "path": "/data/we/431", "we_id": "431",
                     "thumb": "/home/someone/.cache/skwd-wall-v2/431.jpg"},
            "HDMI-A-1": {"type": "video", "path": "/data/walls/rain.mp4", "we_id": ""},
            "HDMI-A-2": {"type": "static", "path": ""}
        }"#;
        let shown = [
            ("DP-1".into(), picture("/data/walls/neon-room.jpg")),
            (
                "DP-3".into(),
                picture("/home/someone/.cache/skwd-wall-v2/431.jpg"),
            ),
            ("HDMI-A-1".into(), None),
            ("HDMI-A-2".into(), None),
        ];
        assert_eq!(skwd(text).map(sorted), Some(shown.to_vec()));
        assert_eq!(skwd(""), None);
        assert_eq!(skwd("[1, 2]"), None);
    }

    /// In the default namespace, in another, from before namespaces, and
    /// from swww 0.7, whose quoted name is no path.
    #[test]
    fn awww_s_and_swww_s_answers_give_each_output_its_image_and_a_colour_none() {
        let text = "\
: DP-1: 1920x1080, scale: 1, currently displaying: image: /data/walls/a.jpg
main: DP-2: 2560x1440, scale: 1.5, currently displaying: color: 1e1e2e
HDMI-A-1: 1920x1080, scale: 2, currently displaying: image: /data/walls/b c.png
eDP-1: 1920x1200, scale: 1, currently displaying: image: \"b.png\"
";
        let shown = [
            ("DP-1".into(), picture("/data/walls/a.jpg")),
            ("DP-2".into(), None),
            ("HDMI-A-1".into(), picture("/data/walls/b c.png")),
            ("eDP-1".into(), None),
        ];
        assert_eq!(awww(text).map(sorted), Some(shown.to_vec()));
        assert_eq!(awww(""), None);
        assert_eq!(awww("Error: failed to connect to the socket\n"), None);
    }

    /// As hyprpaper 0.8.4 and later answer, and as 0.7 did; the error of
    /// those between, or of a Hyprland before 0.54, says nothing.
    #[test]
    fn hyprpaper_s_answer_gives_each_monitor_its_picture_in_both_forms() {
        let shown = [
            ("DP-1".into(), picture("/data/walls/a.jpg")),
            ("DP-2".into(), picture("/data/walls/b c.png")),
        ];
        for text in [
            "DP-1: /data/walls/a.jpg\nDP-2: /data/walls/b c.png\n",
            "DP-1 = /data/walls/a.jpg\nDP-2 = /data/walls/b c.png\n",
        ] {
            assert_eq!(hyprpaper(text).map(sorted), Some(shown.to_vec()), "{text}");
        }
        assert_eq!(hyprpaper(""), None);
        assert_eq!(hyprpaper("error: invalid command\n"), None);
    }

    #[test]
    fn swaybg_s_command_line_reads_as_its_getopt_does() {
        let read = |args: &str, folder: Option<&str>| {
            let args: Vec<&str> = args.split(' ').collect();
            sorted(swaybg(&args, folder.map(Path::new)))
        };
        // As sway starts it: options before any `-o` hold for every output.
        assert_eq!(
            read(
                "swaybg -i /w/all.jpg -m fill -o DP-1 -i /w/a.jpg -m fill",
                None
            ),
            [
                ("*".into(), picture("/w/all.jpg")),
                ("DP-1".into(), picture("/w/a.jpg"))
            ]
        );
        // A later option for the same output wins.
        assert_eq!(
            read(
                "swaybg -o DP-1 -i /w/a.jpg -o DP-2 -i /w/b.jpg -o DP-1 -i /w/c.jpg",
                None
            ),
            [
                ("DP-1".into(), picture("/w/c.jpg")),
                ("DP-2".into(), picture("/w/b.jpg"))
            ]
        );
        // A value written onto its option, long options, and their prefixes.
        for args in [
            "swaybg -oDP-1 -i/w/a.jpg",
            "swaybg --output=DP-1 --image=/w/a.jpg",
            "swaybg --out DP-1 --im /w/a.jpg",
        ] {
            assert_eq!(
                read(args, None),
                [("DP-1".into(), picture("/w/a.jpg"))],
                "{args}"
            );
        }
        // From the folder it runs in.
        assert_eq!(
            read("swaybg -i walls/a.jpg", Some("/home/someone")),
            [("*".into(), picture("/home/someone/walls/a.jpg"))]
        );
        // A colour alone, or a solid colour over a picture.
        assert_eq!(read("swaybg -c #112233", None), [("*".into(), None)]);
        assert_eq!(
            read("swaybg -o DP-1 -i /w/a.jpg -m solid_color -c #112233", None),
            [("DP-1".into(), None)]
        );
    }

    #[test]
    fn a_monitor_takes_its_own_entry_else_the_star_else_the_only_one() {
        let shown: Shown = vec![
            ("DP-1".into(), picture("/w/a.jpg")),
            ("*".into(), picture("/w/all.jpg")),
            ("DP-3".into(), None),
        ];
        assert_eq!(on(shown.clone(), Some("DP-1")), picture("/w/a.jpg"));
        assert_eq!(on(shown.clone(), Some("DP-2")), picture("/w/all.jpg"));
        assert_eq!(on(shown.clone(), None), picture("/w/all.jpg"));
        assert_eq!(on(shown, Some("DP-3")), None, "its own, no picture");
        let only: Shown = vec![("DP-1".into(), picture("/w/a.jpg"))];
        assert_eq!(on(only, Some("HDMI-A-1")), picture("/w/a.jpg"));
        let two: Shown = vec![
            ("DP-1".into(), picture("/w/a.jpg")),
            ("DP-2".into(), picture("/w/b.jpg")),
        ];
        assert_eq!(on(two, Some("HDMI-A-1")), None);
    }

    /// skwd's daemon over the stray renderers it leaves, and awww over
    /// swww; a renderer without its daemon is none of them.
    #[test]
    fn skwd_comes_first_when_several_programs_run() {
        let running = |names: &[&str]| {
            let processes: Vec<_> = (names.iter().zip(100..))
                .map(|(name, pid)| (name.to_string(), pid))
                .collect();
            first(&processes)
        };
        let all = [
            "swaybg",
            "skwd-wall-still",
            "hyprpaper",
            "skwd-walld",
            "awww-daemon",
        ];
        assert_eq!(running(&all), Some((Program::Skwd, 103)));
        assert_eq!(
            running(&["swaybg", "hyprpaper"]),
            Some((Program::Hyprpaper, 101))
        );
        assert_eq!(
            running(&["swww-daemon", "awww-daemon"]),
            Some((Program::Awww, 101))
        );
        assert_eq!(running(&["swaybg"]), Some((Program::Swaybg, 100)));
        assert_eq!(running(&["bash", "skwd-wall-still"]), None);
    }
}

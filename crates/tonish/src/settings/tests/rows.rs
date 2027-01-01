//! The rows: those that hang on another setting show only where they
//! apply, and what a row says of itself.

use super::*;
use crate::fonts::Family;

/// Every value a row can be set to from the window that might turn
/// another row on or off: both sides of a toggle, each option of a choice,
/// of a setting's few values or of a picker, the ends of a slider, a family
/// or the shell's, a text blank or not, each of the lighting's effects, and
/// each of what the screen shows.
fn settings_of(row: &Row) -> Vec<Value> {
    match row.control {
        Control::Toggle => vec![Value::Bool(false), Value::Bool(true)],
        Control::Text(_) => ["", "true"].map(|t| Value::Text(t.into())).to_vec(),
        Control::Choice(_) | Control::Colors(_) | Control::Offers(..) => {
            (row.control.options().into_iter())
                .map(|(_, value)| Value::Text(value.into()))
                .collect()
        }
        Control::Slider(s) => vec![Value::Number(s.min), Value::Number(s.max)],
        Control::Font => ["", "serif"].map(|f| Value::Text(f.into())).to_vec(),
        Control::Picker(kind) => (0..kind.count())
            .map(|i| Value::Text(kind.option_value(i).into()))
            .collect(),
        Control::Nzxt(Block::Effect(_)) => (crate::config::NzxtEffect::ALL.iter())
            .map(|e| Value::Text(e.value().into()))
            .collect(),
        Control::Nzxt(Block::Shows(_)) => ["liquid", "black", "picture"]
            .map(|s| Value::Text(s.into()))
            .to_vec(),
        _ => Vec::new(),
    }
}

/// The settings with which row `path` applies, and those with which it
/// does not, each the shipped ones but for one row of the window set
/// otherwise: the row it hangs on.
fn both_ways(path: &str) -> (Config, Config) {
    let applies = row(path).when.unwrap();
    let shipped = Config::default();
    let other = (rows().filter(|r| r.path != path))
        .flat_map(|r| settings_of(r).into_iter().map(move |v| (r, v)))
        .find_map(|(r, v)| {
            let mut config = shipped.clone();
            (r.set)(&mut config, &v);
            (applies(&config) != applies(&shipped)).then_some(config)
        })
        .unwrap_or_else(|| panic!("no row of the window turns {path} on or off"));
    if applies(&shipped) {
        (shipped, other)
    } else {
        (other, shipped)
    }
}

#[test]
fn a_row_shows_only_where_it_applies() {
    // Under Hyprland, outside which the rows of its windows never show.
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    let waiting: Vec<_> = rows().filter(|r| r.when.is_some()).collect();
    assert!(waiting.len() >= 40, "{}", waiting.len());
    for row in waiting {
        let (mut on, mut off) = both_ways(row.path);
        // A style of the border's line hangs on its own switch, and shows
        // only round a line, which the shipped settings draw none of.
        if border_left_out(row.path, &on) {
            (on.border, off.border) = (1.0, 1.0);
        }
        let (area, part) = place(row.path);
        // A preset's row shows while the switch picks its mode.
        let mut s = Settings::default();
        if let Some(mode) = preset_of(row.path) {
            s.pick_preset(mode);
        }
        turn_to(&mut s, area, part, &on);
        assert!(s.placed(FLOATING, row.path).is_some(), "{}", row.path);
        s.take(&off);
        assert!(s.placed(FLOATING, row.path).is_none(), "{}", row.path);
        // Drawn with other settings, it is back.
        drawn_in(&mut s, FLOATING, &on, &none(), IconSet::Lucide);
        assert!(s.placed(FLOATING, row.path).is_some(), "{}", row.path);
    }
}

/// Outside Hyprland the game mode changes none of its looks: their rows
/// go, and their group with them, but nothing else of the part.
#[test]
fn the_hyprland_rows_show_only_under_hyprland() {
    let looks = [
        "animations",
        "gaps",
        "borders",
        "rounding",
        "shadows",
        "blur",
    ];
    let config = Config::default();
    let (area, part) = place("gamemode.hyprland.gaps");
    let mut s = showing(area, part, &config);
    for look in looks {
        let path = format!("gamemode.hyprland.{look}");
        assert!(s.placed(FLOATING, &path).is_none(), "{path}");
    }
    assert!(s.placed(FLOATING, "gamemode.dnd").is_some());
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    s.take(&config);
    for look in looks {
        let path = format!("gamemode.hyprland.{look}");
        let p = (s.placed(FLOATING, &path)).unwrap_or_else(|| panic!("{path}"));
        assert_eq!(p.indent, 0.0, "{path} hangs on no other row");
    }
}

/// Outside Hyprland tonish sets none of its windows' looks: their rows go,
/// and their part with them. Under it, the borders show only while tonish
/// sets the looks, in a group of their own, where they hang on no row,
/// while the gaps hang on the switch above them.
#[test]
fn the_window_looks_rows_show_only_under_hyprland_and_the_borders_only_while_set() {
    let borders = ["border_size", "active_border", "inactive_border"];
    let rest = ["apply", "gaps_in", "gaps_out", "follow_frame", "rounding"];
    let path = |look: &str| format!("hyprland.{look}");
    let mut on = Config::default();
    on.hyprland.apply = true;
    let (area, part) = place("hyprland.apply");
    let mut s = showing(area, part, &on);
    for look in borders.iter().chain(&rest) {
        assert!(s.placed(FLOATING, &path(look)).is_none(), "{look}");
    }
    assert!(s.shown().iter().all(|section| section.part != Some(part)));
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    s.take(&on);
    for look in borders {
        let p = s
            .placed(FLOATING, &path(look))
            .unwrap_or_else(|| panic!("{look}"));
        assert_eq!(p.indent, 0.0, "{look} hangs on no other row");
    }
    let gaps = s.placed(FLOATING, "hyprland.gaps_in").expect("the gaps");
    assert_eq!(gaps.indent, m().indent());
    s.take(&Config::default());
    assert!(s.placed(FLOATING, "hyprland.apply").is_some());
    for look in borders {
        assert!(s.placed(FLOATING, &path(look)).is_none(), "{look}");
    }
}

/// A Kraken, as though the NZXT thread had found one.
fn kraken_found() {
    use crate::widgets::nzxt::{self, KrakenState, State};
    let kraken = KrakenState {
        name: "Kraken 2023",
        side: 240,
        status: None,
    };
    nzxt::stand_in(Some(State {
        looked: true,
        kraken: Some(kraken),
        ..State::default()
    }));
}

#[test]
fn the_nzxt_row_shows_only_with_a_kraken() {
    let config = Config::default();
    let (area, part) = place("gamemode.nzxt");
    let mut s = showing(area, part, &config);
    assert!(s.placed(FLOATING, "gamemode.nzxt").is_none());
    kraken_found();
    s.take(&config);
    let p = s.placed(FLOATING, "gamemode.nzxt").expect("with a Kraken");
    assert_eq!(p.indent, 0.0, "it hangs on no other row");
}

/// Where it would do nothing. The switch is in the NZXT part, and the row
/// hangs on no row of its own part.
#[test]
fn the_game_mode_s_nzxt_preset_row_hides_with_control_off() {
    kraken_found();
    let mut config = Config::default();
    let (area, part) = place("gamemode.nzxt");
    let mut s = showing(area, part, &config);
    assert!(s.placed(FLOATING, "gamemode.nzxt").is_some());
    config.nzxt.control = false;
    s.take(&config);
    assert!(s.placed(FLOATING, "gamemode.nzxt").is_none());
}

/// The power modes' choices of an NZXT mode, as the game mode's.
const POWER_MODES_RUN: [&str; 3] = [
    "powermode.nzxt.power_saver",
    "powermode.nzxt.balanced",
    "powermode.nzxt.performance",
];

/// Where they would do something, as the game mode's: with a Kraken found
/// and the presets on. They hang on no row of their own part, and the
/// search finds them by their labels only then too.
#[test]
fn the_power_modes_nzxt_rows_show_with_the_presets_on_and_a_kraken() {
    let mut config = Config::default();
    let (area, part) = place(POWER_MODES_RUN[0]);
    let mut s = showing(area, part, &config);
    let shown = |s: &Settings| POWER_MODES_RUN.map(|r| s.placed(FLOATING, r).is_some());
    assert_eq!(shown(&s), [false; 3], "without a Kraken");
    let found = |config: &Config| {
        let mut s = showing(area, part, config);
        super::search::search(&mut s, "balanced runs");
        (s.shown().into_iter())
            .flat_map(|s| s.groups)
            .flat_map(|g| g.rows.into_iter().map(|r| r.path))
            .collect::<Vec<_>>()
    };
    assert!(found(&config).is_empty());
    kraken_found();
    s.take(&config);
    assert_eq!(shown(&s), [true; 3]);
    for path in POWER_MODES_RUN {
        let p = s.placed(FLOATING, path).unwrap();
        assert_eq!(p.indent, 0.0, "{path} hangs on no other row");
    }
    assert_eq!(found(&config), ["powermode.nzxt.balanced"]);
    config.nzxt.control = false;
    s.take(&config);
    assert_eq!(shown(&s), [false; 3], "with the presets off");
}

/// Each of the three NZXT modes, in the words a settings file takes,
/// which the row then reads back, so that the segment chosen shows lit;
/// the other power modes' choices stay as they are.
#[test]
fn a_choice_on_a_power_modes_row_writes_powermode_nzxt() {
    use crate::config::NzxtMode;
    kraken_found();
    let path = "powermode.nzxt.balanced";
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, path));
    assert_eq!(segments.len(), 3);
    let r = row(path);
    assert_eq!(r.label, "Balanced Runs");
    let shipped = config.powermode.nzxt;
    for (i, word, mode) in [
        (0, "quiet", NzxtMode::Quiet),
        (2, "full", NzxtMode::Full),
        (1, "normal", NzxtMode::Normal),
    ] {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![(path, value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.powermode.nzxt.balanced, mode);
        assert_eq!((r.get)(&config), value);
        let others = (
            config.powermode.nzxt.power_saver,
            config.powermode.nzxt.performance,
        );
        assert_eq!(others, (shipped.power_saver, shipped.performance));
    }
}

/// A window under its app has one line, and only windows found after a sign
/// have a mode of their own.
#[test]
fn the_launcher_s_windows_show_only_the_rows_their_list_uses() {
    use crate::config::WindowList;
    let shown = |list: WindowList| {
        let mut c = Config::default();
        c.launcher.windows.list = list;
        ["first", "line", "label", "color"].map(|name| {
            let path = format!("launcher.windows.{name}");
            let row = rows().find(|r| r.path == path).unwrap();
            row.when.is_none_or(|when| when(&c))
        })
    };
    assert_eq!(shown(WindowList::Under), [true, false, false, false]);
    assert_eq!(shown(WindowList::Mixed), [true, true, false, false]);
    assert_eq!(shown(WindowList::Sign), [false, true, true, true]);
}

/// The launcher's label for what it runs, which hangs on whether it runs
/// anything.
#[test]
fn a_row_left_out_takes_no_room_and_no_press() {
    let label = "launcher.run.label";
    let (on, off) = both_ways(label);
    assert!(on.launcher.run.enabled && !off.launcher.run.enabled);
    let mut s = Settings::default();
    let shown = show_with(&mut s, FLOATING, label, &on);
    let field = amid(field_rect(&shown));
    assert_eq!(s.hit(field, FLOATING, &none()), Some(Hit::Field(label)));
    let high = shown.group[1].y - shown.group[0].y;
    s.take(&off);
    // Its group is the one row it hangs on, under the group's title.
    let enabled = s.placed(FLOATING, "launcher.run.enabled").unwrap();
    let [g0, g1] = enabled.group;
    assert_eq!(g1.y - g0.y, m().title() + m().row() + 6.0);
    assert!(g1.y - g0.y < high);
    assert_ne!(s.hit(field, FLOATING, &none()), Some(Hit::Field(label)));
    let win = window(FLOATING);
    s.press(field, win, &off, SCREEN, &none());
    assert!(!s.editing(), "nothing of it is left to type into");
    // A group none of whose rows applies goes with them, and a part none
    // of whose rows applies goes with its heading.
    let launcher = s.part_index();
    let section = |s: &Settings| (s.shown().into_iter()).find(|c| c.part == Some(launcher));
    assert!(section(&s).unwrap().groups.len() <= s.part().groups.len());
    let none_apply = Settings {
        left_out: rows_of(s.part()).map(|r| r.path).collect(),
        area: s.area,
        part: s.part,
        ..Settings::default()
    };
    assert!(section(&none_apply).is_none());
    let laid = none_apply.lay(FLOATING);
    assert!(laid.headings.iter().all(|&(part, _)| part != launcher));
    let gone = |p: &Placed| rows_of(s.part()).any(|r| r.path == p.row.path);
    assert!(!laid.rows.is_empty() && !laid.rows.iter().any(gone));
}

/// On System in a window as it opens, from Disks' heading, which its tab
/// brought under the strip: a row of the parts above that stops applying
/// moves the heading up the page, and the page goes with it, rather than
/// leaving the heading scrolled up out of sight.
#[test]
fn a_part_its_tab_brought_up_stays_under_the_strip_as_a_row_above_it_goes() {
    let system = area("System");
    let mut above = (AREAS[system].parts[..2].iter()).flat_map(rows_of);
    let row = above.find(|r| r.when.is_some()).unwrap();
    let (on, off) = both_ways(row.path);
    let mut s = showing(system, 2, &on);
    drawn_in(&mut s, FLOATING, &on, &none(), IconSet::Lucide);
    let before = s.lay(FLOATING).start(2);
    assert_eq!(s.scrolled().at, before);
    drawn_in(&mut s, FLOATING, &off, &none(), IconSet::Lucide);
    let after = s.lay(FLOATING).start(2);
    assert!(after < before, "{} took no room", row.path);
    assert_eq!((s.part().name, s.scrolled().at), ("Disks", after));
}

/// The outline's width, which the Style row above it sets going.
#[test]
fn the_badges_outline_shows_only_while_they_are_outlined() {
    let path = "icons.badge_outline";
    let (area, part) = place(path);
    for (style, shown) in [("filled", false), ("outlined", true), ("symbol", false)] {
        let mut config = Config::default();
        (row("icons.badge_style").set)(&mut config, &Value::Text(style.into()));
        let s = showing(area, part, &config);
        assert_eq!(s.placed(FLOATING, path).is_some(), shown, "{style}");
    }
}

/// The game mode's speed, which only Faster plays at.
#[test]
fn the_speed_row_shows_only_for_faster() {
    let path = "gamemode.speed";
    let (area, part) = place(path);
    for (choice, shown) in [("as-set", false), ("faster", true), ("off", false)] {
        let mut config = Config::default();
        (row("gamemode.animations").set)(&mut config, &Value::Text(choice.into()));
        let s = showing(area, part, &config);
        assert_eq!(s.placed(FLOATING, path).is_some(), shown, "{choice}");
    }
}

/// Each badge's colour by the badge's name, at the path it always had, so
/// that the settings files, the search and the command line keep it, with
/// a line that says where the badge sits and when it shows.
#[test]
fn every_badge_colour_row_says_where_its_badge_sits_and_when() {
    use crate::widgets::icon_badge::Kind;
    for (name, kind, label) in [
        ("vpn", Kind::Vpn, "VPN Shield"),
        ("tailnet", Kind::Tailnet, "Tailscale Mark"),
        ("device", Kind::Device, "Device"),
        ("news", Kind::News, "News Dot"),
        ("unseen", Kind::Unseen, "Unseen Count"),
        ("power_under", Kind::PowerUnder, "Power Limit Lowered"),
        ("power_over", Kind::PowerOver, "Power Limit Raised"),
        ("awake", Kind::Awake, "Staying Awake"),
        ("battery_charging", Kind::BatteryCharging, "Charging"),
        ("battery_low", Kind::BatteryLow, "Battery Low"),
        ("battery_full", Kind::BatteryFull, "Battery Full"),
        ("battery_held", Kind::BatteryHeld, "Charge Held"),
        ("synced", Kind::Synced, "Synced"),
        ("syncing", Kind::Syncing, "Syncing"),
        ("sync_held", Kind::SyncHeld, "Sync Paused"),
        ("sync_warning", Kind::SyncWarning, "Sync Warning"),
        ("sync_error", Kind::SyncError, "Sync Error"),
    ] {
        let r = row(&format!("icons.badge_colors.{name}"));
        assert_eq!(r.label, label, "{name}");
        assert!(
            matches!(r.control, Control::Badge(k) if k == kind),
            "{name}"
        );
        assert!(r.about.starts_with("On "), "{name}: {}", r.about);
    }
}

fn rows_of(part: &'static Part) -> impl Iterator<Item = &'static Row> {
    part.groups.iter().flat_map(|g| g.rows)
}

/// Set in under the row above it, which it hangs on. A group starts with
/// one only where the switch it hangs on is in a group before it in its
/// part, as the indicator's look hangs on the indicator's switch. A block
/// may too, as the indicator's preview does while the indicator is on: it
/// is drawn across its group, never set in, and hangs on no row.
#[test]
fn a_row_that_hangs_on_another_is_set_in_under_it() {
    let mut starts = Vec::new();
    for group in AREAS.iter().flat_map(|a| a.parts).flat_map(|p| p.groups) {
        let first = &group.rows[0];
        let block = first.label.is_empty();
        if first.when.is_some() && !block {
            starts.push(first.path);
        }
    }
    assert_eq!(
        starts,
        [
            "sound.indicator_place",
            "sound.output_color",
            "sound.line",
            "sound.line_output_color"
        ]
    );
    for path in starts {
        let (area, _) = place(path);
        assert_eq!(AREAS[area].name, "Level Indicator", "{path}");
    }
    let (on, _) = both_ways("launcher.run.label");
    let (area, part) = place("launcher.run.label");
    let s = showing(area, part, &on);
    for p in s.rows(FLOATING) {
        let indent = if p.row.when.is_some() {
            m().indent()
        } else {
            0.0
        };
        assert_eq!(p.indent, indent, "{}", p.row.path);
    }
}

/// A description is a sentence, and one line where the window gives its
/// words the room they take at the most. A block's words lead it, and
/// may run on.
#[test]
fn no_description_is_longer_than_a_line() {
    let described: Vec<_> = (rows())
        .filter(|r| !r.about.is_empty() && !r.label.is_empty())
        .collect();
    assert!(
        described.len() * 2 < rows().count(),
        "most rows say nothing: {} do",
        described.len()
    );
    with_pen(|pen| {
        for row in described {
            assert!(row.about.ends_with('.'), "{}: {:?}", row.path, row.about);
            let wide = pen.width_in(Family::Light, row.about, m().about_size());
            assert!(wide <= m().about(), "{}: {wide}", row.path);
        }
    });
}

/// But for the rows of the NZXT presets, of which one mode's show at a
/// time.
#[test]
fn no_two_rows_of_a_group_share_a_label() {
    for area in &AREAS {
        for part in area.parts {
            for group in part.groups {
                let mut labels: Vec<_> = (group.rows.iter())
                    .filter(|r| !r.label.is_empty())
                    .map(|r| (preset_of(r.path).map(|m| m.name()), r.label))
                    .collect();
                let rows = labels.len();
                labels.sort_unstable();
                labels.dedup();
                let of = (area.name, part.name, group.title);
                assert_eq!(labels.len(), rows, "{of:?}");
            }
            // No two groups of a part by one title, either.
            let mut titles: Vec<_> = part.groups.iter().map(|g| g.title).collect();
            titles.sort_unstable();
            titles.dedup();
            assert_eq!(titles.len(), part.groups.len(), "{}", part.name);
        }
    }
}

/// So that a slider can set its setting back: the shipped thickness, 44,
/// was once past its slider's end, 40, which neither the window nor the
/// command line could then reach.
#[test]
fn every_slider_reaches_its_shipped_value() {
    let config = Config::default();
    for row in rows() {
        let Control::Slider(s) = &row.control else {
            continue;
        };
        let Value::Number(v) = (row.get)(&config) else {
            panic!("{}: not a number", row.path);
        };
        // 0 stands for something of its own there, as a full length.
        let own = v == 0.0 && (s.zero.is_some() || s.fills);
        assert!(
            own || (s.min..=s.max).contains(&v),
            "{}: {v} outside {}..={}",
            row.path,
            s.min,
            s.max
        );
    }
}

/// In a window without the room for the card beside the column, faint
/// after the name while the pointer is on the name, which takes the
/// pointer for that alone: it asks for a frame as the pointer comes onto
/// it, but a press there does nothing, and the cursor stays an arrow. Not
/// with the pointer on the control, or off the row.
#[test]
fn a_row_s_path_shows_while_the_pointer_is_on_its_name() {
    let config = Config::default();
    let full = window(FLOATING);
    let path = "bar.thickness";
    let mut s = Settings::default();
    show_on(&mut s, FLOATING, path);
    drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
    let p = s.placed(FLOATING, path).unwrap();
    let name = s.label_rect(&p).expect("a row with a path");
    let at = amid(name);
    assert_eq!(s.hit(at, FLOATING, &none()), Some(Hit::Label(path)));
    let size = super::super::draw::path_size(m());
    let shown = |s: &mut Settings, at: Option<(f32, f32)>| {
        s.hover(at, full, &none());
        let (scene, _) = drawn_in(s, FLOATING, &config, &none(), IconSet::Tonish);
        written(&scene, path, size).map(|at| in_name(&at, name))
    };
    assert_eq!(shown(&mut s, None), Some(false));
    assert!(s.hover(Some(at), full, &none()), "a frame for the path");
    assert!(
        !s.hover(Some((at.0 + 3.0, at.1)), full, &none()),
        "nothing new"
    );
    assert_eq!(shown(&mut s, Some(at)), Some(true));
    assert!(!s.pressable(at, full, &none()));
    assert_eq!(s.cursor(at, full, &none()), engine::Cursor::Default);
    assert_eq!(
        s.press(at, full, &config, SCREEN, &none()),
        Response::Nothing
    );
    let track = (p.track.0 + 20.0, p.middle);
    assert_eq!(shown(&mut s, Some(track)), Some(false));
    // A row that stands for no setting of the file's has none to show.
    let place = show_on(&mut s, FLOATING, "clock.~place");
    assert_eq!(s.label_rect(&place), None);
}

/// Whether one of `boxes` lies inside `r`.
fn in_name(boxes: &[[Point; 2]], [a, b]: [Point; 2]) -> bool {
    (boxes.iter()).any(|[c, d]| c.x >= a.x && d.x <= b.x + 1.0 && c.y >= a.y && d.y <= b.y)
}

/// In a window without the room for the card beside the column, from the
/// label to the group's inset end, under the controls too, which leave the
/// first line to the label: a description longer than the room
/// before its control takes one line, past where the control starts.
#[test]
fn a_description_runs_the_width_of_its_row() {
    let config = Config::default();
    let mut checked = 0;
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let mut s = showing(a, part, &config);
            let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
            for p in s.rows(FLOATING) {
                let row = p.row;
                if row.about.is_empty() || row.label.is_empty() || p.lines == 0 {
                    continue;
                }
                let [g0, g1] = p.group;
                let words = s.words(row, (g0.x, g1.x));
                // A field, and the lighting's chips, end the words' lines.
                let beside = matches!(
                    row.control,
                    Control::Text(_)
                        | Control::Path(..)
                        | Control::Nzxt(Block::Effect(_) | Block::Colours(_))
                );
                if !beside {
                    assert_eq!(label_x(&p) + words, g1.x - m().inset(), "{}", row.path);
                }
                let long = with_pen(|pen| pen.width_in(Family::Light, row.about, m().about_size()));
                let start = control_start(&p);
                // A row of another part may lie past the room, where it
                // is not drawn: only one wholly in sight has words to find.
                let [v0, v1] = s.view(FLOATING);
                let unseen = p.top() < v0.y || p.top() + p.height > v1.y;
                if long <= start - label_x(&p) || long > words || unseen {
                    continue;
                }
                assert_eq!(p.lines, 1, "{}", row.path);
                if let Some(at) = written_in(&scene, Family::Light, row.about, m().about_size()) {
                    let line = (at.iter()).find(|[c, _]| (c.x - label_x(&p)).abs() <= 1.0);
                    let [_, end] = line.unwrap_or_else(|| panic!("{}: {at:?}", row.path));
                    assert!(end.x > start, "{}", row.path);
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 3, "{checked}");
}

// ── One vocabulary ───────────────────────────────────────────────────────────

/// The settings as drawn with the shipped ones under Hyprland, outside
/// which the part of its windows has no row: the rows that apply at once.
fn shipped() -> Settings {
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    let mut s = Settings::default();
    s.take(&Config::default());
    s
}

/// Of the rows that apply at once, which the three presets of the Kraken
/// are not, each with rows of its own under the same labels.
#[test]
fn no_two_rows_of_a_part_share_label_and_group() {
    let s = shipped();
    for area in &AREAS {
        for part in area.parts {
            let mut seen = Vec::new();
            for group in part.groups {
                let labelled = (s.applying(group.rows).into_iter()).filter(|r| !r.label.is_empty());
                for row in labelled {
                    let named = (group.title, row.label);
                    assert!(
                        !seen.contains(&named),
                        "{} › {}: {named:?} twice",
                        area.name,
                        part.name
                    );
                    seen.push(named);
                }
            }
        }
    }
}

/// Its group's title says it already: Style under Ping, not Ping Style.
/// The group's first row may be its switch, which the group is named
/// after.
#[test]
fn a_row_s_label_does_not_start_with_its_group_s_title() {
    let mut switches = 0;
    for group in AREAS.iter().flat_map(|a| a.parts).flat_map(|p| p.groups) {
        let title = group.title.to_lowercase();
        let repeats = |row: &&Row| row.label.to_lowercase().starts_with(&title);
        switches += usize::from(group.rows.first().is_some_and(|r| repeats(&r)));
        let again: Vec<_> = (group.rows.iter().skip(1).filter(repeats))
            .map(|row| row.path)
            .collect();
        assert_eq!(again, [""; 0], "under {}", group.title);
    }
    assert!(switches > 3, "{switches}");
    for (path, label) in [
        ("net.ping_style", "Style"),
        ("net.ping_host", "Host"),
        ("net.ping_every", "Every"),
        ("net.seconds", "Span"),
    ] {
        assert_eq!(row(path).label, label, "{path}");
    }
}

/// What multiplies is a Scale, and what is in pixels a Size, whatever the
/// settings file calls them.
#[test]
fn a_factor_is_labelled_scale_and_pixels_size() {
    let mut factors = vec![
        "scale".to_owned(),
        "hover.size".to_owned(),
        "sound.indicator_scale".to_owned(),
        "icons.badge_size".to_owned(),
    ];
    let widgets = crate::widgets::KINDS.iter().map(|k| k.name);
    factors.extend(
        widgets
            .filter(|n| !crate::widgets::is_spacer(n))
            .map(|n| format!("{n}.look.scale")),
    );
    for path in &factors {
        assert_eq!(row(path).label, "Scale", "{path}");
    }
    for path in ["icons.size", "font.size"] {
        assert_eq!(row(path).label, "Size", "{path}");
    }
    // No other row is called either but by a longer name.
    for row in rows().filter(|r| r.label == "Scale") {
        assert!(factors.iter().any(|p| p == row.path), "{}", row.path);
    }
}

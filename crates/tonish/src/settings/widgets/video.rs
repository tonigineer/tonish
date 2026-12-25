//! The video's part of the Media area: what it shows on the bar, the
//! login its card's recommendations load with, and how a video plays and
//! the card shows it. What it plays comes from `tonish msg video play` and
//! the recommendations.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::Quality;

const QUALITIES: &[(&str, &str)] = &[
    ("480p", "480p"),
    ("720p", "720p"),
    ("1080p", "1080p"),
    ("1440p", "1440p"),
    ("2160p", "2160p"),
    ("Best", "best"),
];

fn quality(v: &Value, was: Quality) -> Quality {
    (Quality::ALL.into_iter())
        .find(|q| q.value() == v.text())
        .unwrap_or(was)
}

fn login(t: &str) -> Result<String, String> {
    Ok(match t.trim() {
        "" => "no recommendations".into(),
        browser => browser.into(),
    })
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("video.~place", "video"),
            Row {
                path: "video.capsule",
                about: "",
                when: None,
                set: |c, v| c.video.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.video.capsule),
            },
        ],
    },
    look_group!(video),
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "video.login",
                about: "The browser holding your YouTube login, as brave or firefox:~/.zen/<profile>.",
                when: None,
                set: |c, v| c.video.login = v.text().into(),
                label: "YouTube Login",
                control: Control::Text(login),
                get: |c| Value::Text(c.video.login.clone()),
            },
            Row {
                path: "video.width",
                about: "",
                when: None,
                set: |c, v| c.video.width = v.number(),
                label: "Width",
                control: slider(320.0, 960.0, 10.0, "px"),
                get: |c| Value::Number(c.video.width),
            },
        ],
    },
    Group {
        title: "Playing",
        rows: &[
            Row {
                path: "video.quality",
                about: "The most a video plays at, from its next start.",
                when: None,
                set: |c, v| c.video.quality = quality(v, c.video.quality),
                label: "Quality",
                control: Control::Choice(QUALITIES),
                get: |c| Value::Text(c.video.quality.value().into()),
            },
            Row {
                path: "video.hardware_decoding",
                about: "Decodes on the GPU where mpv can safely, which spares the CPU, from the next video.",
                when: None,
                set: |c, v| c.video.hardware_decoding = *v == Value::Bool(true),
                label: "Hardware Decoding",
                control: Control::Toggle,
                get: |c| Value::Bool(c.video.hardware_decoding),
            },
            Row {
                path: "video.volume",
                about: "",
                when: None,
                set: |c, v| c.video.volume = v.number(),
                label: "Volume at Start",
                control: slider(0.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.video.volume),
            },
        ],
    },
];

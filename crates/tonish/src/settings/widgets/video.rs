//! The video's part of the Sound area: what it shows on the bar, and the
//! login its card's recommendations load with. What it plays comes from
//! `tonish msg video play`.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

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
        rows: &[Row {
            path: "video.login",
            about: "The browser holding your YouTube login, as brave or firefox:~/.zen/<profile>.",
            when: None,
            set: |c, v| c.video.login = v.text().into(),
            label: "YouTube Login",
            control: Control::Text(login),
            get: |c| Value::Text(c.video.login.clone()),
        }],
    },
];

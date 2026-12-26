//! What the OS panel tells of the system, read from files under a root, `/`
//! but in tests, and from the environment tonish runs in.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use engine::Output;
use renderer::Rgba;

use crate::units::{binary_of, duration};
use crate::widgets::stats::proc::{self, Memory};

/// What os-release says of the system.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Release {
    pub name: String,
    pub logo: String,
    /// The distribution's colour, as its ANSI_COLOR gives it.
    pub color: Option<Rgba>,
}

/// os-release under `root`, where it is, or its fallback in `/usr/lib`, as
/// the spec has it.
pub(super) fn os_release(root: &Path) -> Release {
    let text = ["etc/os-release", "usr/lib/os-release"]
        .iter()
        .find_map(|p| fs::read_to_string(root.join(p)).ok())
        .unwrap_or_default();
    let get = |key: &str| {
        (text.lines())
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches(['"', '\'']).to_owned())
            .filter(|v| !v.is_empty())
    };
    Release {
        name: (get("PRETTY_NAME").or_else(|| get("NAME"))).unwrap_or_else(|| "Linux".into()),
        logo: get("LOGO").unwrap_or_else(|| "distributor-logo".into()),
        color: get("ANSI_COLOR").as_deref().and_then(ansi_color),
    }
}

/// The colour an SGR sequence sets the text to, as os-release's
/// ANSI_COLOR gives it: "38;2;23;147;209", or one of the eight named
/// colours, such as "0;34", in the shades tonish's own scheme has them.
pub(super) fn ansi_color(code: &str) -> Option<Rgba> {
    let codes: Vec<u8> = (code.split(';'))
        .filter_map(|c| c.trim().parse().ok())
        .collect();
    if let Some(i) = codes.windows(2).position(|w| w == [38, 2])
        && let Some(&[r, g, b]) = codes.get(i + 2..i + 5)
    {
        return Some(Rgba::from_rgb(r, g, b, 1.0));
    }
    let named = |c: u8| match c % 60 {
        31 => Some(0xd9665a),
        32 => Some(0x8fbf7f),
        33 => Some(0xd9b45a),
        34 => Some(0x5a8fd9),
        35 => Some(0xb48ead),
        36 => Some(0x56b6c2),
        _ => None,
    };
    (codes.iter().rev().find_map(|&c| named(c))).map(|h| Rgba::from_hex(h, 1.0))
}

/// A fact: its name, its value, and a note, which follows the value on the
/// system's tile and stands under it on the band.
pub(super) type Fact = (&'static str, String, String);

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Info {
    pub name: String,
    pub user_host: String,
    /// The user's name as `passwd` has it in full, or the login name where
    /// it has none.
    pub user: String,
    /// The login name, `$USER`; its number, as `passwd` has it; its home,
    /// `$HOME` or else the one `passwd` names; and the groups `group`
    /// names it a member of, which leaves out its own.
    pub login: String,
    pub uid: String,
    pub home: String,
    pub groups: Vec<String>,
    /// The user's picture, `~/.face` or the one AccountsService keeps, with
    /// when it was last written, so that a new picture is a new one.
    pub face: Option<(PathBuf, SystemTime)>,
    kernel: String,
    pub uptime: u64,
    packages: Option<usize>,
    /// What manages them: pacman or dpkg, and the AUR's helpers there are.
    managers: Vec<&'static str>,
    shell: String,
    compositor: String,
    display_manager: String,
    init: String,
    session: String,
    /// Whether X11's programs have XWayland to show in.
    xwayland: bool,
    machine: String,
    cpu: String,
    threads: usize,
    nvidia: Option<String>,
    pub memory: Memory,
}

impl Info {
    /// Under `root`, with `env` for the environment.
    pub(super) fn read(root: &Path, env: &dyn Fn(&str) -> Option<String>) -> Self {
        let read = |p: &str| fs::read_to_string(root.join(p)).unwrap_or_default();
        let line = |p: &str| read(p).trim().to_owned();
        let cpuinfo = read("proc/cpuinfo");
        let user = env("USER").unwrap_or_default();
        let passwd = read("etc/passwd");
        let host = line("proc/sys/kernel/hostname");
        // A compositor started without a login shell has no $SHELL to pass
        // on, so the user's entry says.
        let shell = (env("SHELL"))
            .or_else(|| login_shell(&passwd, &user))
            .unwrap_or_default();
        let shell = shell.rsplit('/').next().unwrap_or_default().to_owned();
        let (packages, managers) = packages(root);
        let (uid, gid, passwd_home) = account(&passwd, &user);
        let home = env("HOME").filter(|h| !h.is_empty()).unwrap_or(passwd_home);
        Self {
            groups: groups(&read("etc/group"), &user, &gid),
            uid,
            user: full_name(&passwd, &user).unwrap_or_else(|| user.clone()),
            face: face(root, &home, &user),
            login: user.clone(),
            home,
            name: os_release(root).name,
            user_host: match (user.is_empty(), host.is_empty()) {
                (false, false) => format!("{user}@{host}"),
                _ => format!("{user}{host}"),
            },
            kernel: line("proc/sys/kernel/osrelease"),
            uptime: proc::uptime(&read("proc/uptime")),
            packages,
            managers,
            shell,
            compositor: compositor(env),
            display_manager: display_manager(root),
            init: line("proc/1/comm"),
            session: session(env),
            xwayland: env("DISPLAY").is_some_and(|d| !d.is_empty()),
            machine: machine(root),
            cpu: cpu_name(&proc::model(&cpuinfo)),
            threads: (cpuinfo.lines())
                .filter(|l| l.starts_with("processor"))
                .count(),
            nvidia: nvidia(root),
            memory: proc::memory(&read("proc/meminfo")),
        }
    }

    pub(super) fn facts(&self) -> Vec<Fact> {
        let fact = |name, value: &str| (name, or_dash(value), String::new());
        let packages = self.packages.map_or_else(|| "–".into(), |n| n.to_string());
        vec![
            fact("Kernel", &self.kernel),
            fact("Uptime", &duration(self.uptime)),
            ("Packages", packages, self.managers.join(" · ")),
            fact("Shell", &self.shell),
            fact("Compositor", &self.compositor),
            (
                "Session type",
                or_dash(&self.session),
                if self.xwayland { "+ XWayland" } else { "" }.into(),
            ),
            fact("Display manager", &self.display_manager),
            fact("Init", &self.init),
        ]
    }

    /// The hardware's rows, a row for each monitor last, with the GL
    /// renderer the About area's figures have, which names the GPU where
    /// neither the GPU's readings nor NVIDIA's driver do.
    pub(super) fn hardware(
        &self,
        monitors: &[(String, String)],
        renderer: Option<&str>,
    ) -> Vec<(String, String)> {
        let cpu = match self.threads {
            0 => or_dash(&self.cpu),
            n => format!("{} · {n} threads", or_dash(&self.cpu)),
        };
        let gpu = (crate::widgets::stats::gpu_name())
            .or_else(|| self.nvidia.clone())
            .or_else(|| {
                renderer
                    .filter(|r| !r.contains("llvmpipe") && !r.contains("softpipe"))
                    .map(short_gpu)
            })
            .unwrap_or_else(|| "–".into());
        let m = &self.memory;
        let mut rows = vec![
            ("Machine".into(), or_dash(&self.machine)),
            ("CPU".into(), cpu),
            ("GPU".into(), gpu),
            ("Memory".into(), binary_of(m.used(), m.total)),
        ];
        if monitors.is_empty() {
            rows.push(("Monitors".into(), "–".into()));
        }
        rows.extend(monitors.iter().cloned());
        rows
    }
}

fn or_dash(s: &str) -> String {
    if s.is_empty() {
        "–".into()
    } else {
        s.to_owned()
    }
}

/// The row a monitor has on the panel: its name, and its pixels, its scale
/// and its refresh rate, such as "3840×2160 · 1.5× · 144 Hz".
pub(crate) fn monitor_row(o: &Output) -> (String, String) {
    let name = crate::hud::name(o).to_owned();
    let Some(((w, h), mhz)) = o.mode else {
        let (w, h) = o.size;
        return (name, format!("{w:.0}×{h:.0} · {}×", o.scale));
    };
    // The exact scale, which wl_output rounds up to a whole one: the mode's
    // pixels for each of the monitor's logical ones.
    let scale = if o.size.0 > 0.0 {
        w as f32 / o.size.0
    } else {
        o.scale as f32
    };
    let scale = format!("{scale:.2}");
    let scale = scale.trim_end_matches('0').trim_end_matches('.');
    let mut line = format!("{w}×{h} · {scale}×");
    if mhz > 0 {
        line += &format!(" · {:.0} Hz", mhz as f32 / 1000.0);
    }
    (name, line)
}

/// The compositor, by the socket it gives the programs it starts, which
/// names it whatever desktop it says it is, or else as the desktop says.
fn compositor(env: &dyn Fn(&str) -> Option<String>) -> String {
    let sockets = [
        ("HYPRLAND_INSTANCE_SIGNATURE", "Hyprland"),
        ("SWAYSOCK", "sway"),
        ("NIRI_SOCKET", "niri"),
        ("WAYFIRE_SOCKET", "Wayfire"),
    ];
    (sockets.iter())
        .find(|(var, _)| env(var).is_some())
        .map(|(_, name)| (*name).to_owned())
        .or_else(|| env("XDG_CURRENT_DESKTOP"))
        .or_else(|| env("XDG_SESSION_DESKTOP"))
        .unwrap_or_default()
}

/// The protocol the session's programs speak to its display server, as
/// logind gives the session's type, or as the sockets they find tell. Not
/// the display manager, which only logs in and starts the session.
fn session(env: &dyn Fn(&str) -> Option<String>) -> String {
    let named = |t: &str| match t {
        "wayland" => "Wayland".to_owned(),
        "x11" => "X11".to_owned(),
        "tty" => "Console".to_owned(),
        other => other.to_owned(),
    };
    (env("XDG_SESSION_TYPE").filter(|t| !t.is_empty() && t != "unspecified"))
        .map(|t| named(&t))
        .or_else(|| env("WAYLAND_DISPLAY").map(|_| "Wayland".to_owned()))
        .or_else(|| env("DISPLAY").map(|_| "X11".to_owned()))
        .unwrap_or_default()
}

/// The display manager systemd starts, by the unit its alias points to, or
/// "none" for a session started from a console.
fn display_manager(root: &Path) -> String {
    let unit = fs::read_link(root.join("etc/systemd/system/display-manager.service"));
    (unit.ok())
        .and_then(|u| Some(u.file_stem()?.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "none".into())
}

/// `user`'s name in full, the first of the comma-separated fields `passwd`
/// keeps for it, where it has one.
fn full_name(passwd: &str, user: &str) -> Option<String> {
    (passwd.lines())
        .find(|l| l.split(':').next() == Some(user))
        .and_then(|l| l.split(':').nth(4))
        .and_then(|gecos| gecos.split(',').next())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// `user`'s number, its own group's number and its home, as its line in
/// `passwd` has them, each empty where it has none.
fn account(passwd: &str, user: &str) -> (String, String, String) {
    let line = (passwd.lines()).find(|l| l.split(':').next() == Some(user));
    let field = |k: usize| {
        (line.and_then(|l| l.split(':').nth(k)))
            .unwrap_or_default()
            .to_owned()
    };
    (field(2), field(3), field(5))
}

/// The groups `group` names `user` a member of, in its order, without the
/// user's own, whose number is `gid`: every account has one, and it says
/// nothing of what the user may do.
fn groups(group: &str, user: &str, gid: &str) -> Vec<String> {
    if user.is_empty() {
        return Vec::new();
    }
    (group.lines())
        .filter_map(|line| {
            let mut fields = line.split(':');
            let (name, _, number, members) =
                (fields.next()?, fields.next(), fields.next(), fields.next()?);
            let member = members.split(',').any(|m| m == user);
            (member && number != Some(gid)).then(|| name.to_owned())
        })
        .collect()
}

/// `user`'s picture under `root`: `.face` in `home`, where display
/// managers and desktops look for it, or else the one AccountsService
/// keeps; none where neither is a file.
fn face(root: &Path, home: &str, user: &str) -> Option<(PathBuf, SystemTime)> {
    let own = (!home.is_empty()).then(|| root.join(home.trim_start_matches('/')).join(".face"));
    let kept = (!user.is_empty()).then(|| root.join("var/lib/AccountsService/icons").join(user));
    own.into_iter().chain(kept).find_map(|path| {
        let meta = fs::metadata(&path).ok().filter(fs::Metadata::is_file)?;
        Some((path, meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
    })
}

/// `user`'s shell, as its line in `passwd` names it.
fn login_shell(passwd: &str, user: &str) -> Option<String> {
    (passwd.lines())
        .find(|l| l.split(':').next() == Some(user))
        .and_then(|l| l.rsplit(':').next())
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

/// The packages installed, as pacman's database or dpkg's counts them, and
/// what manages them: the one, and with pacman the AUR's helpers there are.
fn packages(root: &Path) -> (Option<usize>, Vec<&'static str>) {
    if let Ok(entries) = fs::read_dir(root.join("var/lib/pacman/local")) {
        let n = (entries.flatten())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .count();
        let helpers = ["yay", "paru"]
            .into_iter()
            .filter(|h| root.join("usr/bin").join(h).exists());
        return (Some(n), std::iter::once("pacman").chain(helpers).collect());
    }
    let Ok(status) = fs::read_to_string(root.join("var/lib/dpkg/status")) else {
        return (None, Vec::new());
    };
    let n = (status.lines())
        .filter(|l| *l == "Status: install ok installed")
        .count();
    (Some(n), vec!["dpkg"])
}

/// The machine's name as its firmware gives it: the product's, or the
/// board's where the product's is a placeholder, as on most boards sold
/// alone.
fn machine(root: &Path) -> String {
    let dmi = |f: &str| {
        let text = fs::read_to_string(root.join("sys/devices/virtual/dmi/id").join(f));
        let text = text.unwrap_or_default().trim().to_owned();
        let placeholder = [
            "",
            "To Be Filled By O.E.M.",
            "System Product Name",
            "Default string",
            "Not Applicable",
        ];
        (!placeholder.contains(&text.as_str())).then_some(text)
    };
    (dmi("product_name").or_else(|| dmi("board_name"))).unwrap_or_default()
}

/// The CPU's name without the marks and the clock its makers add.
pub(crate) fn cpu_name(model: &str) -> String {
    let model = model
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "");
    let model = model.split(" @ ").next().unwrap_or_default();
    (model.split_whitespace())
        .filter(|w| !matches!(*w, "CPU" | "Processor"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first GPU's name, as NVIDIA's driver tells it under `root`.
fn nvidia(root: &Path) -> Option<String> {
    let gpus = fs::read_dir(root.join("proc/driver/nvidia/gpus")).ok()?;
    let mut gpus: Vec<_> = gpus.flatten().map(|e| e.path()).collect();
    gpus.sort();
    let text = fs::read_to_string(gpus.first()?.join("information")).ok()?;
    (text.lines())
        .find_map(|l| l.strip_prefix("Model:"))
        .map(|m| m.trim().to_owned())
        .filter(|m| !m.is_empty())
}

/// A GL renderer's name without what it adds after the GPU's, such as
/// "/PCIe/SSE2" or the driver in brackets.
fn short_gpu(renderer: &str) -> String {
    let cut = renderer.find(['/', '(']).unwrap_or(renderer.len());
    renderer[..cut].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, output};

    pub(in crate::widgets::os) fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// An Arch system under a folder `name`, its own.
    fn arch(name: &str) -> Folder {
        let folder = Folder::new(name);
        let root = folder.path();
        let release =
            "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\nLOGO=archlinux-logo\n";
        write(root, "etc/os-release", release);
        write(root, "proc/sys/kernel/hostname", "forge\n");
        write(root, "proc/sys/kernel/osrelease", "6.17.7-arch1-1\n");
        write(root, "proc/uptime", "12645.31 98000.12\n");
        write(root, "proc/1/comm", "systemd\n");
        let cpu = "model name\t: 13th Gen Intel(R) Core(TM) i9-13900K\n";
        write(
            root,
            "proc/cpuinfo",
            &format!("processor\t: 0\n{cpu}\nprocessor\t: 1\n{cpu}"),
        );
        write(
            root,
            "proc/meminfo",
            "MemTotal: 8388608 kB\nMemAvailable: 6291456 kB\n",
        );
        let dmi = "sys/devices/virtual/dmi/id";
        write(
            root,
            &format!("{dmi}/product_name"),
            "To Be Filled By O.E.M.\n",
        );
        write(root, &format!("{dmi}/board_name"), "PRO Z790-A WIFI\n");
        let info = "Model: \t\t NVIDIA GeForce RTX 4090\nIRQ: 190\n";
        write(
            root,
            "proc/driver/nvidia/gpus/0000:01:00.0/information",
            info,
        );
        for p in ["linux-6.17.7.arch1-1", "pacman-7.0.0-1", "zsh-5.9-5"] {
            fs::create_dir_all(root.join("var/lib/pacman/local").join(p)).unwrap();
        }
        write(root, "var/lib/pacman/local/ALPM_DB_VERSION", "9\n");
        write(root, "usr/bin/paru", "");
        let passwd = "root:x:0:0::/root:/usr/bin/bash\ntoni:x:1000:1000::/home/toni:/usr/bin/zsh\n";
        write(root, "etc/passwd", passwd);
        fs::create_dir_all(root.join("etc/systemd/system")).unwrap();
        std::os::unix::fs::symlink(
            "/usr/lib/systemd/system/sddm.service",
            root.join("etc/systemd/system/display-manager.service"),
        )
        .unwrap();
        folder
    }

    /// The environment of Hyprland started without a login shell.
    fn env(key: &str) -> Option<String> {
        match key {
            "USER" => Some("toni".into()),
            "HYPRLAND_INSTANCE_SIGNATURE" => Some("abc".into()),
            "XDG_CURRENT_DESKTOP" => Some("Hyprland:wlroots".into()),
            "XDG_SESSION_TYPE" => Some("wayland".into()),
            _ => None,
        }
    }

    #[test]
    fn the_panel_tells_what_the_system_says_of_itself() {
        let folder = arch("os-arch");
        let info = Info::read(folder.path(), &env);
        assert_eq!(info.name, "Arch Linux");
        assert_eq!(info.user_host, "toni@forge");
        assert_eq!((info.user.as_str(), &info.face), ("toni", &None));
        assert_eq!(
            (info.uid.as_str(), info.home.as_str()),
            ("1000", "/home/toni")
        );
        let facts = info.facts();
        let fact = |name| facts.iter().find(|(n, ..)| *n == name).unwrap().clone();
        assert_eq!(fact("Kernel").1, "6.17.7-arch1-1");
        assert_eq!(fact("Uptime").1, "3 h 30 min");
        let packages = fact("Packages");
        assert_eq!(packages.1, "3", "the folders, not the version file");
        assert_eq!(packages.2, "pacman · paru", "with the helpers installed");
        assert_eq!(fact("Shell").1, "zsh", "from passwd, without $SHELL");
        assert_eq!(fact("Compositor").1, "Hyprland");
        assert_eq!(fact("Display manager").1, "sddm");
        assert_eq!(fact("Init").1, "systemd");
        let session = fact("Session type");
        assert_eq!(session.1, "Wayland");
        assert_eq!(session.2, "", "no XWayland without $DISPLAY");
        let monitors = [("DP-1".to_owned(), "3840×2160 · 1.5× · 144 Hz".to_owned())];
        let hardware = info.hardware(&monitors, None);
        let row = |name: &str| hardware.iter().find(|(n, _)| n == name).unwrap().1.clone();
        assert_eq!(
            row("Machine"),
            "PRO Z790-A WIFI",
            "the board's, past the placeholder"
        );
        assert_eq!(row("CPU"), "13th Gen Intel Core i9-13900K · 2 threads");
        assert_eq!(row("Memory"), "2.0 / 8.0 GiB");
        assert_eq!(row("DP-1"), "3840×2160 · 1.5× · 144 Hz");
        if crate::widgets::stats::gpu_name().is_none() {
            assert_eq!(row("GPU"), "NVIDIA GeForce RTX 4090");
        }
    }

    #[test]
    fn what_is_not_there_is_a_dash_and_the_logo_a_generic_one() {
        let folder = Folder::new("os-bare");
        let info = Info::read(folder.path(), &|_| None);
        assert_eq!(info.name, "Linux");
        let values: Vec<_> = info.facts().into_iter().map(|(_, v, _)| v).collect();
        let want = ["–", "0 s", "–", "–", "–", "–", "none", "–"];
        assert_eq!(
            values, want,
            "a session from a console has no display manager"
        );
        assert_eq!(os_release(folder.path()).logo, "distributor-logo");
        let renderer = Some("AMD Radeon RX 7900 XTX (radeonsi, navi31, LLVM 19.1.7)");
        if crate::widgets::stats::gpu_name().is_none() {
            assert_eq!(info.hardware(&[], renderer)[2].1, "AMD Radeon RX 7900 XTX");
            let soft = info.hardware(&[], Some("llvmpipe (LLVM 19.1.7, 256 bits)"));
            assert_eq!(soft[2].1, "–");
            assert_eq!(soft[4], ("Monitors".into(), "–".into()));
        }
    }

    #[test]
    fn a_compositor_is_named_by_its_socket_before_the_desktop() {
        let sway = |k: &str| (k == "SWAYSOCK").then(|| "/run/sway.sock".to_owned());
        assert_eq!(compositor(&sway), "sway");
        let gnome = |k: &str| (k == "XDG_CURRENT_DESKTOP").then(|| "GNOME".to_owned());
        assert_eq!(compositor(&gnome), "GNOME");
    }

    /// The name in full, the number and the home from `passwd`, and the
    /// groups `group` names the user in, without the user's own, even
    /// where that names it too; `$HOME` goes before the home `passwd`
    /// names.
    #[test]
    fn the_user_is_as_passwd_and_group_have_it() {
        let folder = arch("os-user");
        let root = folder.path();
        let passwd = "root:x:0:0::/root:/bin/bash\ntoni:x:1000:984:Toni L,,,:/home/toni:/bin/zsh\n";
        write(root, "etc/passwd", passwd);
        let group = "wheel:x:998:toni,ada\nusers:x:984:toni\nvideo:x:985:ada\ndocker:x:970:toni\n";
        write(root, "etc/group", group);
        let info = Info::read(root, &env);
        assert_eq!(
            (info.user.as_str(), info.login.as_str()),
            ("Toni L", "toni")
        );
        assert_eq!(
            (info.uid.as_str(), info.home.as_str()),
            ("1000", "/home/toni")
        );
        assert_eq!(info.groups, ["wheel", "docker"]);
        let at_home = |key: &str| match key {
            "HOME" => Some("/srv/toni".to_owned()),
            key => env(key),
        };
        assert_eq!(Info::read(root, &at_home).home, "/srv/toni");
    }

    #[test]
    fn xwayland_is_a_note_beside_the_session_s_type() {
        let folder = arch("os-xwayland");
        let with_x = |k: &str| match k {
            "DISPLAY" => Some(":0".to_owned()),
            _ => env(k),
        };
        let info = Info::read(folder.path(), &with_x);
        let facts = info.facts();
        let session = facts.iter().find(|(n, ..)| *n == "Session type").unwrap();
        assert_eq!(
            (session.1.as_str(), session.2.as_str()),
            ("Wayland", "+ XWayland")
        );
    }

    #[test]
    fn the_session_is_its_type_or_what_its_sockets_tell() {
        let typed = |k: &str| (k == "XDG_SESSION_TYPE").then(|| "x11".to_owned());
        assert_eq!(session(&typed), "X11");
        let socket = |k: &str| (k == "WAYLAND_DISPLAY").then(|| "wayland-1".to_owned());
        assert_eq!(session(&socket), "Wayland");
    }

    #[test]
    fn a_monitor_s_row_has_its_pixels_its_exact_scale_and_its_rate() {
        let at = |size, scale, mode| Output {
            size,
            scale,
            mode,
            ..output(1, "DP-1")
        };
        let fractional = at((2560.0, 1440.0), 2, Some(((3840, 2160), 143_856)));
        let row = ("DP-1".to_owned(), "3840×2160 · 1.5× · 144 Hz".to_owned());
        assert_eq!(monitor_row(&fractional), row);
        let whole = at((1920.0, 1080.0), 1, Some(((1920, 1080), 0)));
        assert_eq!(
            monitor_row(&whole).1,
            "1920×1080 · 1×",
            "no rate without one"
        );
        let unknown = at((1920.0, 1080.0), 2, None);
        assert_eq!(monitor_row(&unknown).1, "1920×1080 · 2×");
    }

    #[test]
    fn os_release_in_usr_lib_serves_where_etc_has_none() {
        let folder = Folder::new("os-usr-lib");
        write(
            folder.path(),
            "usr/lib/os-release",
            "NAME='Debian GNU/Linux'\nLOGO=debian-logo\n",
        );
        let release = os_release(folder.path());
        assert_eq!(release.name, "Debian GNU/Linux");
        assert_eq!(release.logo, "debian-logo");
    }

    #[test]
    fn dpkg_counts_only_what_is_installed() {
        let folder = Folder::new("os-dpkg");
        let status = "Package: a\nStatus: install ok installed\n\nPackage: b\nStatus: deinstall ok config-files\n\nPackage: c\nStatus: install ok installed\n";
        write(folder.path(), "var/lib/dpkg/status", status);
        assert_eq!(packages(folder.path()), (Some(2), vec!["dpkg"]));
    }

    #[test]
    fn a_cpu_s_name_loses_its_marks_and_its_clock() {
        assert_eq!(
            cpu_name("Intel(R) Core(TM) i7-8700 CPU @ 3.20GHz"),
            "Intel Core i7-8700"
        );
        let ryzen = "AMD Ryzen 9 7950X 16-Core Processor";
        assert_eq!(cpu_name(ryzen), "AMD Ryzen 9 7950X 16-Core");
    }

    #[test]
    fn the_distribution_s_colour_is_its_ansi_color() {
        let arch = Rgba::from_rgb(23, 147, 209, 1.0);
        assert_eq!(ansi_color("38;2;23;147;209"), Some(arch));
        assert_eq!(ansi_color("0;38;2;23;147;209"), Some(arch));
        assert_eq!(ansi_color("1;34"), Some(Rgba::from_hex(0x5a8fd9, 1.0)));
        assert_eq!(ansi_color("0;94"), Some(Rgba::from_hex(0x5a8fd9, 1.0)));
        assert_eq!(ansi_color("0;1"), None);
        assert_eq!(ansi_color(""), None);
        let folder = Folder::new("os-ansi");
        write(
            folder.path(),
            "etc/os-release",
            "NAME=Arch\nANSI_COLOR=\"38;2;23;147;209\"\n",
        );
        assert_eq!(os_release(folder.path()).color, Some(arch));
    }
}

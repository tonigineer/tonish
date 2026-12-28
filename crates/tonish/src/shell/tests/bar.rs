use super::*;
use crate::icons::symbols::{Symbol, drawn};
use crate::panel::Component;
use crate::shell::hover::HOVER;
use crate::widgets::network;

/// Where on DP-1's bar the component `is` picks sits, and how long it is.
fn placed(shell: &Shell, is: impl Fn(&Component) -> bool) -> Option<((f32, f32), f32)> {
    let m = &shell.monitors[&OutputId(1)];
    let p = m.panel(SurfaceId(0))?;
    let k = p.components.iter().position(is)?;
    Some((p.middle(k, p.size(m.output.size)), p.components[k].length()))
}

fn is_clock(c: &Component) -> bool {
    matches!(c, Component::Clock(_))
}

/// The pointer on the clock, rested there as long as the hover waits.
fn rested_on_clock(shell: &mut Shell) -> (f32, f32) {
    let (at, _) = placed(shell, is_clock).unwrap();
    shell.moved(bar(), at);
    assert!(shell.popup.is_none(), "not at once");
    let r = shell.resting.as_mut().unwrap();
    r.since = Instant::now() - HOVER;
    shell.to_redraw();
    at
}

/// The clock's own colour takes the accent's place on its hover, but the
/// hover's line runs on from the bar's, in the bar's accent.
#[test]
fn a_hover_s_line_keeps_the_bar_s_colour_whatever_the_widget_s_own() {
    let mut shell = shell_on_dp1(
        r##"return { border = 2, border_color = "accent",
            clock = { look = { color = "#00ff00" } } }"##,
    );
    rested_on_clock(&mut shell);
    let scene = play(&mut shell, 1.0);
    let colors: Vec<_> = scene.shapes.iter().map(|s| s.color()).collect();
    // On its card, the clock's green is in the accent's place, so only
    // the line is in the accent.
    assert!(colors.contains(&shell.theme.primary), "{colors:?}");
}

/// The glows a scene draws in gold, 10 wide: their boxes.
fn glows(scene: &Scene) -> Vec<[renderer::Point; 2]> {
    let gold = renderer::Rgba::from_hex(0xffc40b, 1.0);
    (scene.shapes.iter())
        .filter(|s| s.soft() == 10.0 && s.color() == gold)
        .map(|s| s.bounds())
        .collect()
}

/// A line 2 wide that glows 10 wide in gold, at full strength.
const GLOWING: &str =
    r##"border = 2, border_glow = { width = 10, strength = 1, color = "#ffc40b" }"##;

/// Along the bottom alone, where the bar's line is: the shipped shadow
/// falls 11 down. In a frame its surface keeps none, and the frame's
/// surfaces beside it hold its glow.
#[test]
fn the_bar_s_surface_has_room_for_its_glow_and_draws_it_under_its_line() {
    let shade = |text: &str| {
        let mut shell = shell_on_dp1(text);
        spec(&mut shell, DP1, "panel").unwrap().shade
    };
    assert_eq!(shade("return { border = 2 }"), (0, 0, 11, 0));
    let wide = "return { border = 2, border_glow = { width = 20 } }";
    assert_eq!(shade(wide), (0, 0, 20, 0));
    let unlined = "return { border_glow = { width = 20 } }";
    assert_eq!(shade(unlined), (0, 0, 11, 0));
    let framed = "return { border = 2, border_glow = { width = 20 }, frame = { width = 8 } }";
    assert_eq!(shade(framed), (0, 0, 0, 0));

    let mut shell = shell_on_dp1(&format!("return {{ {GLOWING} }}"));
    let on = panel_on(&mut shell);
    let scene = paint(&mut shell, on);
    assert_eq!(glows(&scene).len(), 1);
    let outline = shell.theme.outline;
    let glow = scene.shapes.iter().position(|s| s.soft() == 10.0).unwrap();
    let line = scene.shapes.iter().position(|s| s.color() == outline);
    assert!(Some(glow) < line, "{glow} and {line:?}");
}

/// Below the bar, whose own glow ends 12 under its 44.
#[test]
fn a_hover_glows_round_its_line_as_the_bar_does() {
    let mut shell = shell_on_dp1(&format!("return {{ {GLOWING} }}"));
    rested_on_clock(&mut shell);
    let scene = play(&mut shell, 1.0);
    let glows = glows(&scene);
    assert!(
        glows.iter().any(|[_, p1]| p1.y > 44.0 + 12.0 + 4.0),
        "{glows:?}"
    );
}

#[test]
fn resting_on_the_clock_shows_its_hover_which_takes_no_pointer() {
    let mut shell = shell_on_dp1(SHIPPED);
    rested_on_clock(&mut shell);
    assert_eq!(shell.content, Content::Hover("clock"));
    let p = shell.popup.as_ref().unwrap();
    assert!(p.is_passive() && !p.spec.grab && p.spec.input.is_empty());
    play(&mut shell, 1.0);
    // Free of the bar, which it hangs from but never docks to, and staying
    // so.
    let p = shell.popup.as_ref().unwrap();
    assert!(p.out(), "free of the bar");
    let (x0, y0, x1, y1) = card_rect(&shell);
    assert!(y1 - y0 < 90.0 && x1 - x0 < 320.0, "{:?}", card_rect(&shell));
    // Once for each time the pointer comes onto it.
    shell.close();
    play(&mut shell, 2.0);
    shell.to_redraw();
    assert!(shell.popup.is_none() || shell.popup.as_ref().unwrap().gone());
}

/// Under the clock, alone in the middle of the bar.
#[test]
fn resting_on_the_clock_hangs_its_badge_from_the_bar_s_edge() {
    let mut shell = shell_on_dp1(&clock_and(""));
    let at = rested_on_clock(&mut shell);
    play(&mut shell, 1.0);
    let [a, b] = shell.popup.as_ref().unwrap().rect();
    assert!(
        (a.y - 44.0).abs() < 0.01,
        "on the bar's edge, with no gap: {a:?}"
    );
    let middle = (a.x + b.x) / 2.0;
    assert!((middle - at.0).abs() < 0.5, "{middle} under {at:?}");
}

/// The clock at the end of a bar 400 long, the badge as near under it as
/// leaves its concave corners on the bar's straight edge.
#[test]
fn a_badge_near_the_bar_s_end_keeps_its_inverse_corners_on_the_bar() {
    let source = r#"return { bar = { length = 400 },
        widgets = { left = {}, center = {}, right = { "clock" } } }"#;
    let mut shell = shell_on_dp1(source);
    let at = rested_on_clock(&mut shell);
    let at = on_popup(&mut shell, at);
    play(&mut shell, 1.0);
    let p = shell.popup.as_ref().unwrap();
    let [a, b] = p.rect();
    let corners = shell.monitors[&OutputId(1)].config.hover.inverse_radius;
    let end = p.edge.straight.1;
    assert!(
        (b.x + corners - end).abs() < 0.5,
        "{b:?}, {corners} before {end}"
    );
    assert!(
        (a.x + b.x) / 2.0 < at.0 - 1.0,
        "short of the clock's middle"
    );
}

/// The clock at the end of the shipped bar, which spans the monitor and
/// draws itself: its badge in the corner, its side on the monitor's edge,
/// as a panel that opens there lies.
#[test]
fn at_the_end_of_a_bar_that_spans_the_monitor_a_hover_lies_against_the_monitor_s_edge() {
    let source = r#"return { widgets = { left = {}, center = {}, right = { "clock" } } }"#;
    let mut shell = shell_on_dp1(source);
    let at = rested_on_clock(&mut shell);
    play(&mut shell, 1.0);
    let line = hover_line(&shell);
    let p = shell.popup.as_ref().unwrap();
    let [a, b] = p.rect();
    assert!((b.x + line - 1920.0).abs() < 0.01, "{b:?}");
    assert!(a.x < at.0 && at.0 < b.x, "under the clock at {at:?}");
    let flush = place::hover_flush(p, line).map(|(end, c)| (end, c.edge));
    assert_eq!(flush, Some((1, 1920.0)));
}

/// The bar a little longer than the badge, shorter than it with its
/// concave corners: the bar grows into it, from its middle, rather than
/// the badge's corners shrinking to the room left either side.
#[test]
fn on_a_bar_too_short_for_its_corners_a_hover_is_the_bar_s_island() {
    let widgets = r#"widgets = { left = {}, center = {}, right = { "clock" } }"#;
    let length = |shell: &Shell| {
        let [a, b] = shell.popup.as_ref().unwrap().rect();
        b.x - a.x
    };
    let mut long = shell_on_dp1(&format!("return {{ {widgets} }}"));
    rested_on_clock(&mut long);
    play(&mut long, 1.0);
    let bar = length(&long) + 6.0;
    let mut shell = shell_on_dp1(&format!(
        "return {{ bar = {{ length = {bar} }}, {widgets} }}"
    ));
    rested_on_clock(&mut shell);
    let scene = play(&mut shell, 1.0);
    let p = shell.popup.as_ref().unwrap();
    assert!(p.grows_bar());
    assert_eq!(p.pose().island, 1.0);
    let ends = p.edge.bar.unwrap().ends;
    let [a, b] = drawn_box(&shell);
    assert!(
        (a.x - ends.0).abs() < 0.5 && (b.x - ends.1).abs() < 0.5,
        "where the bar is, {ends:?}: {a:?} {b:?}"
    );
    assert!(
        (b.x - a.x - bar).abs() < 0.5,
        "as long as the bar: {a:?} {b:?}"
    );
    assert_eq!(crate::testing::melted(&scene).len(), 1, "one shape");
}

#[test]
fn off_the_clock_its_hover_folds() {
    let mut shell = shell_on_dp1(SHIPPED);
    rested_on_clock(&mut shell);
    play(&mut shell, 1.0);
    shell.moved(bar(), (400.0, 20.0));
    assert!(shell.popup.as_ref().unwrap().closing());
    shell.left(bar());
    assert!(shell.resting.is_none());
}

#[test]
fn a_click_on_the_clock_opens_its_panel_in_its_hover_s_place() {
    let mut shell = shell_on_dp1(SHIPPED);
    let at = rested_on_clock(&mut shell);
    play(&mut shell, 1.0);
    shell.pressed(bar(), at, Button::Left);
    assert_eq!(shell.content, Content::Widget("clock"));
    let p = shell.popup.as_ref().unwrap();
    assert!(!p.is_passive() && p.spec.grab && !p.closing());
    play(&mut shell, 1.5);
    let (x0, y0, x1, y1) = card_rect(&shell);
    assert_eq!((x1 - x0, y1 - y0), (440.0, 295.0));
    assert_eq!(y0, 44.0);
}

/// The clock's own `look.hover` over the shell's `hover.form`: a line
/// under the shell's card is as deep as the shell's line, and shallower
/// than its card.
#[test]
fn resting_on_the_clock_shows_its_hover_in_its_own_form_over_the_shell_s() {
    let depth = |source: &str| {
        let mut shell = shell_on_dp1(source);
        rested_on_clock(&mut shell);
        play(&mut shell, 1.0);
        let (_, y0, _, y1) = card_rect(&shell);
        y1 - y0
    };
    let line = depth("return { hover = { form = HoverForm.Line } }");
    let card = depth("return { hover = { form = HoverForm.Card } }");
    let own = depth(
        "return { hover = { form = HoverForm.Card }, \
         clock = { look = { hover = HoverForm.Line } } }",
    );
    assert_eq!(own, line);
    assert!(line < card, "{line} {card}");
}

/// The clock's line, its day and its week: side by side under a bar along
/// the top, and beside a bar down a side one over the other, on a badge
/// narrower and taller for it, which what it says is laid out on as the
/// badge is sized.
#[test]
fn on_a_side_bar_a_hover_s_room_is_its_stacked_line_s() {
    let held = |bar: &str| {
        let fields = format!("{bar} hover = {{ form = HoverForm.Line }}");
        let mut shell = shell_on_dp1(&clock_and(&fields));
        rested_on_clock(&mut shell);
        let scene = play(&mut shell, 1.0);
        let [a, b] = shell.popup.as_ref().unwrap().rect();
        let mut written: Vec<f32> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.bounds())
            .filter(|[p, q]| a.x <= p.x && q.x <= b.x && a.y <= p.y && q.y <= b.y)
            .map(|[p, q]| (p.y + q.y) / 2.0)
            .collect();
        written.sort_by(f32::total_cmp);
        let rows = 1 + written.windows(2).filter(|w| w[1] - w[0] > 8.0).count();
        ((b.x - a.x, b.y - a.y), rows)
    };
    let (line, on_line) = held("");
    let (stack, stacked) = held("bar = { orientation = Orientation.Vertical },");
    assert_eq!((on_line, stacked), (1, 2));
    assert!(stack.0 < line.0, "{stack:?} {line:?}");
    assert!(stack.1 > line.1 + 10.0, "{stack:?} {line:?}");
}

/// A widget with nothing in the form asked for shows no hover: the
/// launcher has no pictures, though it has a card.
#[test]
fn resting_on_a_widget_without_its_form_shows_nothing() {
    let is_launcher = |c: &Component| matches!(c, Component::Launcher(_));
    for (form, shows) in [("Pictures", false), ("Card", true)] {
        let mut shell = shell_on_dp1(&format!(
            "return {{ widgets = {{ left = {{}}, center = {{}}, right = {{ \"launcher\" }} }}, \
             launcher = {{ look = {{ hover = HoverForm.{form} }} }} }}"
        ));
        let (at, _) = placed(&shell, is_launcher).unwrap();
        shell.moved(bar(), at);
        assert_eq!(shell.resting.is_some(), shows, "{form}");
    }
}

#[test]
fn without_a_hover_resting_on_the_clock_shows_nothing() {
    let mut shell = shell_on_dp1("return { clock = { hover = \"\" } }");
    let (at, _) = placed(&shell, is_clock).unwrap();
    shell.moved(bar(), at);
    assert!(shell.resting.is_none());
    shell.to_redraw();
    assert!(shell.popup.is_none());
}

/// A bar with the traffic and the clock on it, and the panel of widget
/// `name` open from it.
fn showing(name: &str) -> (Shell, [renderer::Point; 2]) {
    // Without the ping, which would reach the network.
    let source = "return { widgets = { right = { \"net\", \"clock\" } }, net = { ping = false } }";
    let mut shell = shell_on_dp1(source);
    assert_eq!(shell.message(&format!("{name} open")).text, "ok");
    play(&mut shell, 1.0);
    let rect = shell.popup.as_ref().unwrap().rect();
    (shell, rect)
}

#[test]
fn a_widget_s_panel_is_drawn_again_as_the_pointer_moves_over_it() {
    for name in ["clock", "net"] {
        let (mut shell, [p0, p1]) = showing(name);
        shell.to_redraw();
        let inside = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        shell.moved(POPUP, inside);
        assert_eq!(shell.panel_pointer, Some(inside));
        let drawn = shell.to_redraw();
        assert_eq!(drawn, Redraw::Surfaces(vec![POPUP]), "{name}");
        shell.left(POPUP);
        assert_eq!(shell.panel_pointer, None);
    }
}

/// The traffic's interfaces, under its panel's title, are a button, which
/// opens their list; closing the panel closes the list.
#[test]
fn a_press_on_the_traffic_s_interfaces_opens_their_list_until_the_panel_closes() {
    let (mut shell, [p0, _]) = showing("net");
    let g = |v: f32| v * shell.monitors[&OutputId(1)].config.font.size / 13.0;
    // Under the title, at its start, as the panels of two figures have it.
    use crate::widgets::sheet::{INSET, PAIR_UNDER};
    let names = (p0.x + g(INSET + 10.0), p0.y + g(PAIR_UNDER));
    assert_eq!(shell.cursor(POPUP, names), engine::Cursor::Pointer);
    shell.to_redraw();
    shell.pressed(POPUP, names, Button::Left);
    assert!(crate::widgets::net::listing());
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![POPUP]));
    shell.close();
    assert!(!crate::widgets::net::listing());
}

#[test]
fn the_traffic_is_gathered_only_for_a_bar_that_holds_its_widget() {
    let source =
        "return { widgets = { right = { \"net\" } }, net = { ping = false, ping_every = 9 } }";
    let shell = shell_on_dp1(source);
    assert_eq!(shell.traffic().map(|n| n.ping_every), Some(9.0));
    assert_eq!(
        shell_on_dp1(SHIPPED).traffic(),
        None,
        "not on the shipped bar"
    );
}

/// The network in the middle of the bar, beside the traffic without its
/// ping, which would reach the network, and the clock, drawn on Wi-Fi at
/// `signal`.
fn network_on_wifi(signal: u8) -> (Shell, On) {
    let source = r#"return { widgets = { left = {}, center = { "network", "net", "clock" }, right = {} },
        net = { ping = false } }"#;
    let mut shell = shell_on_dp1(source);
    let on = panel_on(&mut shell);
    network::show_wifi(signal);
    paint(&mut shell, on);
    (shell, on)
}

/// A picture the icons' thread has drawn, such as a VPN country's flag,
/// shows on the network's open panel, as an app's icon does on the
/// launcher's.
#[test]
fn an_icon_arriving_draws_the_network_s_panel_again() {
    let (mut shell, _) = network_on_wifi(82);
    click_on_bar(&mut shell, network::NAME);
    play(&mut shell, 1.5);
    assert_eq!(shell.content, Content::Widget(network::NAME));
    shell.to_redraw();
    assert_eq!(shell.to_redraw(), Redraw::Nothing, "at rest");
    crate::icons::arrive();
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![POPUP]));
}

/// The network's sonar sends a wave out as the signal moves by an arc.
#[test]
fn a_bar_draws_frames_while_a_widget_on_it_moves() {
    let (mut shell, on) = network_on_wifi(82);
    network::show_wifi(30);
    paint(&mut shell, on);
    assert!(shell.animating(on), "while the wave runs");
    let start = Instant::now();
    assert!(crate::testing::until(|| !shell.animating(on)));
    let over = start.elapsed();
    assert!(over < std::time::Duration::from_secs(1), "{over:?}");
}

#[test]
fn a_bar_at_rest_asks_for_no_frames() {
    let (mut shell, on) = network_on_wifi(82);
    assert!(!shell.animating(on), "a first draw");
    // As many arcs as before.
    network::show_wifi(70);
    paint(&mut shell, on);
    assert!(!shell.animating(on), "a reading with no change to show");
}

#[test]
fn the_system_s_and_the_gpu_s_figures_follow_the_bars_that_hold_them() {
    let source = "return { widgets = { right = { \"system\", \"gpu\" } }, gpu = { device = 2 } }";
    let mut shell = shell_on_dp1(source);
    assert!(shell.holding("system").is_some());
    assert_eq!(shell.holding("gpu").map(|m| m.config.gpu.device), Some(2.0));
    assert!(
        shell_on_dp1(SHIPPED).holding("system").is_none(),
        "not on the shipped bar"
    );
    // They answer to a widget's messages, and their panels hang from them.
    assert_eq!(shell.message("system toggle").text, "opened");
    assert_eq!(shell.message("gpu open").text, "ok");
    assert_eq!(shell.content, Content::Widget("gpu"));
    // Without a bar that holds it, from what nothing has read yet.
    let reply = shell_on_dp1(SHIPPED).message("gpu").text;
    assert_eq!(reply, "no figures");
}

/// The pictures of every widget that draws one on the bar, with the box
/// the settings give them: as high as the box where the bar has room, and
/// as high as each other on a bar too thin for it, where each widget is
/// scaled down to fit. Badges on them are smaller.
#[test]
fn every_widget_s_picture_on_the_bar_is_as_high_as_the_box() {
    let widgets = r#"{ "system", "gpu", "sound", "network", "bluetooth", "updates", "launcher" }"#;
    for (thickness, size, room) in [(44.0, 16.0, 16.0), (14.0, 24.0, 14.0)] {
        let source = format!(
            r#"return {{ bar = {{ thickness = {thickness} }}, icons = {{ size = {size} }},
                widgets = {{ left = {widgets}, center = {{}}, right = {{}} }} }}"#
        );
        let mut shell = shell_on_dp1(&source);
        let on = panel_on(&mut shell);
        let (_, icons) = drawn(|| paint(&mut shell, on));
        let high = icons.iter().map(|d| d.side).fold(0.0, f32::max);
        assert!(high <= room, "{high} on a bar {thickness} thick");
        if thickness > size {
            assert_eq!(high, size);
        }
        for symbol in [Symbol::Cpu, Symbol::Memory, Symbol::Gpu, Symbol::Search] {
            let drawn = icons.iter().find(|d| d.symbol == symbol);
            assert_eq!(drawn.map(|d| d.side), Some(high), "{symbol:?}");
        }
        let speaker = icons
            .iter()
            .find(|d| matches!(d.symbol, Symbol::Speaker(_) | Symbol::Muted));
        assert_eq!(speaker.map(|d| d.side), Some(high), "the speaker");
    }
}

/// The workspaces in the middle of the bar, in a made-up desktop where
/// Hyprland doesn't run, and the clock at its start, whose panel is open.
fn workspaces_beside_an_open_panel() -> Shell {
    let source =
        "return { widgets = { left = { \"clock\" }, center = { \"workspaces\" }, right = {} } }";
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    let mut shell = shell_on_dp1(source);
    assert_eq!(shell.message("clock open").text, "ok");
    play(&mut shell, 1.0);
    shell
}

/// The part of a step the workspaces on DP-1's bar have been turned.
fn workspaces_wheel(shell: &Shell) -> f32 {
    let m = &shell.monitors[&OutputId(1)];
    (m.screen.panels.iter().flat_map(|p| &p.components))
        .find_map(|c| match c {
            Component::Workspaces(w) => Some(w.wheel()),
            _ => None,
        })
        .unwrap()
}

/// Hyprland's grab keeps the wheel over the bar on the popup, as it does
/// the pointer. A part of a step, which switches no workspace until the
/// steps make a whole one, so that the test leaves the desktop it runs on
/// alone.
#[test]
fn the_wheel_over_the_bar_through_the_popup_reaches_its_widget() {
    let mut shell = workspaces_beside_an_open_panel();
    let at = widget_on_bar(&mut shell, "workspaces");
    let at = on_popup(&mut shell, at);
    shell.scrolled(POPUP, at, engine::Scroll::Steps(0.25), None);
    assert_eq!(workspaces_wheel(&shell), 0.25);
}

/// What Hyprland sends for a click on the clock while the pointer rests on
/// it: the bar loses the pointer to the grab's surface as the grab starts,
/// at the same point, and has it back as the grab ends. The first click
/// opens the clock's panel, and the second, on the popup over the bar,
/// closes it.
fn clicked_twice_where_it_rests(shell: &mut Shell) -> (f32, f32) {
    let (at, _) = placed(shell, is_clock).unwrap();
    let over = on_popup(shell, at);
    shell.moved(bar(), at);
    shell.pressed(bar(), at, Button::Left);
    assert_eq!(shell.content, Content::Widget("clock"));
    shell.left(bar());
    shell.moved(POPUP, over);
    shell.pressed(POPUP, over, Button::Left);
    shell.popup_dismissed();
    assert!(folding(shell));
    shell.left(POPUP);
    shell.moved(bar(), at);
    at
}

/// Once the panel has folded, and the pointer has rested as long as the
/// hover waits.
fn folded_and_rested(shell: &mut Shell) {
    play(shell, 2.0);
    shell.to_redraw();
    assert!(shell.popup.is_none(), "folded");
    if let Some(r) = &mut shell.resting {
        r.since = Instant::now() - HOVER;
    }
    shell.to_redraw();
}

#[test]
fn after_a_click_closes_its_panel_the_hover_stays_away_while_the_pointer_rests() {
    let mut shell = shell_on_dp1(SHIPPED);
    clicked_twice_where_it_rests(&mut shell);
    folded_and_rested(&mut shell);
    assert!(shell.popup.is_none(), "no hover");
}

#[test]
fn after_a_click_the_hover_shows_again_once_the_pointer_has_moved_off_and_back() {
    let mut shell = shell_on_dp1(SHIPPED);
    let at = clicked_twice_where_it_rests(&mut shell);
    shell.moved(bar(), (400.0, 20.0));
    shell.moved(bar(), at);
    folded_and_rested(&mut shell);
    assert_eq!(shell.content, Content::Hover("clock"));
}

/// As sway sends it: the bar keeps the pointer through the grab.
#[test]
fn a_click_keeps_the_hover_away_while_the_pointer_moves_about_its_widget() {
    let mut shell = shell_on_dp1(SHIPPED);
    let (at, _) = placed(&shell, is_clock).unwrap();
    shell.moved(bar(), at);
    shell.pressed(bar(), at, Button::Left);
    let near = (at.0 + 3.0, at.1 + 1.0);
    shell.moved(bar(), near);
    shell.pressed(bar(), near, Button::Left);
    assert!(folding(&shell));
    shell.moved(bar(), at);
    folded_and_rested(&mut shell);
    assert!(shell.popup.is_none(), "no hover");
}

// ── A hover the bar grows into ───────────────────────────────────────────────

/// A bar 160 long, from 880 to 1040, which hangs from a frame 8 wide, with
/// the clock alone in its middle: the clock's hover, 193 long as a badge
/// on a longer bar, is too long for it with its concave corners.
const SHORT: &str = r#"return { widgets = { left = {}, center = { "clock" }, right = {} },
    bar = { length = 160, inverse_radius = 14 }, frame = { width = 8, inverse_radius = 16 } }"#;

/// [`SHORT`] with a bar 400 long, from 760 to 1160, which the hover fits
/// under.
const LONG: &str = r#"return { widgets = { left = {}, center = { "clock" }, right = {} },
    bar = { length = 400, inverse_radius = 14 }, frame = { width = 8, inverse_radius = 16 } }"#;

/// Settings `source`, the pointer rested on the clock as long as the hover
/// waits, the hover's first frame drawn, as the engine shows it, with the
/// bar's surface.
fn rested_on_the_clock_of(source: &str) -> (Shell, On) {
    let mut shell = shell_on_dp1(source);
    let on = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.moved(on, at);
    shell.resting.as_mut().unwrap().since = Instant::now() - HOVER;
    shell.to_redraw();
    assert_eq!(shell.content, Content::Hover("clock"));
    (shell, on)
}

/// From behind the bar, where the frame holds it, to below its edge, and
/// as long as its badge is on a bar long enough for it, rather than the
/// badge hanging from the bar's middle past its round ends.
#[test]
fn a_hover_longer_than_the_bar_is_the_bar_s_island() {
    let (mut long, _) = rested_on_the_clock_of(LONG);
    play(&mut long, 1.0);
    let [a, b] = long.popup.as_ref().unwrap().rect();
    let (length, below) = (b.x - a.x, b.y);
    let (mut shell, _) = rested_on_the_clock_of(SHORT);
    let scene = play(&mut shell, 1.0);
    let p = shell.popup.as_ref().unwrap();
    assert!(p.grows_bar() && p.is_passive());
    assert_eq!(p.pose().island, 1.0);
    let [a, b] = drawn_box(&shell);
    assert!(a.y < 8.0, "from behind the bar: {a:?}");
    assert!((b.y - below).abs() < 0.5, "{b:?}, not {below}");
    assert!(
        ((b.x - a.x) - length).abs() < 0.5,
        "{a:?} {b:?}, not {length}"
    );
    assert!((a.x + b.x - 1920.0).abs() < 0.5, "in the bar's middle");
    assert_eq!(crate::testing::melted(&scene).len(), 1, "one shape");
    // What it says, below the bar's edge and inside the island.
    let says = (scene.shapes.iter().map(|s| s.bounds()))
        .filter(|[p, q]| p.y > 44.0 && q.y < b.y && p.x > a.x && q.x < b.x);
    assert!(says.count() > 3);
}

/// Every frame from the first, with the bar's widgets at full strength,
/// where a panel the bar grows into hides them.
#[test]
fn the_bar_s_widgets_stay_on_its_island_hover() {
    let held = bar_holds(&mut shell_on_dp1(SHORT));
    assert!(!held.is_empty());
    let (mut shell, _) = rested_on_the_clock_of(SHORT);
    for frame in 0..60 {
        let scene = play(&mut shell, if frame == 0 { 0.0 } else { 1.0 / 60.0 });
        assert_eq!(holds(&scene, &held), Some(255), "{frame}");
    }
}

/// On the bar 400 long: a badge below the bar's edge, with the bar's
/// surface drawing the bar under it.
#[test]
fn a_hover_that_fits_under_the_bar_hangs_as_a_badge() {
    let (mut shell, on) = rested_on_the_clock_of(LONG);
    play(&mut shell, 1.0);
    let p = shell.popup.as_ref().unwrap();
    assert!(!p.grows_bar() && p.bar().is_none());
    assert_eq!(p.pose().island, 0.0);
    assert_eq!(p.rect()[0].y, 44.0, "on the bar's edge");
    shell.drew(POPUP, FRAME);
    shell.to_redraw();
    assert!(!paint(&mut shell, on).shapes.is_empty());
}

/// Frame by frame, as the engine shows each surface's frames: the island
/// folds back to the bar's box, from 880 to 1040 and down to the bar's
/// edge, a little at each frame, and at every frame either the popup
/// shows the bar's widgets or the bar's surface draws itself.
#[test]
fn the_island_hover_shrinks_back_into_the_bar_as_it_goes() {
    let held = bar_holds(&mut shell_on_dp1(SHORT));
    let (mut shell, on) = rested_on_the_clock_of(SHORT);
    play(&mut shell, 1.0);
    shell.drew(POPUP, FRAME);
    assert!(redraws(&mut shell, on));
    assert!(
        paint(&mut shell, on).shapes.is_empty(),
        "the popup draws it"
    );
    shell.drew(on, FRAME);
    shell.left(on);
    assert!(going(&shell));
    let mut boxes = Vec::new();
    let mut bar_shows = false;
    while shell.popup.is_some() {
        assert!(boxes.len() < 300, "still folding: {:?}", boxes.last());
        boxes.push(drawn_box(&shell));
        let popup_shows = holds(&play(&mut shell, 1.0 / 60.0), &held) == Some(255);
        shell.drew(POPUP, FRAME);
        if redraws(&mut shell, on) {
            bar_shows = !paint(&mut shell, on).shapes.is_empty();
            shell.drew(on, FRAME);
        }
        assert!(
            popup_shows || bar_shows,
            "neither, after {} frames",
            boxes.len()
        );
    }
    assert!(bar_shows, "the bar draws itself once the popup has gone");
    let length = |[a, b]: &[Point; 2]| b.x - a.x;
    assert!(
        boxes
            .windows(2)
            .all(|w| length(&w[1]) <= length(&w[0]) + 0.1),
        "{boxes:?}"
    );
    let shrinking = boxes
        .windows(2)
        .filter(|w| length(&w[1]) < length(&w[0]) - 0.1);
    assert!(shrinking.count() >= 3, "{boxes:?}");
    let [a, b] = *boxes.last().unwrap();
    assert!(
        (a.x - 880.0).abs() < 0.5 && (b.x - 1040.0).abs() < 0.5,
        "{a:?} {b:?}"
    );
    assert!((b.y - 44.0).abs() < 0.5, "{b:?}");
}

/// The clock's hover drawn again as the time changes stays the island, at
/// its size, rather than shrinking to a badge's and growing back at each
/// reading.
#[test]
fn an_island_hover_stays_the_island_as_its_widget_changes() {
    let (mut shell, _) = rested_on_the_clock_of(SHORT);
    play(&mut shell, 1.0);
    let before = drawn_box(&shell);
    shell.hover_changed("clock");
    play(&mut shell, 1.0);
    let p = shell.popup.as_ref().unwrap();
    assert!(p.grows_bar() && !p.closing());
    assert_eq!(p.pose().island, 1.0);
    assert_eq!(drawn_box(&shell), before);
}

/// It shows while the pointer rests, under the bar's widgets, which a
/// wobble as it lands would draw the eye from.
#[test]
fn an_island_hover_lands_without_a_shake() {
    let (mut shell, _) = rested_on_the_clock_of(SHORT);
    for _ in 0..90 {
        play(&mut shell, 1.0 / 60.0);
        let pose = shell.popup.as_ref().unwrap().pose();
        assert_eq!((pose.landing, pose.ripple), (0.0, None));
    }
}

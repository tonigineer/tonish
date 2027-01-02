//! An icon dragged: along the bar, where it moves; onto the chevron, the
//! panel under it or the apps out of it on the bar, where it hides; and
//! from there onto the bar, where it shows. A press let go where it was is
//! a click instead, which is why a left press on an icon waits for the
//! release.

use tracing::debug;

use super::arrange::{self, Arranged};
use super::sni::Item;
use super::view::{Drag, Showing, Taken, View, Where, view};
use super::{DRAG, Tray, activate};
use crate::widgets::{Held, Pressed};

/// The app whose item is `key`, of those that show.
pub(super) fn item<'a>(a: &'a Arranged, key: &str) -> Option<&'a Item> {
    (a.bar.iter().chain(&a.hidden)).find(|i| i.key == key)
}

/// Whether the pointer at `held` is where the icon was taken, a press let
/// go there being a click.
fn still(taken: Taken, held: Held) -> bool {
    match (taken, held) {
        (Taken::Bar(from), Held::Bar(along)) => (along - from).abs() <= DRAG,
        (Taken::Grid(from), Held::Panel(at, _)) => (at.x - from.x).hypot(at.y - from.y) <= DRAG,
        _ => false,
    }
}

/// The place among `slots` nearest `x` along them, at `xs`: one of them,
/// where the room a dragged icon would land in is among them, or else the
/// place between two, before the first or after the last.
fn place(slots: &[Option<&Item>], xs: &[f32], x: f32) -> usize {
    if slots.contains(&None) {
        (0..xs.len())
            .min_by(|&i, &j| (xs[i] - x).abs().total_cmp(&(xs[j] - x).abs()))
            .unwrap_or(0)
    } else {
        xs.iter().filter(|&&c| c < x).count()
    }
}

/// Where the app's item shows, before it is dragged.
fn home(a: &Arranged, key: &str) -> Where {
    let among = |items: &[Item]| items.iter().position(|i| i.key == key);
    (among(&a.bar).map(Where::Bar))
        .or_else(|| among(&a.hidden).map(Where::Hidden))
        .unwrap_or(Where::Away)
}

impl Drag {
    /// Dragged from here on, with its room open where it was at first, so
    /// that nothing shifts under the pointer.
    fn start(&mut self, a: &Arranged) {
        if !self.moved {
            (self.moved, self.to) = (true, home(a, &self.key));
        }
    }
}

impl Tray {
    /// Whether `held` is further from where the icon was `taken` than a drop
    /// on the chevron reaches. A chevron that no app waits under comes at the
    /// tray's start, where the first icon was: any nearer, it would come
    /// under the pointer, and a click that slips a little would hide the app.
    fn far(&self, taken: Taken, held: Held) -> bool {
        let reach = (self.icon + self.overflow.chevron_gap) / 2.0 * self.k;
        match (taken, held) {
            (Taken::Bar(from), Held::Bar(along)) => (along - from).abs() > reach,
            _ => true,
        }
    }

    /// Where the icon dragged would land, let go at `held`, against what
    /// shows now, which has its room where the last motion had it land.
    fn target(&self, held: Held, a: &Arranged, view: &View) -> Where {
        let shown = self.shown(a, view);
        match held {
            Held::Bar(along) => {
                let places = self.places(&shown, view);
                let x = along / self.k + places.length / 2.0;
                // Off the tray along the bar by more than an icon.
                if x < -self.icon || x > places.length + self.icon {
                    return Where::Away;
                }
                let hidden = (shown.hidden.iter()).filter(|i| i.is_some()).count();
                if let Some(c) = places.chevron
                    && x <= c + (self.icon + self.overflow.chevron_gap) / 2.0
                {
                    return Where::Hidden(hidden);
                }
                let out = (places.hidden.iter()).any(|&(_, out)| out >= 0.5);
                if out
                    && let Some(&(last, _)) = places.hidden.last()
                    && x <= last + (self.icon + self.gap) / 2.0
                {
                    let xs: Vec<f32> = places.hidden.iter().map(|&(x, _)| x).collect();
                    return Where::Hidden(place(&shown.hidden, &xs, x));
                }
                Where::Bar(place(&shown.bar, &places.bar, x))
            }
            Held::Panel(at, [p0, _]) if view.showing == Some(Showing::Grid) => {
                let n = shown.hidden.len();
                // The cells there are, and the one after the last, where
                // the icon would land after the others.
                let cells = if shown.hidden.contains(&None) {
                    n
                } else {
                    n + 1
                };
                let near = |i: usize| {
                    let c = self.cell_middle(i, n.max(1), p0);
                    (c.x - at.x).hypot(c.y - at.y)
                };
                let i = (0..cells).min_by(|&i, &j| near(i).total_cmp(&near(j)));
                Where::Hidden(i.unwrap_or(0))
            }
            Held::Panel(..) | Held::Away => Where::Away,
        }
    }

    /// The pointer went to `held` with an icon held. Returns whether what
    /// shows changed: once it has moved past [`DRAG`], or off what it was
    /// taken from, it is dragged.
    pub(super) fn hold_moved(&self, held: Held) -> bool {
        let a = self.arranged();
        let mut view = view();
        let Some(d) = view.drag.as_mut() else {
            return false;
        };
        if !d.moved && still(d.taken, held) {
            return false;
        }
        d.start(&a);
        let to = self.target(held, &a, &view);
        if let Some(d) = view.drag.as_mut() {
            (d.at, d.to) = (held, to);
            // Not before `target`, which `held` is measured for as the tray
            // showed until now, without the chevron.
            d.far |= self.far(d.taken, held);
        }
        true
    }

    /// The button went up at `held`: where it was taken, a click, which
    /// activates the app and folds a loose card; dragged, a drop, which
    /// sets where the app shows.
    pub(super) fn drop_at(&self, held: Held) -> Pressed {
        let a = self.arranged();
        let mut view = view();
        let Some(d) = view.drag.clone() else {
            return Pressed::Nothing;
        };
        let click = !d.moved && still(d.taken, held);
        let to = if click || held == Held::Away {
            Where::Away
        } else {
            if let Some(d) = view.drag.as_mut() {
                d.start(&a);
            }
            self.target(held, &a, &view)
        };
        view.drag = None;
        drop(view);
        let Some(item) = item(&a, &d.key) else {
            return Pressed::Nothing;
        };
        if click {
            activate(item);
            return Pressed::Close;
        }
        let change = arrange::dropped(&a, &self.rules, &item.title, to);
        if change.is_empty() {
            return Pressed::Nothing;
        }
        debug!(app = %item.title, to = ?to, "tray drop");
        Pressed::Change(change)
    }
}

#[cfg(test)]
mod tests {
    use super::super::sni;
    use super::*;
    use crate::changes::Value;
    use crate::config::{Config, Overflow};
    use crate::icons::symbols::Symbols;
    use crate::panel::Orientation;
    use crate::testing::until;
    use crate::widgets::{BarPress, Fit, Widget};
    use engine::Button;
    use renderer::Point;

    /// The panel's rect, wherever it hangs.
    const PANEL: [Point; 2] = [Point { x: 300.0, y: 40.0 }, Point { x: 500.0, y: 140.0 }];

    /// A tray with an app for each of `bar` on the bar and of `hidden` under
    /// the chevron, whose panel shows where there are any.
    fn tray(bar: &[&str], hidden: &[&str]) -> Tray {
        tray_spaced(bar, hidden, Config::default().tray.gap)
    }

    /// As [`tray`], with `gap` between two icons.
    fn tray_spaced(bar: &[&str], hidden: &[&str], gap: f32) -> Tray {
        let all: Vec<&str> = bar.iter().chain(hidden).copied().collect();
        super::super::stand_in(&all);
        let mut config = Config::default();
        config.tray.overflow.apps = names(hidden);
        config.tray.gap = gap;
        *view() = View::default();
        view().showing = (!hidden.is_empty()).then_some(Showing::Grid);
        let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
        let symbols = Symbols::from_config(&config);
        Tray::new(&config.tray, &symbols, config.font.size, fit)
    }

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|&n| n.to_owned()).collect()
    }

    /// A change of `setting` to the list `of`.
    fn set(setting: &'static str, of: &[&str]) -> (&'static str, Value) {
        (setting, Value::List(names(of)))
    }

    /// Where the bar's icon `i` is along the bar, as it shows now.
    fn on_bar(tray: &Tray, i: usize) -> f32 {
        let (a, view) = (tray.arranged(), view());
        let places = tray.places(&tray.shown(&a, &view), &view);
        tray.along(places.bar[i], &places)
    }

    fn chevron(tray: &Tray) -> f32 {
        let (a, view) = (tray.arranged(), view());
        let places = tray.places(&tray.shown(&a, &view), &view);
        tray.along(places.chevron.expect("a chevron"), &places)
    }

    /// The middle of the panel's tile `i` of `n`.
    fn tile(tray: &Tray, i: usize, n: usize) -> Held {
        Held::Panel(tray.cell_middle(i, n, PANEL[0]), PANEL)
    }

    /// Presses the bar's icon `i`, and returns where.
    fn take(tray: &Tray, i: usize) -> f32 {
        let at = on_bar(tray, i);
        assert_eq!(tray.press_bar(at, Button::Left), BarPress::Hold);
        at
    }

    fn take_tile(tray: &Tray, i: usize, n: usize) {
        let Held::Panel(at, _) = tile(tray, i, n) else {
            unreachable!("a tile is on the panel");
        };
        assert_eq!(tray.press_panel(at, PANEL, Button::Left), Pressed::Hold);
    }

    /// The pointer gone to `to`, and the button let go there.
    fn drop_on(tray: &Tray, to: Held) -> Pressed {
        assert!(tray.held(to), "dragged");
        tray.let_go(to)
    }

    #[test]
    fn a_press_let_go_where_it_was_is_a_click() {
        let tray = tray(&["Chat", "Mail"], &["Music"]);
        let at = take(&tray, 0);
        assert!(!tray.held(Held::Bar(at + DRAG)), "not dragged yet");
        assert_eq!(tray.let_go(Held::Bar(at + DRAG)), Pressed::Close);
        assert_eq!(view().drag, None);
        take_tile(&tray, 0, 1);
        assert_eq!(tray.let_go(tile(&tray, 0, 1)), Pressed::Close);
    }

    /// Nor is it a click on the app it was taken from.
    #[test]
    fn an_icon_dragged_and_brought_back_changes_nothing() {
        let tray = tray(&["Chat", "Mail"], &[]);
        let at = take(&tray, 0);
        assert!(tray.held(Held::Bar(at + DRAG + 1.0)));
        let back = on_bar(&tray, 0);
        assert_eq!(drop_on(&tray, Held::Bar(back)), Pressed::Nothing);
    }

    #[test]
    fn an_icon_dragged_along_the_bar_moves_there() {
        let apps = ["Chat", "Mail", "Music"];
        let tray = tray(&apps, &[]);
        for (from, to, order) in [
            (0, 2, ["Mail", "Music", "Chat"]),
            (2, 0, ["Music", "Chat", "Mail"]),
            (0, 1, ["Mail", "Chat", "Music"]),
        ] {
            take(&tray, from);
            // Onto the bar's end first, which opens a room there.
            assert!(tray.held(Held::Bar(tray.length() / 2.0)));
            let there = on_bar(&tray, to);
            let wanted = Pressed::Change(vec![set("tray.order", &order)]);
            assert_eq!(drop_on(&tray, Held::Bar(there)), wanted, "{from} to {to}");
        }
    }

    /// Where no app waits under it, the chevron comes once the icon is
    /// dragged far enough.
    #[test]
    fn an_icon_dropped_on_the_chevron_hides_after_the_others() {
        for (hidden, after) in [(&[][..], &["Chat"][..]), (&["Music"], &["Music", "Chat"])] {
            let tray = tray(&["Chat", "Mail"], hidden);
            take(&tray, 0);
            assert!(tray.held(Held::Bar(tray.length() / 2.0)));
            let on = Held::Bar(chevron(&tray));
            let wanted = Pressed::Change(vec![set("tray.overflow.apps", after)]);
            assert_eq!(drop_on(&tray, on), wanted);
        }
    }

    #[test]
    fn an_icon_dragged_from_the_panel_onto_the_bar_shows_there() {
        let tray = tray(&["Chat", "Mail"], &["Music", "News"]);
        take_tile(&tray, 0, 2);
        let between = (on_bar(&tray, 0) + on_bar(&tray, 1)) / 2.0;
        let wanted = vec![
            set("tray.order", &["Chat", "Music", "Mail"]),
            set("tray.overflow.apps", &["News"]),
        ];
        assert_eq!(drop_on(&tray, Held::Bar(between)), Pressed::Change(wanted));
    }

    #[test]
    fn an_icon_dragged_in_the_panel_moves_there() {
        let tray = tray(&["Chat"], &["Mail", "Music", "News"]);
        take_tile(&tray, 0, 3);
        let wanted = vec![set("tray.overflow.apps", &["Music", "News", "Mail"])];
        let last = tile(&tray, 2, 3);
        assert_eq!(drop_on(&tray, last), Pressed::Change(wanted));
    }

    /// Wherever the tray stays put as the chevron makes it grow, at its
    /// start, in its middle or at its end, and however far the pointer jumps
    /// at once. A click whose pointer slips a little would else hide the app.
    #[test]
    fn the_first_icon_dragged_a_little_hides_under_no_chevron() {
        for gap in [0.0, 8.0, 12.0, 24.0] {
            for share in [-0.5, 0.0, 0.5] {
                for px in (-10..=-5).chain(5..=30) {
                    let tray = tray_spaced(&["Chat", "Mail", "News"], &[], gap);
                    let was = tray.length();
                    let at = take(&tray, 0) + px as f32;
                    // Again where the pointer stays, as the tray has grown.
                    let now = || Held::Bar(at + share * (tray.length() - was));
                    for _ in 0..3 {
                        tray.held(now());
                        let to = view().drag.as_ref().map(|d| d.to);
                        assert!(
                            !matches!(to, Some(Where::Hidden(_))),
                            "gap {gap}, {share}, {px} px: {to:?}"
                        );
                    }
                }
            }
        }
    }

    /// Taken by its edge, the icon is over the bar's own after a few pixels,
    /// before it is far. Without the chevron the tray would shrink there and
    /// shift under the pointer, and the way back would be gone.
    #[test]
    fn the_last_icon_dragged_out_from_under_the_chevron_leaves_it_there() {
        let mut tray = tray(&["Chat", "Mail"], &["Music"]);
        tray.overflow.opens = Overflow::Bar;
        view().showing = None;
        view().turn();
        assert!(until(|| view().slid() >= 1.0), "slid out");
        let out = {
            let (a, view) = (tray.arranged(), view());
            let places = tray.places(&tray.shown(&a, &view), &view);
            tray.along(places.hidden[0].0, &places)
        };
        let edge = out + (tray.icon + tray.gap) / 2.0 * tray.k - 1.0;
        assert_eq!(tray.press_bar(edge, Button::Left), BarPress::Hold);
        assert!(tray.held(Held::Bar(edge + DRAG + 1.0)));
        assert_eq!(view().drag.as_ref().map(|d| d.to), Some(Where::Bar(0)));
        assert_eq!(drop_on(&tray, Held::Bar(chevron(&tray))), Pressed::Nothing);
    }

    #[test]
    fn an_icon_let_go_off_the_tray_stays_where_it_was() {
        let tray = tray(&["Chat", "Mail"], &["Music"]);
        let far = tray.length() + 2.0 * tray.across();
        for to in [Held::Away, Held::Bar(far), Held::Bar(-far)] {
            take(&tray, 0);
            assert_eq!(drop_on(&tray, to), Pressed::Nothing, "{to:?}");
        }
    }

    #[test]
    fn an_icon_whose_app_quits_while_it_is_dragged_drops_nowhere() {
        let tray = tray(&["Chat", "Mail"], &[]);
        let at = take(&tray, 0);
        assert!(tray.held(Held::Bar(at + DRAG + 1.0)));
        super::super::stand_in(&["Mail"]);
        let on = Held::Bar(on_bar(&tray, 0));
        assert_eq!(drop_on(&tray, on), Pressed::Nothing);
        assert_eq!(view().drag, None);
        assert_eq!(sni::items().len(), 1);
    }
}

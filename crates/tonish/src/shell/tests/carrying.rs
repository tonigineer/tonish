use std::time::Duration;

use engine::Drawn;
use renderer::Point;

use super::*;

const FRAME: Drawn = Drawn {
    took: Duration::ZERO,
    waited: Duration::ZERO,
    gpu: false,
};

fn redraws(shell: &mut Shell, on: On) -> bool {
    match shell.to_redraw() {
        Redraw::Everything => true,
        Redraw::Surfaces(ons) => ons.contains(&on),
        Redraw::Nothing => false,
    }
}

#[test]
fn while_a_card_is_out_its_surface_draws_the_bar_in_the_bar_s_place() {
    let mut shell = shell_on_dp1("return { bar = { length = 400 } }");
    assert!(!paint(&mut shell, bar()).shapes.is_empty());
    shell.pressed(bar(), (200.0, 20.0), Button::Right);
    let _ = shell.to_redraw();
    // The bar's body with the card, and the logo and the clock on it.
    let popup = paint(&mut shell, On::Popup);
    let logo = |s: &Scene| {
        (s.shapes.iter())
            .any(|s| s.color() == shell.theme.primary && s.distance(Point::new(784.0, 22.0)) < 0.0)
    };
    assert!(logo(&popup), "the logo, at 760 + 8 + 16");
    // Until the popup has shown, the bar draws itself.
    assert!(!paint(&mut shell, bar()).shapes.is_empty());
    shell.drew(On::Popup, FRAME);
    assert!(redraws(&mut shell, bar()));
    assert!(paint(&mut shell, bar()).shapes.is_empty());
}

#[test]
fn folded_back_the_card_goes_once_the_bar_has_drawn_itself_again() {
    let mut shell = shell_on_dp1("return { bar = { length = 400 } }");
    shell.pressed(bar(), (200.0, 20.0), Button::Right);
    play(&mut shell, 0.5);
    shell.drew(On::Popup, FRAME);
    shell.close();
    play(&mut shell, 3.0);
    // Folded back, it waits for the bar.
    assert!(shell.popup().is_some());
    assert!(redraws(&mut shell, bar()));
    assert!(!paint(&mut shell, bar()).shapes.is_empty());
    shell.drew(bar(), FRAME);
    assert_eq!(shell.popup(), None);
}

#[test]
fn a_card_folded_back_goes_at_the_latest_a_moment_later() {
    let mut shell = shell_on_dp1("return { bar = { length = 400 } }");
    shell.pressed(bar(), (200.0, 20.0), Button::Right);
    play(&mut shell, 0.5);
    shell.drew(On::Popup, FRAME);
    shell.close();
    play(&mut shell, 3.0);
    let until = shell.wake().unwrap();
    assert!(until <= Instant::now() + HANDING_BACK);
    std::thread::sleep(until.saturating_duration_since(Instant::now()));
    let _ = shell.to_redraw();
    assert_eq!(shell.popup(), None);
}

#[test]
fn a_bar_that_spans_the_monitor_draws_itself_under_the_card() {
    let mut shell = opening(400.0);
    play(&mut shell, 0.5);
    shell.drew(On::Popup, FRAME);
    assert!(!paint(&mut shell, bar()).shapes.is_empty());
}

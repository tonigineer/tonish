use super::*;

#[test]
fn quit_is_answered_and_ends_the_shell() {
    let reply = Shell::default().message("quit");
    assert_eq!((reply.text.as_str(), reply.quit), ("ok", true));
}

#[test]
fn redraw_is_answered_and_draws_everything_once() {
    let mut shell = Shell::default();
    assert_eq!(shell.to_redraw(), Redraw::Nothing);
    let reply = shell.message("redraw");
    assert_eq!((reply.text.as_str(), reply.quit), ("ok", false));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
    assert_eq!(shell.to_redraw(), Redraw::Nothing, "taken by the first ask");
}

#[test]
fn an_unknown_message_is_an_error_and_the_shell_goes_on() {
    let reply = Shell::default().message("reboot");
    assert!(reply.text.starts_with("error: "), "{}", reply.text);
    assert!(!reply.quit);
}

#[test]
fn msg_hud_goes_over_the_setting_until_a_save_changes_it() {
    let saved = Saved::new("hud", "return { hud = { show = false } }");
    let mut shell = saved.shell();
    assert_eq!(shell.message("hud").text, "shown");
    assert!(shell.to_reshape());
    assert!(figures(&mut shell));
    // A save of something else keeps the figures as the message left
    // them.
    assert!(saved.save(&mut shell, "return { hud = { show = false }, border = 2 }"));
    assert!(figures(&mut shell));
    assert!(saved.save(&mut shell, "return { hud = { show = true }, border = 2 }"));
    assert_eq!(shell.message("hud").text, "hidden");
    assert!(saved.save(&mut shell, "return { hud = { show = false } }"));
    assert!(saved.save(&mut shell, "return { hud = { show = true } }"));
    assert!(figures(&mut shell));
}

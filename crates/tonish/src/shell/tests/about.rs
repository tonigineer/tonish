use super::*;
use crate::about;
use crate::changes::Value;

#[test]
fn the_about_area_s_switches_hold_for_this_run_and_go_to_no_file() {
    let saved = Saved::new("session", "return {}");
    let mut shell = saved.shell();
    let on = |path| settings::Response::Change(vec![(path, Value::Bool(true))]);
    shell.respond(on("session.cpu_only"));
    shell.respond(on("session.draw_always"));
    assert!(about::cpu_only() && about::draw_always());
    assert_eq!(
        (shell.cpu_only(), shell.draw_always()),
        (Some(true), Some(true))
    );
    let changes = saved.path().with_file_name(changes::FILE);
    assert!(!changes.exists(), "nothing for changes.luau");
}

#[test]
fn the_frame_limit_holds_for_the_bars_too() {
    let shell = shell_on_dp1("return { animation = { max_fps = 30 } }");
    assert_eq!(shell.max_fps(bar()), Some(30.0));
    let shell = shell_on_dp1("return { animation = { max_fps = 0 } }");
    assert_eq!(shell.max_fps(bar()), None, "all the monitor shows");
}

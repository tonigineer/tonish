//! Whether a YouTube video loads with the browser's login, `video.login`.
//! It loads without it first, as yt-dlp is faster without it: it takes
//! YouTube's quicker way and solves its challenge once. A load took 4.82 s
//! against 6.50 s with the login (mpv on the command line, Big Buck Bunny,
//! medians of 5 and 3 runs, December 2026). Where yt-dlp then says the
//! video wants the login, as an age-restricted one does, it loads again
//! with it.
//!
//! YouTube's bot check wants the login from this machine rather than for
//! one video, after a burst of loads without it: for [`HOUR`] after one,
//! every load and every resolve ahead takes the login from the start,
//! rather than fail once first.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tracing::info;

use super::feed;
use crate::sync::lock;

/// How long YouTube's bot check makes the login the rule.
pub(super) const HOUR: Duration = Duration::from_secs(60 * 60);

/// When YouTube last asked this machine to prove it isn't a bot.
static BOT_CHECKED: Mutex<Option<Instant>> = Mutex::new(None);

/// What yt-dlp asked for, as it failed without the login.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Asked {
    Nothing,
    /// The login, for this video.
    Login,
    /// The login, from this machine, for a while: YouTube's bot check.
    Bot,
}

/// What yt-dlp's `stderr` asks for. Every error of yt-dlp's that a login
/// would cure ends with its login hint, "Use --cookies-from-browser or
/// --cookies for the authentication" (`_login_hint` in its
/// `extractor/common.py`, which YouTube's sign-in errors append through
/// `_youtube_login_hint`, yt-dlp 2026.12.06). The bot check is one of
/// those: "Sign in to confirm you're not a bot", its apostrophe a typed
/// one or YouTube's own.
pub(super) fn asked(stderr: &str) -> Asked {
    match (stderr.contains("--cookies"), stderr.contains("not a bot")) {
        (false, _) => Asked::Nothing,
        (true, false) => Asked::Login,
        (true, true) => Asked::Bot,
    }
}

/// What yt-dlp's `stderr` asks for, as a load or a resolve without the
/// login heard it: a bot check makes the login the rule for [`HOUR`] from
/// now.
pub(super) fn heard(stderr: &str) -> Asked {
    let asked = asked(stderr);
    if asked == Asked::Bot {
        let reason = feed::said(stderr.as_bytes()).unwrap_or_default();
        info!(reason = %reason, "YouTube asks for the login for an hour");
        *lock(&BOT_CHECKED) = Some(Instant::now());
    }
    asked
}

/// Whether YouTube wants the login from this machine: it asked within the
/// last [`HOUR`].
fn wanted() -> bool {
    lock(&BOT_CHECKED).is_some_and(|at| at.elapsed() < HOUR)
}

/// Whether a YouTube video loads with `login` from the start: where one is
/// set, while YouTube wants it from this machine.
pub(super) fn takes(login: &str) -> bool {
    !login.trim().is_empty() && wanted()
}

/// Puts YouTube's last bot check at `at`, or nowhere, as a test has it.
#[cfg(test)]
pub(crate) fn bot_checked_at(at: Option<Instant>) {
    *lock(&BOT_CHECKED) = at;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::video::player::{self, Status, Way};
    use crate::widgets::video::stand_in::{LOAD_FAILED, fails_without_login, ways};
    use crate::widgets::video::tests::logged_in;

    const VIDEO: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
    const FILE: &str = "/home/me/A clip.mkv";

    /// yt-dlp's words for a video that wants the login, as it prints them
    /// for an age-restricted one: YouTube's reason, then the login hint
    /// (`_youtube_login_hint` and `_login_hint` in yt-dlp 2026.12.06).
    const AGE: &str = "ERROR: [youtube] dQw4w9WgXcQ: Sign in to confirm your age. This video may \
        be inappropriate for some users. Use --cookies-from-browser or --cookies for the \
        authentication. See  https://github.com/yt-dlp/yt-dlp/wiki/FAQ#how-do-i-pass-cookies-to-yt-dlp  \
        for how to manually pass cookies. Also see  \
        https://github.com/yt-dlp/yt-dlp/wiki/Extractors#exporting-youtube-cookies  for tips on \
        effectively exporting YouTube cookies";

    /// And for YouTube's bot check, its apostrophe YouTube's own.
    const BOT: &str = "WARNING: [youtube] dQw4w9WgXcQ: a warning first\n\
        ERROR: [youtube] dQw4w9WgXcQ: Sign in to confirm you’re not a bot. Use \
        --cookies-from-browser or --cookies for the authentication. See  \
        https://github.com/yt-dlp/yt-dlp/wiki/FAQ#how-do-i-pass-cookies-to-yt-dlp  for how to \
        manually pass cookies. Also see  \
        https://github.com/yt-dlp/yt-dlp/wiki/Extractors#exporting-youtube-cookies  for tips on \
        effectively exporting YouTube cookies\n";

    /// A failure no login cures.
    const GONE: &str = "ERROR: [youtube] dQw4w9WgXcQ: Video unavailable. This video has been \
        removed by the uploader\n";

    /// What `ytdl-raw-options` gets for the login `firefox`.
    fn firefox() -> Option<String> {
        player::cookies("firefox")
    }

    /// A load the login goes with from the start.
    fn with_it() -> Way {
        Way {
            cookies: firefox(),
            ..Way::default()
        }
    }

    /// A load without the login, which holds it back for a retry.
    fn without_it() -> Way {
        Way {
            cookies: None,
            retry: firefox(),
            shim: None,
        }
    }

    fn error() -> Option<String> {
        match player::status() {
            Status::Playing(p) => p.state.error,
            other => panic!("nothing plays: {other:?}"),
        }
    }

    #[test]
    fn asked_reads_the_login_hint_and_the_bot_check() {
        assert_eq!(asked(AGE), Asked::Login);
        assert_eq!(asked(BOT), Asked::Bot);
        // The apostrophe typed, as yt-dlp may print YouTube's words.
        assert_eq!(asked(&BOT.replace('’', "'")), Asked::Bot);
        assert_eq!(asked(GONE), Asked::Nothing);
        assert_eq!(asked(""), Asked::Nothing);
        // "not a bot" alone, without the login's hint, asks for nothing
        // the login would give.
        assert_eq!(
            asked("ERROR: Sign in to confirm you’re not a bot"),
            Asked::Nothing
        );
    }

    /// A file, or a link that isn't YouTube's, goes with it from the start.
    #[test]
    fn a_youtube_link_loads_without_the_login_first() {
        let settings = logged_in("firefox");
        player::play(VIDEO, &settings);
        player::play(FILE, &settings);
        player::play("https://example.com/v", &settings);
        assert_eq!(ways(), [without_it(), with_it(), with_it()]);
        assert_eq!(error(), None);
    }

    /// Once, from where the load without it started; the login stays the
    /// video's, not the rule.
    #[test]
    fn a_link_yt_dlp_wants_the_login_for_plays_again_with_it() {
        fails_without_login(AGE);
        let settings = logged_in("firefox");
        player::play(VIDEO, &settings);
        assert_eq!(ways(), [without_it(), with_it()]);
        assert_eq!(error(), None);
        assert!(!takes("firefox"));
        player::play(VIDEO, &settings);
        assert_eq!(ways()[2], without_it());
    }

    #[test]
    fn a_failure_that_wants_no_login_shows_at_once() {
        fails_without_login(GONE);
        player::play(VIDEO, &logged_in("firefox"));
        assert_eq!(ways(), [without_it()]);
        assert_eq!(error().as_deref(), Some(LOAD_FAILED));
        assert!(!takes("firefox"));
    }

    /// From the next load on, with the login from the start; an hour later,
    /// without it first again.
    #[test]
    fn the_bot_check_makes_the_login_the_rule_for_an_hour() {
        fails_without_login(BOT);
        let settings = logged_in("firefox");
        player::play(VIDEO, &settings);
        assert_eq!(ways(), [without_it(), with_it()]);
        assert_eq!(error(), None);
        assert!(takes("firefox") && takes(" firefox "));
        player::play(VIDEO, &settings);
        assert_eq!(ways()[2..], [with_it()]);
        // The monotonic clock counts from the machine's start, which a CI
        // machine may be less than an hour past.
        let ago = |by: Duration| Instant::now().checked_sub(by);
        if let (Some(within), Some(over)) = (ago(HOUR - Duration::from_secs(5)), ago(HOUR)) {
            bot_checked_at(Some(within));
            assert!(takes("firefox"));
            bot_checked_at(Some(over));
            assert!(!takes("firefox"));
        }
        bot_checked_at(None);
        player::play(VIDEO, &settings);
        assert_eq!(ways()[3], without_it());
    }

    /// Without a login set, a failure is the load's only one, and the bot
    /// check makes no hour.
    #[test]
    fn without_a_login_nothing_is_tried_twice() {
        fails_without_login(BOT);
        let settings = logged_in("");
        player::play(VIDEO, &settings);
        assert_eq!(ways(), [Way::default()]);
        assert_eq!(error().as_deref(), Some(LOAD_FAILED));
        assert!(!takes("") && !takes("  "));
        player::play(VIDEO, &logged_in("  "));
        assert_eq!(ways().len(), 2);
        assert_eq!(ways()[1], Way::default());
    }
}

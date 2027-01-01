//! Which of the players shows, on the bar and at the top of the panel.

use std::time::{Duration, Instant};

use super::players::{Player, Status};

/// How long another player has to play before it takes over from a paused
/// one: a sound a page plays in passing, such as a message's, doesn't.
const TAKES_OVER: Duration = Duration::from_millis(1500);

/// The player that shows, by its name on the bus, and when it was picked in
/// the panel, if it was.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Current {
    pub owner: String,
    pub picked: Option<Instant>,
}

/// Which of `players` shows at `now` after `current`, and when to ask
/// again, should nothing change until then.
///
/// The current one stays while it plays. Paused, it gives way to one that
/// has played for [`TAKES_OVER`], but where it was picked, only to one that
/// started after that. Gone or stopped, it gives way at once to the one
/// that started last, or with none playing, to the one paused last.
pub(super) fn next(
    players: &[Player],
    current: Option<&Current>,
    now: Instant,
) -> (Option<Current>, Option<Instant>) {
    let started = |p: &Player| Current {
        owner: p.owner.clone(),
        picked: None,
    };
    let last = |status: Status| {
        (players.iter())
            .filter(|p| p.status == status)
            .max_by_key(|p| p.since)
            .map(started)
    };
    let stays = current.and_then(|c| Some((c, players.iter().find(|p| p.owner == c.owner)?)));
    let (current, player) = match stays {
        Some((c, p)) if p.shows() => (c, p),
        _ => return (last(Status::Playing).or_else(|| last(Status::Paused)), None),
    };
    if player.status == Status::Playing {
        return (Some(current.clone()), None);
    }
    let others = (players.iter())
        .filter(|p| p.status == Status::Playing)
        .filter(|p| current.picked.is_none_or(|picked| p.since > picked));
    let (ready, waiting): (Vec<&Player>, Vec<&Player>) =
        others.partition(|p| now.duration_since(p.since) >= TAKES_OVER);
    match ready.into_iter().max_by_key(|p| p.since) {
        Some(p) => (Some(started(p)), None),
        None => {
            let wake = waiting.iter().map(|p| p.since + TAKES_OVER).min();
            (Some(current.clone()), wake)
        }
    }
}

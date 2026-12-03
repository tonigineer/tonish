//! A way for the app's own threads to have the loop ask it what to draw,
//! such as when one has finished work the app shows, so that the app needs
//! no timer that wakes it again and again while it waits.

use std::sync::Mutex;

use calloop::LoopHandle;
use calloop::ping::{Ping, make_ping};

/// The loop running now, replaced by each [`crate::run`], so that a nudge
/// never goes to a loop that has ended, as in tests that run several.
static PING: Mutex<Option<Ping>> = Mutex::new(None);

/// From any thread: ends the loop's wait, as an event would, after which
/// it asks the app what changed. Before the loop runs, it does nothing.
pub fn nudge() {
    if let Some(ping) = PING.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        ping.ping();
    }
}

pub(crate) fn listen<D>(handle: &LoopHandle<'_, D>) -> Result<(), String> {
    let (ping, source) = make_ping().map_err(|e| e.to_string())?;
    handle
        .insert_source(source, |(), &mut (), _| {})
        .map_err(|e| e.error.to_string())?;
    *PING.lock().unwrap_or_else(|e| e.into_inner()) = Some(ping);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use calloop::EventLoop;

    use super::*;

    #[test]
    fn a_nudge_from_another_thread_ends_the_loop_s_wait() {
        nudge();
        let mut event_loop: EventLoop<()> = EventLoop::try_new().unwrap();
        listen(&event_loop.handle()).unwrap();
        let started = Instant::now();
        let thread = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            nudge();
        });
        event_loop
            .dispatch(Some(Duration::from_secs(5)), &mut ())
            .unwrap();
        thread.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(4));
    }
}

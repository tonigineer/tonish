use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use calloop::generic::Generic;
use calloop::{Interest, LoopHandle, Mode, PostAction};
use inotify::{Inotify, WatchDescriptor, WatchMask};
use tracing::{debug, warn};

use super::Engine;

pub(super) struct Watch {
    inotify: Inotify,
    files: Vec<(WatchDescriptor, PathBuf)>,
}

impl Watch {
    pub(super) fn start(
        paths: Vec<PathBuf>,
        handle: &LoopHandle<'static, Engine>,
    ) -> Result<Option<Self>, String> {
        // Watching is a convenience, so failing to set it up only costs the
        // reloading, not the shell.
        let watch = match Self::new(paths) {
            Ok(Some(watch)) => watch,
            Ok(None) => return Ok(None),
            Err(e) => {
                warn!("cannot watch for changes, so edits apply after a restart: {e}");
                return Ok(None);
            }
        };
        // A second descriptor for polling, so that the `Inotify` itself stays
        // in the engine, where reading it needs no unsafe access through the
        // event source.
        let fd = watch
            .inotify
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| e.to_string())?;
        handle
            .insert_source(
                Generic::new(fd, Interest::READ, Mode::Level),
                |_, _, engine| {
                    engine.files_changed();
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|e| e.error.to_string())?;
        Ok(Some(watch))
    }

    fn new(paths: Vec<PathBuf>) -> std::io::Result<Option<Self>> {
        if paths.is_empty() {
            return Ok(None);
        }
        let inotify = Inotify::init()?;
        let mut files = Vec::new();
        for path in paths {
            let dir = match path.parent() {
                Some(dir) if !dir.as_os_str().is_empty() => dir,
                _ => Path::new("."),
            };
            // CLOSE_WRITE rather than MODIFY, so that a file is read once it
            // is complete and not halfway through a write; MOVED_TO for
            // editors that rename a new file over the old one.
            let wd = inotify
                .watches()
                .add(dir, WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO)?;
            files.push((wd, path));
        }
        Ok(Some(Self { inotify, files }))
    }
}

impl Engine {
    /// Collects every event before telling the app, so that one save that
    /// arrives as several events reaches it once.
    fn files_changed(&mut self) {
        let Some(watch) = &mut self.watch else {
            return;
        };
        let mut changed: Vec<PathBuf> = Vec::new();
        let mut buffer = [0; 4096];
        while let Ok(events) = watch.inotify.read_events(&mut buffer) {
            let mut any = false;
            for event in events {
                any = true;
                let hit = watch.files.iter().find(|(wd, path)| {
                    *wd == event.wd && event.name.is_some() && event.name == path.file_name()
                });
                if let Some((_, path)) = hit
                    && !changed.contains(path)
                {
                    debug!(file = %path.display(), "changed");
                    changed.push(path.clone());
                }
            }
            if !any {
                break;
            }
        }
        let mut reshape = false;
        for path in &changed {
            reshape |= self.app.changed(path);
        }
        if reshape {
            self.reshape(true);
        }
    }
}

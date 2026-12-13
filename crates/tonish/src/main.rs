use clap::Parser;
use std::process::ExitCode;
use tonish::args::{Args, Command, load};
use tonish::{children, ipc, logging, restart};
use tracing::{info, warn};

fn main() -> ExitCode {
    // Before a new build can replace it, after which the kernel names the
    // old one, deleted.
    let exe = std::env::current_exe().ok();
    let args = Args::parse();
    let done = match &args.command {
        Some(Command::Msg { message }) => ipc::socket_from_env()
            .ok_or_else(|| "XDG_RUNTIME_DIR is not set, so there is no socket to send to".into())
            .and_then(|socket| ipc::send(&socket, message))
            .map(|answer| {
                if let Some(answer) = answer {
                    println!("{answer}");
                }
            }),
        // Only the running shell logs. `msg` is a short command whose errors
        // print plainly, as clap's do.
        None => {
            // Before any thread starts, since a thread keeps the arena it
            // has.
            engine::one_arena();
            // SAFETY: no thread has started yet.
            let vendor = unsafe { engine::choose_vendor() };
            logging::init();
            info!(version = %env!("CARGO_PKG_VERSION"), "starting");
            if let Some(files) = vendor {
                info!(files = %files, "EGL from the GPUs' vendor alone");
            }
            let options = args.options();
            tonish::about::set_options(options);
            let done = load(args).and_then(|mut shell| {
                if let Some(exe) = &exe {
                    shell.restart_on_rebuild(exe.clone());
                }
                engine::run(Box::new(shell), options)
            });
            if tonish::widgets::updates::on_panel() {
                warn!("tonish quits during an update, which stops it");
            }
            tonish::gamemode::end();
            tonish::widgets::video::ending();
            // However tonish ends: a new build started in its place would
            // inherit the children without knowing them, and after a quit or
            // the compositor's end, `nmcli monitor` would wait for its next
            // event to find nobody reading.
            children::stop_all();
            // A CPU curve left behind would hold the last duty it set.
            tonish::widgets::nzxt::hand_back();
            done
        }
    };
    if done.is_ok()
        && restart::requested()
        && let Some(exe) = exe
    {
        let e = restart::exec(&exe);
        eprintln!("tonish: cannot start the new build {}: {e}", exe.display());
        return ExitCode::FAILURE;
    }
    let failed = match done {
        Ok(()) => false,
        Err(e) => {
            eprintln!("tonish: {}", e);
            true
        }
    };
    if engine::left_the_gpu_behind() {
        engine::leave(i32::from(failed));
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

//! `Starling.app/Contents/MacOS/starling`: makes Starling's folders in
//! `~/Library/Application Support/Starling`, then becomes the game (`starling-game`, beside it)
//! with those folders on its command line. It `exec`s rather than spawns, so the app Launch
//! Services opened is the process that plays: one Dock icon, and `starling-game`'s exit is the
//! app's. See `starling_macos` for what it decides.
#![forbid(unsafe_code)]

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    use starling_macos::{Layout, default_env, game_args, report_error};
    use std::ffi::OsString;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, ExitCode};

    fn var(key: &str) -> Option<OsString> {
        std::env::var_os(key)
    }

    let layout = Layout::resolve(var);
    if let Err(e) = layout.create_folders() {
        report_error(&format!("Can't create the Starling folder: {e}"));
        return ExitCode::FAILURE;
    }
    let game = match std::env::current_exe() {
        Ok(exe) => exe.with_file_name("starling-game"),
        Err(e) => {
            report_error(&format!("Can't find the game's executable: {e}"));
            return ExitCode::FAILURE;
        }
    };
    if !game.is_file() {
        report_error(&format!(
            "The game's executable is missing: {}. Reinstall Starling.",
            game.display()
        ));
        return ExitCode::FAILURE;
    }
    let ready = layout.resources_ready();
    if !ready {
        // Not an error: the game itself says where to get its files. The way to have them is here.
        eprintln!(
            "Starling: no prepared game files in {}. Prepare them from your own Minecraft: Java \
             Edition with sunrise-prepare (`--output` this folder), or set STARLING_RESOURCES.",
            layout.resources.display()
        );
    }
    let user: Vec<OsString> = std::env::args_os().skip(1).collect();
    let args = game_args(
        &layout,
        &user,
        ready,
        var(starling_macos::ENV_RENDER_DISTANCE).as_deref(),
    );
    let error = Command::new(&game)
        .args(args)
        .current_dir(&layout.root)
        .envs(default_env(var))
        .exec();
    // `exec` only returns when it failed.
    report_error(&format!("Can't start {}: {error}", game.display()));
    ExitCode::FAILURE
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("starling: this launcher is for macOS");
    std::process::ExitCode::FAILURE
}

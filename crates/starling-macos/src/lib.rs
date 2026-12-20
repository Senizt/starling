//! Starling on macOS: where its files live and how the game is started.
//!
//! The desktop game (`sunrise-game`) takes its folders from its command line: `--game-dir` (saves,
//! packs, mods, `options.txt`), `--home` (logs, crash reports and the `.sunrise-cache`) and
//! `--resources` (the prepared game files). Android passes the same three from its private
//! folder (crates/sunrise-client/src/android.rs `command_line`); this does it for macOS, with
//! `~/Library/Application Support/Starling`. Nothing here is the engine's: no window, input,
//! audio or sign-in code. Those are the desktop game's own (winit on Cocoa, wgpu on Metal, cpal on
//! Core Audio, which plays on without sound when it can't open an output device).
#![forbid(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

/// The folder's name under `~/Library/Application Support`.
pub const FOLDER_NAME: &str = "Starling";
/// Replaces the whole folder (a test run, or a second game folder).
pub const ENV_HOME: &str = "STARLING_HOME";
/// Replaces the prepared resources' folder (default: `resources` in the game folder).
pub const ENV_RESOURCES: &str = "STARLING_RESOURCES";
/// Opt-in: a render distance, in chunks, for a Mac with little memory (2 to 128, the game's own range).
pub const ENV_RENDER_DISTANCE: &str = "STARLING_RENDER_DISTANCE";

/// What the game keeps in its folder, created at the start so a file manager shows them at once.
/// `.sunrise-cache` is the game's own cache folder (`sunrise_level::logging::cache_dir`).
const FOLDERS: &[&str] = &[
    "saves",
    "mods",
    "shaderpacks",
    "resourcepacks",
    "resources",
    ".sunrise-cache",
];

/// Where Starling's files are on this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The game folder, `--home` and the working directory of the game.
    pub root: PathBuf,
    /// The prepared game files (`sunrise-prepare`'s output).
    pub resources: PathBuf,
}

impl Layout {
    /// The layout `env` asks for: `STARLING_HOME`, else `$HOME/Library/Application Support/Starling`
    /// (the system's temporary folder when there is no `HOME`, as the game's own data folder does).
    pub fn resolve(env: impl Fn(&str) -> Option<OsString>) -> Layout {
        let path = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
        let root = path(ENV_HOME)
            .or_else(|| {
                path("HOME").map(|h| h.join("Library/Application Support").join(FOLDER_NAME))
            })
            .unwrap_or_else(|| std::env::temp_dir().join(FOLDER_NAME));
        let resources = path(ENV_RESOURCES).unwrap_or_else(|| root.join("resources"));
        Layout { root, resources }
    }

    /// Creates the game folder and its subfolders, with every missing parent.
    pub fn create_folders(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.root).map_err(|e| context(&self.root, e))?;
        for name in FOLDERS {
            let dir = self.root.join(name);
            std::fs::create_dir_all(&dir).map_err(|e| context(&dir, e))?;
        }
        Ok(())
    }

    /// Whether the resources' folder has anything in it.
    pub fn resources_ready(&self) -> bool {
        std::fs::read_dir(&self.resources)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
    }
}

fn context(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// Whether `args` already hold the option `name`, as `--name value` or `--name=value`.
fn has_option(args: &[OsString], names: &[&str]) -> bool {
    args.iter().any(|arg| {
        let arg = arg.to_string_lossy();
        names
            .iter()
            .any(|name| arg == *name || arg.strip_prefix(*name).is_some_and(|r| r.starts_with('=')))
    })
}

/// A render distance the game accepts (`--render-distance`: 2 to 128 chunks).
pub fn render_distance(value: &OsStr) -> Option<u32> {
    value
        .to_str()?
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (2..=128).contains(n))
}

/// The command line of `starling-game`: the folders first, then what the player passed. An option
/// the player passed wins. `--resources` is given only when there are prepared files, so a Mac
/// without them reaches the game's own page that says where to get them. Finder's old `-psn_`
/// argument is dropped, which the game would refuse.
pub fn game_args(
    layout: &Layout,
    user: &[OsString],
    resources_ready: bool,
    render_distance_env: Option<&OsStr>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    let mut add = |name: &str, value: &Path| {
        args.push(name.into());
        args.push(value.as_os_str().to_owned());
    };
    if !has_option(user, &["--game-dir", "--gameDir"]) {
        add("--game-dir", &layout.root);
    }
    if !has_option(user, &["--home"]) {
        add("--home", &layout.root);
    }
    if resources_ready && !has_option(user, &["--resources"]) {
        add("--resources", &layout.resources);
    }
    if !has_option(user, &["--render-distance", "--radius"])
        && let Some(n) = render_distance_env.and_then(render_distance)
    {
        args.push("--render-distance".into());
        args.push(n.to_string().into());
    }
    args.extend(
        user.iter()
            .filter(|a| !a.to_string_lossy().starts_with("-psn_"))
            .cloned(),
    );
    args
}

/// The environment the game starts with, unless the player already set it. Starling is a fork:
/// it sends no "I'm playing" ping to Sunrise's service (`sunrise-heartbeat`), as the Android build
/// registers none either.
pub fn default_env(
    env: impl Fn(&str) -> Option<OsString>,
) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if env("SUNRISE_NO_HEARTBEAT").is_none() {
        out.push(("SUNRISE_NO_HEARTBEAT", "1"));
    }
    out
}

/// `text` as the inside of an AppleScript string literal.
pub fn applescript_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Tells the player something went wrong: on standard error, and in a dialog when there is no
/// terminal (the app was opened from Finder, where standard error is nowhere).
pub fn report_error(message: &str) {
    eprintln!("Starling: {message}");
    if !io::stderr().is_terminal() {
        let script = format!(
            "display dialog \"{}\" with title \"Starling\" buttons {{\"OK\"}} default button \"OK\" with icon caution",
            applescript_quote(message)
        );
        // A dialog that can't be shown changes nothing: the message is on standard error.
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| OsString::from(v))
        }
    }

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_folder_is_in_application_support() {
        let layout = Layout::resolve(env_of(&[("HOME", "/Users/ana")]));
        assert_eq!(
            layout.root,
            PathBuf::from("/Users/ana/Library/Application Support/Starling")
        );
        assert_eq!(
            layout.resources,
            PathBuf::from("/Users/ana/Library/Application Support/Starling/resources")
        );
    }

    #[test]
    fn starling_home_and_resources_replace_the_defaults() {
        let layout = Layout::resolve(env_of(&[
            ("HOME", "/Users/ana"),
            (ENV_HOME, "/tmp/scratch"),
            (ENV_RESOURCES, "/data/prepared"),
        ]));
        assert_eq!(layout.root, PathBuf::from("/tmp/scratch"));
        assert_eq!(layout.resources, PathBuf::from("/data/prepared"));
    }

    #[test]
    fn empty_variables_count_as_unset() {
        let layout = Layout::resolve(env_of(&[("HOME", "/Users/ana"), (ENV_HOME, "")]));
        assert!(layout.root.ends_with("Library/Application Support/Starling"));
    }

    #[test]
    fn without_home_the_temporary_folder_is_used() {
        let layout = Layout::resolve(env_of(&[]));
        assert_eq!(layout.root, std::env::temp_dir().join(FOLDER_NAME));
    }

    #[test]
    fn folders_are_created_with_their_parents_and_again_without_error() {
        let base = std::env::temp_dir().join(format!(
            "starling-macos-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let layout = Layout {
            root: base.join("a/b/Starling"),
            resources: base.join("a/b/Starling/resources"),
        };
        layout.create_folders().unwrap();
        layout.create_folders().unwrap();
        for name in FOLDERS {
            assert!(layout.root.join(name).is_dir(), "{name}");
        }
        assert!(!layout.resources_ready(), "an empty folder holds no files");
        std::fs::write(layout.resources.join("lock.json"), "{}").unwrap();
        assert!(layout.resources_ready());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_missing_resources_folder_is_not_ready() {
        let layout = Layout {
            root: PathBuf::from("/nonexistent/starling"),
            resources: PathBuf::from("/nonexistent/starling/resources"),
        };
        assert!(!layout.resources_ready());
    }

    fn layout() -> Layout {
        Layout {
            root: PathBuf::from("/s"),
            resources: PathBuf::from("/s/resources"),
        }
    }

    #[test]
    fn the_game_gets_its_folders() {
        assert_eq!(
            game_args(&layout(), &[], true, None),
            os(&["--game-dir", "/s", "--home", "/s", "--resources", "/s/resources"])
        );
    }

    #[test]
    fn resources_are_left_out_until_there_are_some() {
        assert_eq!(
            game_args(&layout(), &[], false, None),
            os(&["--game-dir", "/s", "--home", "/s"])
        );
    }

    #[test]
    fn what_the_player_passes_wins_and_follows() {
        let user = os(&["--game-dir", "/mine", "--resources=/r", "--fullscreen"]);
        assert_eq!(
            game_args(&layout(), &user, true, None),
            os(&["--home", "/s", "--game-dir", "/mine", "--resources=/r", "--fullscreen"])
        );
    }

    #[test]
    fn finders_process_serial_number_is_dropped() {
        let user = os(&["-psn_0_12345", "--fullscreen"]);
        let args = game_args(&layout(), &user, false, None);
        assert!(!args.iter().any(|a| a.to_string_lossy().contains("psn")));
        assert!(args.contains(&OsString::from("--fullscreen")));
    }

    #[test]
    fn render_distance_is_opt_in_and_bounded() {
        let with = |v: &str| game_args(&layout(), &[], false, Some(OsStr::new(v)));
        assert!(with("6").ends_with(&os(&["--render-distance", "6"])));
        for bad in ["1", "129", "0", "-4", "many", ""] {
            assert!(!with(bad).contains(&OsString::from("--render-distance")), "{bad}");
        }
        let user = os(&["--render-distance", "20"]);
        let args = game_args(&layout(), &user, false, Some(OsStr::new("6")));
        assert_eq!(
            args.iter().filter(|a| *a == "--render-distance").count(),
            1,
            "the player's own value is the only one"
        );
    }

    #[test]
    fn the_ping_is_off_unless_the_player_chose() {
        assert_eq!(
            default_env(env_of(&[])),
            vec![("SUNRISE_NO_HEARTBEAT", "1")]
        );
        assert!(default_env(env_of(&[("SUNRISE_NO_HEARTBEAT", "0")])).is_empty());
    }

    #[test]
    fn applescript_text_is_escaped() {
        assert_eq!(applescript_quote(r#"a "b" \ c"#), r#"a \"b\" \\ c"#);
        assert_eq!(applescript_quote("one\ntwo"), "one\\ntwo");
    }
}

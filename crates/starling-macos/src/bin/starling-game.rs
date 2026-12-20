//! The game executable of Starling on macOS: what `sunrise-official` is. The window (winit on
//! Cocoa), the renderer (wgpu on Metal), the sound (cpal on Core Audio, silent when no output
//! opens), the shaders and the mod loader are the platform's, started by
//! `sunrise_game::main_with`. Run it through `starling` (`Starling.app`), which gives it its folders.
#![forbid(unsafe_code)]

/// The game identity marker for launcher imports, retained by `main`.
static GAME_IDENTITY: [u8; sunrise_game::GAME_IDENTITY.len()] = sunrise_game::GAME_IDENTITY;

fn main() {
    std::hint::black_box(&GAME_IDENTITY);
    // Before the game starts: a part registered later is refused.
    sunrise_official::register();
    sunrise_game::main_with(sunrise_official::BUILTINS);
}

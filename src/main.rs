// The release app is a GUI: Explorer opens the window alone, with no console beside it. Debug
// keeps the console so `cargo run` still shows what the framework logs (Rune prints the picked
// GPU to stderr when more than one adapter is present).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    if !rune::is_headless() && !rune::single_instance("dev.market") {
        return;
    }
    market_app::start();
    rune::release_instance();
}
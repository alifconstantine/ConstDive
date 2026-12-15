#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Bootstrap Per-Monitor V2 DPI awareness before any window/UIA/capture calls.
    constdive_lib::windows_shell::dpi::init_per_monitor_v2_dpi();
    constdive_lib::run();
}

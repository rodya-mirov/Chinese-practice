// Stops a second console window from opening in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    chinese_practice_lib::run()
}

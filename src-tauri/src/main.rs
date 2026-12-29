// Unter Windows ohne zusätzliches Konsolenfenster starten (nur im Release-Bau).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    sentimental_lib::run()
}

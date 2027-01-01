// Also in debug builds: closing a console window by mistake would end the app
#![windows_subsystem = "windows"]

fn main() {
    crystal_translate_lib::run()
}

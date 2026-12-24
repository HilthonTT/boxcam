mod alerts;
mod app;
mod components;
mod ipc;
mod media;
mod pages;
mod settings;
mod time;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}

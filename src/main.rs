mod app;
mod net;
mod state;
mod theme;
mod ui;
mod web;

use gtk::glib;
use gtk::prelude::*;

const APP_ID: &str = "org.example.GtkSidebar";

fn main() -> glib::ExitCode {
    unsafe {
        std::env::set_var("GDK_SCALE", "1");
        std::env::set_var("GDK_DPI_SCALE", "1");
    }
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(|app| app::build(app));
    app.run()
}

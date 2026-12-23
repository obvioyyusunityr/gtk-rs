use gtk::gdk_pixbuf::Pixbuf;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, Align, Image, Picture, Widget};

/// Pixel size for file icons (symbolic theme icons are 16).
const ICON_PX: i32 = 20;

/// Images compiled into the binary, referenced as "embedded:<name>".
fn embedded(name: &str) -> Option<Vec<u8>> {
    match name {
        "rider" => Some(include_bytes!("../../assets/bike-rider-black-icon.png").to_vec()),
        "chat" => Some(include_bytes!("../../assets/chat.png").to_vec()),
        // The SVG is light grey (#e3e3e3). Draw it black here, so the existing
        // `window.dark .file-icon` rule turns it white in dark mode, like the rider.
        "analytics" => Some(
            include_str!("../../assets/analytics.svg")
                .replace("#e3e3e3", "#000000")
                .into_bytes(),
        ),
        _ => None,
    }
}

fn from_pixbuf(pixbuf: &Pixbuf) -> Widget {
    let format = if pixbuf.has_alpha() {
        gdk::MemoryFormat::R8g8b8a8 // pixbufs use straight (non-premultiplied) alpha
    } else {
        gdk::MemoryFormat::R8g8b8
    };
    let texture = gdk::MemoryTexture::new(
        pixbuf.width(),
        pixbuf.height(),
        format,
        &pixbuf.read_pixel_bytes(),
        pixbuf.rowstride() as usize,
    );

    let pic = Picture::for_paintable(&texture);
    pic.set_can_shrink(false); // natural size = the already-scaled pixbuf
    pic.set_halign(Align::Center);
    pic.set_valign(Align::Center);
    pic.set_hexpand(false);
    pic.set_vexpand(false);
    pic.add_css_class("file-icon");
    pic.upcast()
}

fn missing() -> Widget {
    Image::from_icon_name("image-missing").upcast()
}

/// Theme icon name, "embedded:<name>", or a file path ("/..." or "~/...").
pub fn icon(name: &str) -> Widget {
    if let Some(key) = name.strip_prefix("embedded:") {
        let Some(data) = embedded(key) else {
            return missing();
        };
        let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(data));
        return Pixbuf::from_stream_at_scale(
            &stream,
            ICON_PX,
            ICON_PX,
            true,
            gio::Cancellable::NONE,
        )
        .map(|p| from_pixbuf(&p))
        .unwrap_or_else(|_| missing());
    }

    let path = if let Some(rest) = name.strip_prefix("~/") {
        Some(glib::home_dir().join(rest))
    } else if name.starts_with('/') {
        Some(std::path::PathBuf::from(name))
    } else {
        None
    };

    match path {
        Some(p) => Pixbuf::from_file_at_scale(&p, ICON_PX, ICON_PX, true)
            .map(|p| from_pixbuf(&p))
            .unwrap_or_else(|_| missing()),
        None => Image::from_icon_name(name).upcast(),
    }
}

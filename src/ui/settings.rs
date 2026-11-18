//src/ui/settings.rs
use super::state::Shared;
use gtk::prelude::*;
use gtk::{
    gdk, Align, Box as GtkBox, Button, ColorDialog, ColorDialogButton, Label, Orientation,
    ScrolledWindow, Separator, SpinButton, Stack, Switch, Widget,
};
use webkit6::prelude::*;
use webkit6::WebView;

use super::pages::PAGES;
use super::style;
use std::rc::Rc;

/// Reset button + preset swatches + a custom colour chooser.
/// `on_change(None)` means "back to default".
fn color_picker(
    presets: &[&str],
    current: Option<&str>,
    on_change: impl Fn(Option<String>) + 'static,
) -> GtkBox {
    let on_change = Rc::new(on_change);
    let picker = GtkBox::new(Orientation::Horizontal, 6);

    let reset = Button::builder()
        .icon_name("edit-undo-symbolic")
        .css_classes(["flat", "circular"])
        .tooltip_text("Default")
        .valign(Align::Center)
        .build();
    reset.connect_clicked({
        let f = on_change.clone();
        move |_| f(None)
    });
    picker.append(&reset);

    for hex in presets {
        let b = Button::builder()
            .tooltip_text(*hex)
            .halign(Align::Center)
            .valign(Align::Center)
            .build();

        b.set_size_request(24, 24);
        b.add_css_class("swatch");
        b.add_css_class(&style::swatch_class(hex));
        b.connect_clicked({
            let (f, hex) = (on_change.clone(), hex.to_string());
            move |_| f(Some(hex.clone()))
        });
        picker.append(&b);
    }

    let custom = ColorDialogButton::new(Some(ColorDialog::new()));
    custom.set_tooltip_text(Some("Custom colour"));
    custom.set_valign(Align::Center);
    if let Some(c) = current.and_then(|h| gdk::RGBA::parse(h).ok()) {
        custom.set_rgba(&c);
    }
    custom.connect_rgba_notify({
        let f = on_change.clone();
        move |b| f(Some(style::to_hex(&b.rgba())))
    });
    picker.append(&custom);
    picker
}

/// Every WebView currently in the stack (the settings page is skipped
/// automatically because it isn't a WebView).
fn webviews(stack: &Stack) -> Vec<WebView> {
    PAGES
        .iter()
        .filter_map(|p| stack.child_by_name(p.id)?.downcast::<WebView>().ok())
        .collect()
}

/// One settings row: title + subtitle on the left, control on the right.
fn row(title: &str, subtitle: &str, control: &impl IsA<Widget>) -> GtkBox {
    let text = GtkBox::new(Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(Align::Center);
    text.append(&Label::builder().label(title).halign(Align::Start).build());
    text.append(
        &Label::builder()
            .label(subtitle)
            .halign(Align::Start)
            .css_classes(["dim-label"])
            .build(),
    );

    control.set_valign(Align::Center);

    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_margin_top(12);
    row.set_margin_bottom(12);
    row.append(&text);
    row.append(control);
    row
}

pub fn build(stack: &Stack, state: &Shared) -> ScrolledWindow {
    // --- Dark theme ---
    let apply_dark = {
        let stack = stack.clone();
        move |on: bool| {
            super::style::set_dark(on);
            for wv in webviews(&stack) {
                super::webview::set_dark(&wv, on);
            }
        }
    };

    let dark = Switch::new();
    dark.set_active(super::style::is_dark());
    dark.connect_active_notify({
        let (state, apply) = (state.clone(), apply_dark.clone());
        move |sw| {
            state.borrow_mut().dark = Some(sw.is_active());
            apply(sw.is_active());
        }
    });
    let saved_dark = state.borrow().dark;
    if let Some(on) = saved_dark {
        dark.set_active(on);
        apply_dark(on); // also covers the case where the switch value didn't change
    }
    // --- Developer tools ---
    let devtools = Switch::builder().active(true).build();
    devtools.connect_active_notify({
        let (stack, state) = (stack.clone(), state.clone());
        move |sw| {
            state.borrow_mut().devtools = sw.is_active();
            for wv in webviews(&stack) {
                if let Some(s) = WebViewExt::settings(&wv) {
                    s.set_enable_developer_extras(sw.is_active());
                }
            }
        }
    });
    let saved = state.borrow().devtools;
    devtools.set_active(saved);

    // --- Zoom ---
    let zoom = SpinButton::with_range(0.5, 3.0, 0.1);
    zoom.set_digits(1);
    zoom.connect_value_changed({
        let (stack, state) = (stack.clone(), state.clone());
        move |sb| {
            state.borrow_mut().zoom = sb.value();
            for wv in webviews(&stack) {
                wv.set_zoom_level(sb.value());
            }
        }
    });
    let saved = state.borrow().zoom;
    zoom.set_value(saved);

    dark.connect_active_notify({
        let stack = stack.clone();
        move |sw| {
            super::style::set_dark(sw.is_active());
            for wv in webviews(&stack) {
                super::webview::set_dark(&wv, sw.is_active());
            }
        }
    });

    // --- Developer tools (right-click > Inspect Element) ---
    let devtools = Switch::builder().active(true).build();
    devtools.connect_active_notify({
        let stack = stack.clone();
        move |sw| {
            for wv in webviews(&stack) {
                if let Some(settings) = WebViewExt::settings(&wv) {
                    settings.set_enable_developer_extras(sw.is_active());
                }
            }
        }
    });

    // --- Zoom ---
    let zoom = SpinButton::with_range(0.5, 3.0, 0.1);
    zoom.set_digits(1);
    zoom.set_value(1.0);
    zoom.connect_value_changed({
        let stack = stack.clone();
        move |sb| {
            for wv in webviews(&stack) {
                wv.set_zoom_level(sb.value());
            }
        }
    });

    // --- Colours ---
    let (chrome, accent) = {
        let s = state.borrow();
        (s.chrome_color.clone(), s.accent_color.clone())
    };
    let chrome_picker = color_picker(style::CHROME_PRESETS, chrome.as_deref(), {
        let state = state.clone();
        move |c| {
            let mut s = state.borrow_mut();
            s.chrome_color = c;
            style::set_colors(s.chrome_color.as_deref(), s.accent_color.as_deref());
        }
    });
    let accent_picker = color_picker(style::ACCENT_PRESETS, accent.as_deref(), {
        let state = state.clone();
        move |c| {
            let mut s = state.borrow_mut();
            s.accent_color = c;
            style::set_colors(s.chrome_color.as_deref(), s.accent_color.as_deref());
        }
    });

    // --- Layout ---
    let heading = Label::builder()
        .label("Settings")
        .halign(Align::Start)
        .css_classes(["title-1"])
        .build();

    let page = GtkBox::new(Orientation::Vertical, 0);
    page.set_halign(Align::Center);
    page.set_width_request(680);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.append(&heading);
    page.append(&row("Dark theme", "Use the dark GTK theme", &dark));
    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row(
        "Developer tools",
        "Enable Inspect Element in pages",
        &devtools,
    ));
    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row("Page zoom", "Applies to every page", &zoom));
    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row(
        "Header & sidebar color",
        "Background of the frame around the content",
        &chrome_picker,
    ));
    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row(
        "Accent color",
        "Sidebar toggle, selection and switches",
        &accent_picker,
    ));

    ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&page)
        .build()
}
//let settings/let settings

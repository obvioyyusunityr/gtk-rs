//src/ui/settings.rs
use crate::state::Shared;
use crate::theme::style;
use gtk::prelude::*;
use gtk::{
    gdk, Align, Box as GtkBox, Button, ColorDialog, ColorDialogButton, DropDown, Label,
    Orientation, ScrolledWindow, Separator, SpinButton, Stack, Switch, Widget,
};
use webkit6::prelude::*;
use webkit6::WebView;

use super::pages::PAGES;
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
    // --- Appearance: System / Light / Dark ---

    let apply_scheme = {
        let stack = stack.clone();
        move |choice: Option<bool>| {
            style::set_scheme(choice);
            for wv in webviews(&stack) {
                crate::web::webview::set_dark(&wv, style::is_dark());
            }
        }
    };

    let scheme = DropDown::from_strings(&["System", "Light", "Dark"]);
    let saved = state.borrow().dark; // Option<bool>, None = System
    scheme.set_selected(match saved {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
    apply_scheme(saved);

    scheme.connect_selected_notify({
        let (state, apply) = (state.clone(), apply_scheme.clone());
        move |dd| {
            let choice = match dd.selected() {
                1 => Some(false),
                2 => Some(true),
                _ => None,
            };
            state.borrow_mut().dark = choice;
            apply(choice);
        }
    });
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
        //let (stack, state) = (stack.clone(), state.clone());
        let state = state.clone();
        move |sb| {
            state.borrow_mut().zoom = sb.value();
            crate::state::save(&state.borrow());
            // for wv in webviews(&stack) {
            //    wv.set_zoom_level(sb.value());
            //}
            crate::web::webview::set_zoom(sb.value()); //every page and window
        }
    });
    let saved = state.borrow().zoom;
    zoom.set_value(saved);

    // --- Frosted sidebar ---
    let frosted = Switch::new();
    frosted.set_active(state.borrow().frosted); // before connecting, so it doesn't fire yet
    frosted.connect_active_notify({
        let state = state.clone();
        move |sw| {
            state.borrow_mut().frosted = sw.is_active();
            // The window class is what turns the translucent CSS on.
            if let Some(win) = sw.root().and_then(|r| r.downcast::<gtk::Window>().ok()) {
                if sw.is_active() {
                    win.add_css_class("frosted");
                } else {
                    win.remove_css_class("frosted");
                }
            }
        }
    });

    // --- Collapsed sidebar: icons or hidden ---
    let collapse = DropDown::from_strings(&["Icons only", "Hidden"]);
    collapse.set_selected(u32::from(state.borrow().collapse_hides)); // before connecting
    collapse.connect_selected_notify({
        let state = state.clone();
        move |dd| {
            let hides = dd.selected() == 1;
            state.borrow_mut().collapse_hides = hides;
            super::sidebar::set_collapse_hides(hides);
        }
    });

    // --- Colours ---
    // Move a light preset saved by an older version into the light slot.
    {
        let mut s = state.borrow_mut();
        let old_light = s
            .chrome_color
            .as_deref()
            .is_some_and(|c| style::CHROME_LIGHT_PRESETS.contains(&c));
        if old_light {
            s.chrome_color_light = s.chrome_color.take();
        }
    }
    let (dark_chrome, light_chrome, accent) = {
        let s = state.borrow();
        (
            s.chrome_color.clone(),
            s.chrome_color_light.clone(),
            s.accent_color.clone(),
        )
    };
    let refresh_colors = {
        let state = state.clone();
        move || {
            let s = state.borrow();
            style::set_colors(s.chrome(style::is_dark()), s.accent_color.as_deref());
        }
    };
    let dark_picker = color_picker(style::CHROME_DARK_PRESETS, dark_chrome.as_deref(), {
        let (state, refresh) = (state.clone(), refresh_colors.clone());
        move |c| {
            state.borrow_mut().chrome_color = c;
            refresh();
        }
    });
    let light_picker = color_picker(style::CHROME_LIGHT_PRESETS, light_chrome.as_deref(), {
        let (state, refresh) = (state.clone(), refresh_colors.clone());
        move |c| {
            state.borrow_mut().chrome_color_light = c;
            refresh();
        }
    });
    let chrome_picker = GtkBox::new(Orientation::Horizontal, 0);
    chrome_picker.append(&dark_picker);
    chrome_picker.append(&light_picker);

    // Show the swatches and colour that belong to the current mode.
    let sync_theme = Rc::new({
        let refresh = refresh_colors.clone();
        move || {
            let dark = style::is_dark();
            dark_picker.set_visible(dark);
            light_picker.set_visible(!dark);
            refresh();
        }
    });
    sync_theme();
    if let Some(s) = gtk::Settings::default() {
        s.connect_gtk_interface_color_scheme_notify({
            let f = sync_theme.clone();
            move |_| f()
        });
        s.connect_gtk_theme_name_notify(move |_| sync_theme());
    }
    let accent_picker = color_picker(style::ACCENT_PRESETS, accent.as_deref(), {
        let state = state.clone();
        move |c| {
            let mut s = state.borrow_mut();
            s.accent_color = c;
            style::set_colors(s.chrome(style::is_dark()), s.accent_color.as_deref());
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
    page.append(&row(
        "Theme",
        "Follow the system, or force light or dark",
        &scheme,
    ));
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

    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row(
        "Frosted sidebar",
        "Translucent header and sidebar. Needs compositor blur (Hyprland)",
        &frosted,
    ));

    page.append(&Separator::new(Orientation::Horizontal));
    page.append(&row(
        "Collapsed sidebar",
        "What the sidebar toggle leaves behind",
        &collapse,
    ));

    ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&page)
        .build()
}
//let settings/let settings

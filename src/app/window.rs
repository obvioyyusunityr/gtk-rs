//src/ui/window.rs
use crate::state;
use crate::theme::style;
use crate::ui::{header, menu, pages, sidebar};

use gtk::glib;
use gtk::prelude::*;
use gtk::{gio, Application, ApplicationWindow, Box as GtkBox, Orientation};
use gtk::{EventControllerMotion, PropagationPhase, Revealer, RevealerTransitionType};
use std::{cell::Cell, rc::Rc};

/// Mirror the GTK theme's dark state as a `dark` CSS class on the window.
fn sync_dark_class(window: &ApplicationWindow) {
    if style::is_dark() {
        window.add_css_class("dark");
    } else {
        window.remove_css_class("dark");
    }
}

//assemble every  piece to main window
pub fn build(app: &Application) {
    style::load();

    let state = state::load();
    {
        let s = state.borrow();
        style::set_colors(s.chrome_color.as_deref(), s.accent_color.as_deref());
    }
    let stack = pages::build(&state);
    let revealer = sidebar::build(&stack, &state);
    let header = header::build(&revealer, &stack, &state);
    header.notifications.push("Welcome to Duck Finance");
    header.accounts.button.set_tooltip_text(Some("Accounts"));

    let (w, h, maximized, sidebar, page) = {
        let s = state.borrow();
        (
            s.width,
            s.height,
            s.maximized,
            s.sidebar_visible,
            s.page.clone(),
        )
    };

    let card = GtkBox::new(Orientation::Horizontal, 0);
    card.add_css_class("content-card");
    card.set_overflow(gtk::Overflow::Hidden);
    card.set_hexpand(true);
    // Inset from the window edge so the rounded corners show against the
    // header/sidebar colour.
    card.set_margin_end(8);
    card.set_margin_bottom(8);
    card.append(&stack);

    let content = GtkBox::new(Orientation::Horizontal, 0);
    content.add_css_class("app-bg");
    content.append(&revealer);
    content.append(&card);

    let header_visible = state.borrow().header_visible;

    let header_rev = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .reveal_child(header_visible)
        .child(&header.bar)
        .build();

    // Keep the card's top and left edges tidy as the header / sidebar come and go.
    let round_top = {
        let card = card.clone();
        move |header_shown: bool| card.set_margin_top(if header_shown { 0 } else { 8 })
    };
    round_top(header_visible);
    header_rev.connect_reveal_child_notify(move |r| round_top(r.reveals_child()));
    header.toggle.connect_active_notify({
        let card = card.clone();
        move |t| card.set_margin_start(if t.is_active() { 0 } else { 8 })
    });

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.append(&header_rev);
    root.append(&content);
    content.set_vexpand(true);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Gtk sidebar")
        .default_width(w)
        .default_height(h)
        //.child(&content)
        .child(&root)
        .build();
    if state.borrow().frosted {
        window.add_css_class("frosted");
    }

    if maximized {
        window.maximize();
    }

    header.toggle.set_active(sidebar);
    card.set_margin_start(if sidebar { 0 } else { 8 });
    if stack.child_by_name(&page).is_some() {
        stack.set_visible_child_name(&page);
    }

    // true = header hides itself and appears on hover at the top edge
    let auto = Rc::new(Cell::new(!header_visible));

    window.connect_close_request({
        let (state, stack, toggle, auto) = (
            state.clone(),
            stack.clone(),
            header.toggle.clone(),
            auto.clone(),
        );
        move |win| {
            let mut s = state.borrow_mut();
            //s.header_visible = header.bar.is_visible();
            s.maximized = win.is_maximized();
            if !s.maximized {
                s.width = win.width();
                s.height = win.height();
            }
            s.sidebar_visible = toggle.is_active();
            s.header_visible = !auto.get();
            if let Some(name) = stack.visible_child_name() {
                s.page = name.to_string();
            }
            state::save(&s);
            glib::Propagation::Proceed
        }
    });

    // Reveal when the pointer touches the top edge. Capture phase so the
    // WebView can't swallow the event.
    let motion = EventControllerMotion::new();
    motion.set_propagation_phase(PropagationPhase::Capture);
    motion.connect_motion({
        let (rev, auto) = (header_rev.clone(), auto.clone());
        move |_, _, y| {
            if auto.get() && y < 6.0 {
                rev.set_reveal_child(true);
            }
        }
    });
    root.add_controller(motion);

    // Hide again shortly after the pointer leaves the header.
    let leave = EventControllerMotion::new();
    leave.connect_leave({
        let (rev, auto, search) = (header_rev.clone(), auto.clone(), header.search.clone());
        move |_| {
            let (rev, auto, search) = (rev.clone(), auto.clone(), search.clone());
            glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
                if auto.get() && !search.has_focus() {
                    rev.set_reveal_child(false);
                }
            });
        }
    });

    //connect_close_request
    let toggle_header = gio::ActionEntry::builder("toggle-header")
        .activate({
            let (rev, auto) = (header_rev.clone(), auto.clone());
            move |_app: &Application, _, _| {
                auto.set(!auto.get()); // true = hidden, hover-reveal
                rev.set_reveal_child(!auto.get());
            }
        })
        .build();
    app.add_action_entries([toggle_header]);
    app.set_accels_for_action("app.toggle-header", &["<Ctrl><Shift>h"]);

    let focus_search = gio::ActionEntry::builder("focus-search")
        .activate({
            let (search, header_rev) = (header.search.clone(), header_rev.clone());
            move |_app: &Application, _, _| {
                header_rev.set_reveal_child(true);
                search.grab_focus();
            }
        })
        .build();
    app.add_action_entries([focus_search]);
    app.set_accels_for_action("app.focus-search", &["<Ctrl>k", "<Ctrl>f"]);

    header_rev.add_controller(leave);
    //close_request
    sync_dark_class(&window);

    if let Some(settings) = gtk::Settings::default() {
        let refresh = Rc::new({
            let (window, stack) = (window.clone(), stack.clone());
            move || {
                sync_dark_class(&window);
                for page in pages::PAGES {
                    if let Some(wv) = stack
                        .child_by_name(page.id)
                        .and_then(|w| w.downcast::<webkit6::WebView>().ok())
                    {
                        crate::web::webview::set_dark(&wv, style::is_dark())
                    }
                }
            }
        });
        settings.connect_gtk_interface_color_scheme_notify({
            let r = refresh.clone();
            move |_| r()
        });
        settings.connect_gtk_theme_name_notify(move |_| refresh());
    }

    menu::install_actions(app, &window, &stack);

    header.search.set_key_capture_widget(Some(&window));
    window.present();
}

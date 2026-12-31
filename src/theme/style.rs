//src/ui/style.rs
use gtk::{gdk, CssProvider};

// ---------------------------------------------------------------------------
// Presets offered in Settings
// ---------------------------------------------------------------------------

pub const CHROME_DARK_PRESETS: &[&str] = &["#1e1e2e", "#2b3a55", "#1f3d36", "#3b2a4a", "#4a2c2a"];
pub const CHROME_LIGHT_PRESETS: &[&str] = &["#e8e4db", "#dfe6ee", "#dcebe0", "#f2e1df", "#e8e2f2"];
pub const ACCENT_PRESETS: &[&str] = &[
    "#3584e4", "#33b074", "#e5a50a", "#e66100", "#9141ac", "#e01b24",
];

/// The header's own controls. Child combinators (`>`) matter: a plain
/// `headerbar.chrome button` would also hit buttons inside its popovers.
const HEADER_BUTTONS: &[&str] = &[
    "box.start > button",
    "box.end > button",
    ".linked > button",
    "menubutton > button",
    "windowcontrols > button",
];

// ---------------------------------------------------------------------------
// Static CSS (defaults that follow the GTK theme)
// ---------------------------------------------------------------------------
const BASE_CSS: &str = r#"
/* Section header ("Pages  +"): small and muted, like the picture */
.section-label { font-size: 12px; font-weight: 600; opacity: 0.65; }
.section-toggle { padding: 2px 8px; min-height: 28px; border-radius: 8px; }
.section-add { padding: 2px; min-width: 28px; min-height: 28px; border-radius: 8px; opacity: 0.65; }
.section-add:hover { opacity: 1; }

/* Trailing action on a row (delete): faint until you hover the row */
.row-action { opacity: 0; min-width: 24px; min-height: 24px; padding: 0; }
row:hover .row-action, row:selected .row-action { opacity: 1; }
button.sidebar-toggle:checked { background: #3584e4; color: white; }
button.sidebar-toggle:active  { background: #1c71d8; color: white; }

.sidebar-col scrolledwindow,
.sidebar-col scrolledwindow undershoot.top,
.sidebar-col scrolledwindow undershoot.bottom,
.sidebar-col scrolledwindow overshoot.top,
.sidebar-col scrolledwindow overshoot.bottom {
    background: none;
    background-image: none;
    border: none;
    box-shadow: none;
}
.sidebar-col viewport { background: none; }

.app-bg,
headerbar.chrome {
background: @theme_bg_color;
background-image: none;
}

/* Frosted chrome: translucent, so the compositor's blur shows through. */
window.frosted.background { background: transparent; }
window.frosted .app-bg,
window.frosted headerbar.chrome { background: alpha(@theme_bg_color, 0.65); }

headerbar.chrome,
headerbar.chrome:backdrop,
window headerbar.chrome {
box-shadow: none;
border: none;
border-bottom: none;
outline: none;
background-image: none;
}

.app-title {
font-family: "Thedus", sans-serif;
/*font-family: "Cropar", sans-serif;*/
font-size: 30px;
font-weight: normal;
letter-spacing: 1px;
}
/*window.dark .app-title { color: #3584e4; }*/
window.dark .file-icon { filter: invert(1); }

/* Color emoji must NOT be inverted in dark mode (looks brown otherwise). */
.emoji-bar, .emoji-btn, .emoji-btn label,
.messages-list, .messages-list label,
.outgoing-bubble, .incoming-bubble {
    filter: none;
}
.emoji-btn {
    min-width: 36px;
    min-height: 36px;
    padding: 2px;
    font-size: 18px;
}
.content-card {
border-radius: 8px;
background: @theme_base_color;
color: @theme_fg_color;
}

.sidebar-col list { background: none; }

/* Rows: rounded, with room around them */
.sidebar-col .navigation-sidebar row {
    border-radius: 12px;
    margin: 2px 6px;
    border: 1px solid transparent;
}
/* Selected page: soft gradient, thin border, bright bar on the right edge */
.sidebar-col .navigation-sidebar row:selected {
    background-color: transparent;
    background-image: linear-gradient(90deg,
        alpha(@theme_selected_bg_color, 0.06),
        alpha(@theme_selected_bg_color, 0.30));
    border-color: alpha(@theme_selected_bg_color, 0.35);
    box-shadow: inset -3px 0 0 @theme_selected_bg_color;
}

/* Count badge (the grey pill next to Chat) */
.count-badge {
    background: alpha(@theme_fg_color, 0.16);
    border-radius: 8px;
    min-width: 18px;
    min-height: 18px;
    padding: 0 6px;
    font-size: 11px;
    font-weight: 700;
}
.count-badge.rail-badge {
    background: @theme_selected_bg_color;
    color: @theme_selected_fg_color;
    min-width: 12px;
    min-height: 12px;
    padding: 0 2px;
    font-size: 9px;
    margin: -6px -8px 0 0;
}
.new-badge {
    background: @theme_selected_bg_color;
    color: @theme_selected_fg_color;
    border-radius: 8px;
    padding: 0 6px;
    font-size: 10px;
    font-weight: 700;
}
.new-badge.new-dot {
    background: #3584e4;
    font-size: 1px;
    min-width: 7px;
    min-height: 7px;
    padding: 0;
    border-radius: 999px;
    margin: -3px 0 0 -4px;
}
.sidebar-col separator {
    background: #333333;
    min-height: 1px;
}

button.swatch {
    min-width: 24px;
    min-height: 24px;
    padding: 0;
    border-radius: 999px;
    border: 2px solid alpha(currentColor, 0.25);
}

/* Accounts popover, laid out like Brave's profile menu */
.account-card {
    background: alpha(@theme_fg_color, 0.08);
    border-radius: 12px;
    padding: 18px 12px;
}
.account-name { font-weight: 700; font-size: 16px; }
.account-sub { font-size: 12px; opacity: 0.6; }
.account-heading { font-size: 12px; font-weight: 700; opacity: 0.7; margin: 10px 8px 4px; }
.account-action { border-radius: 8px; padding: 8px 10px; }
.avatar-big { font-size: 28px; }
popover > contents { border-radius: 12px; }

.avatar {
    border-radius: 999px;
    color: white;
    font-weight: bold;
}
.avatar-0 { background: #3584e4; }
.avatar-1 { background: #33b074; }
.avatar-2 { background: #e5a50a; }
.avatar-3 { background: #e66100; }
.avatar-4 { background: #9141ac; }
.avatar-5 { background: #865e3c; }

.notif-badge {
    background: #e01b24;
    color: white;
    border-radius: 999px;
    min-width: 16px;
    min-height: 16px;
    padding: 0 4px;
    font-size: 10px;
    font-weight: bold;
}
"#;

// ---------------------------------------------------------------------------
// User colour templates. %NAME% placeholders are filled in by `set_colors`.
// ---------------------------------------------------------------------------

/// Header + sidebar colour. %BG%/%FG% are the colour and a readable text
/// colour; %BTN% etc. are selector lists built from HEADER_BUTTONS.
const CHROME_CSS: &str = r#"
.app-bg, headerbar.chrome { background: %BG%; background-image: none; }
window.frosted .app-bg, window.frosted headerbar.chrome { background: alpha(%BG%, 0.65); }
headerbar.chrome { color: %FG%; }
.sidebar-col { color: %FG%; }
.sidebar-col separator { background: alpha(%FG%, 0.18); }
.count-badge { background: alpha(%FG%, 0.18); }
.count-badge.rail-badge { background: @theme_selected_bg_color; color: @theme_selected_fg_color; }

/* Popovers keep the normal theme colours. */
headerbar.chrome popover,
headerbar.chrome popover > contents { border-radius: 12px; 
color: @theme_fg_color;
}

/* Header controls: transparent, drawn straight on the chrome colour. */
%BTN%, %ICON%, %TEXT% { color: %FG%; }
%BTN% { background: none; box-shadow: none; }
%HOVER% { background: alpha(%FG%, 0.15); }
%PRESS% { background: alpha(%FG%, 0.25); }

headerbar.chrome label.notif-badge,
headerbar.chrome label.avatar { color: #ffffff; }
"#;

/// Accent colour. %BG%/%FG% are the colour and a readable text colour.
const ACCENT_CSS: &str = r#"
button.sidebar-toggle:checked,
headerbar.chrome button.sidebar-toggle:checked,
button.suggested-action,
switch:checked { background: %BG%; background-image: none; color: %FG%; }
.sidebar-col .navigation-sidebar row:selected {
    background-color: transparent;
    background-image: linear-gradient(90deg, alpha(%BG%, 0.06), alpha(%BG%, 0.30));
    border-color: alpha(%BG%, 0.35);
    box-shadow: inset -3px 0 0 %BG%;
}
.count-badge.rail-badge,
.new-badge { background: %BG%; color: %FG%; }
"#;

thread_local! {
    /// The user's colours; rewritten whenever a colour setting changes.
    static COLORS: CssProvider = CssProvider::new();
}

// ---------------------------------------------------------------------------
// Colour helpers
// ---------------------------------------------------------------------------

/// CSS class that paints a swatch button with `hex`.
pub fn swatch_class(hex: &str) -> String {
    format!("sw-{}", hex.trim_start_matches('#'))
}

pub fn to_hex(c: &gdk::RGBA) -> String {
    let b = |v: f32| (v * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.red()), b(c.green()), b(c.blue()))
}

/// Black or white, whichever is readable on `c`.
fn readable_on(c: &gdk::RGBA) -> &'static str {
    let lum = 0.299 * c.red() + 0.587 * c.green() + 0.114 * c.blue();
    if lum > 0.6 {
        "#1e1e1e"
    } else {
        "#ffffff"
    }
}

/// Comma-separated selectors for every header control, with `suffix` appended.
fn header_selectors(suffix: &str) -> String {
    HEADER_BUTTONS
        .iter()
        .map(|b| format!("headerbar.chrome {b}{suffix}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One `.sw-xxxxxx` rule per preset colour.
fn swatch_css() -> String {
    CHROME_DARK_PRESETS
        .iter()
        .chain(CHROME_LIGHT_PRESETS)
        .chain(ACCENT_PRESETS)
        .map(|h| {
            format!(
                ".{} {{ background: {h}; background-image: none; }}\n",
                swatch_class(h)
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Apply (or clear, with None) the header/sidebar colour and the accent colour.
pub fn set_colors(chrome: Option<&str>, accent: Option<&str>) {
    let mut css = String::new();

    if let Some(c) = chrome.and_then(|h| gdk::RGBA::parse(h).ok()) {
        css += &CHROME_CSS
            .replace("%BG%", &to_hex(&c))
            .replace("%FG%", readable_on(&c))
            .replace("%BTN%", &header_selectors(""))
            .replace("%ICON%", &header_selectors(" image"))
            .replace("%TEXT%", &header_selectors(" label"))
            .replace("%HOVER%", &header_selectors(":hover:not(:checked)"))
            .replace("%PRESS%", &header_selectors(":active:not(:checked)"));
    }

    if let Some(c) = accent.and_then(|h| gdk::RGBA::parse(h).ok()) {
        css += &ACCENT_CSS
            .replace("%BG%", &to_hex(&c))
            .replace("%FG%", readable_on(&c));
    }

    COLORS.with(|p| p.load_from_string(&css));
}

/// True when the GTK theme is currently dark.
pub fn is_dark() -> bool {
    gtk::Settings::default().is_some_and(|s| match s.gtk_interface_color_scheme() {
        gtk::InterfaceColorScheme::Dark => true,
        gtk::InterfaceColorScheme::Light => false,
        // Default / Unsupported: no preference, judge by the theme name.
        _ => s
            .gtk_theme_name()
            .is_some_and(|n| n.to_lowercase().contains("dark")),
    })
}

pub fn set_scheme(choice: Option<bool>) {
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_interface_color_scheme(match choice {
            None => gtk::InterfaceColorScheme::Default,
            Some(true) => gtk::InterfaceColorScheme::Dark,
            Some(false) => gtk::InterfaceColorScheme::Light,
        });

        // Outside Hyprland/GNOME many themes ignore color-scheme alone.
        // Pin Adwaita light/dark when the user forces a mode (change names if needed).
        match choice {
            Some(true) => s.set_gtk_theme_name(Some("Adwaita-dark")),
            Some(false) => s.set_gtk_theme_name(Some("Adwaita")),
            None => {}
        }
    }
}

/// Load the app's CSS for the whole display. Call once at startup.
pub fn load() {
    let display = gdk::Display::default().expect("no display");

    let base = CssProvider::new();
    base.load_from_string(&format!("{BASE_CSS}{}", swatch_css()));
    gtk::style_context_add_provider_for_display(
        &display,
        &base,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    // Added second, so the user's colours win over the defaults above.
    COLORS.with(|p| {
        gtk::style_context_add_provider_for_display(
            &display,
            p,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        )
    });
}

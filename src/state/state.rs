use gtk::glib;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, fs, path::PathBuf, rc::Rc};

pub type Shared = Rc<RefCell<State>>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)] // missing fields (older files) fall back to defaults
pub struct State {
    pub custom_pages: Vec<CustomPage>,
    pub seen_new: Vec<String>, // "new" pages already opened
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    pub sidebar_visible: bool,
    pub collapse_hides: bool, // collapsing hides the sidebar instead of showing icons
    pub header_visible: bool,
    pub page: String,
    pub dark: Option<bool>,           // None = follow the system
    pub chrome_color: Option<String>, // header + sidebar background in dark mode (hex)
    pub chrome_color_light: Option<String>, // same, in light mode
    pub accent_color: Option<String>, // toggle, selection, switches (hex)
    pub frosted: bool,                // translucent header + sidebar (compositor blur)
    pub devtools: bool,
    pub zoom: f64,
    pub accounts: Vec<String>,
    pub account: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            header_visible: true,
            width: 800,
            height: 500,
            maximized: false,
            sidebar_visible: true,
            collapse_hides: false,
            page: "home".into(),
            dark: None,
            chrome_color: None,
            chrome_color_light: None,
            accent_color: None,
            frosted: true,
            devtools: true,
            zoom: 1.0,
            accounts: Vec::new(),
            account: None,
            custom_pages: Vec::new(),
            seen_new: Vec::new(),
        }
    }
}

fn path() -> PathBuf {
    glib::user_config_dir()
        .join("gtk-sidebar")
        .join("state.json")
}

impl State {
    /// The header/sidebar colour for the current mode.
    pub fn chrome(&self, dark: bool) -> Option<&str> {
        if dark {
            self.chrome_color.as_deref()
        } else {
            self.chrome_color_light.as_deref()
        }
    }
}

pub fn load() -> Shared {
    let state = fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    Rc::new(RefCell::new(state))
}

pub fn save(state: &State) {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(p, json);
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CustomPage {
    pub id: String,
    pub title: String,
    pub url: String,
    // Sidebar category: "top", "overview", "work" or "footer".
    #[serde(default = "default_group")]
    pub group: String,
    /// Id of the page it is nested under (built-in or your own), if any.
    #[serde(default)]
    pub parent: Option<String>,
}
fn default_group() -> String {
    "work".into()
}

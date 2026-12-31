// src/ui/pages.rs
// Single source of truth: the sidebar rows and the stack pages are both
// generated from the PAGES table, in this order.
use gtk::prelude::*;
use gtk::{Stack, StackTransitionType, Widget};

use crate::net::chat;
use crate::state::{CustomPage, Shared};
use crate::ui::settings;
use crate::web::webview;

#[derive(PartialEq, Clone, Copy)]
pub enum Group {
    Top,
    Overview,
    Work,
    Footer,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Top, Group::Overview, Group::Work, Group::Footer];

    /// How it is saved in state.json.
    pub fn key(self) -> &'static str {
        match self {
            Group::Top => "top",
            Group::Overview => "overview",
            Group::Work => "work",
            Group::Footer => "footer",
        }
    }

    pub fn from_key(k: &str) -> Option<Group> {
        match k {
            "top" => Some(Group::Top),
            "overview" => Some(Group::Overview),
            "work" => Some(Group::Work),
            "footer" => Some(Group::Footer),
            _ => None,
        }
    }

    /// The label on the category header.
    pub fn title(self) -> &'static str {
        match self {
            Group::Top => "Main",
            Group::Overview => "Overview",
            Group::Work => "Work",
            Group::Footer => "More",
        }
    }
}

/// A page as the sidebar sees it: built-in or made by the user.
#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub group: Group,
    pub parent: Option<String>,
    pub custom: bool,
}

/// The built-in PAGES plus the user's own pages.
pub fn entries(state: &Shared) -> Vec<Entry> {
    let mut all: Vec<Entry> = PAGES
        .iter()
        .map(|p| Entry {
            id: p.id.to_string(),
            title: p.title.trim().to_string(),
            icon: p.icon.to_string(),
            group: p.group,
            parent: p.parent.map(|s| s.to_string()),
            custom: false,
        })
        .collect();
    for cp in state.borrow().custom_pages.iter() {
        all.push(Entry {
            id: cp.id.clone(),
            title: cp.title.clone(),
            icon: "web-browser-symbolic".to_string(),
            group: Group::from_key(&cp.group).unwrap_or(Group::Work),
            parent: cp.parent.clone(),
            custom: true,
        });
    }
    all
}
pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    /// Theme icon name, "embedded:<name>", or a file path (see icons.rs).
    pub icon: &'static str,
    /// Loaded into a WebView. Ignored by pages that are built natively.
    pub url: &'static str,
    pub group: Group,
    /// Id of the page this one is nested under (same group, one level only).
    pub parent: Option<&'static str>,
}

/// Ids of pages to mark "new". Add a page's id here when you introduce it;
/// its badge goes away once the user has opened it.
//pub const NEW_PAGES: &[&str] = &["schedule-2"];
pub const NEW_PAGES: &[&str] = &[];

pub const PAGES: &[Page] = &[
    Page {
        id: "home",
        title: "Home",
        icon: "go-home-symbolic",
        url: "https://google.com",
        group: Group::Top,
        parent: None,
    },
    Page {
        id: "search",
        title: "Search",
        icon: "system-search-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Top,
        parent: None,
    },
    Page {
        id: "schedule",
        title: "Schedule",
        icon: "x-office-calendar-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Top,
        parent: None,
    },
    Page {
        id: "dashboard",
        title: "Dashboard",
        icon: "view-grid-symbolic",
        url: "https://hypr.land/news/26_lua/",
        group: Group::Overview,
        parent: None,
    },
    Page {
        id: "news",
        title: "News",
        icon: "view-paged-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Overview,
        parent: None,
    },
    Page {
        id: chat::PAGE_ID,
        title: "Chats",
        icon: "embedded:chat",
        url: "", // native: the chat app (see chat.rs)
        group: Group::Overview,
        parent: None,
    },
    Page {
        id: "orders",
        title: "Orders",
        icon: "view-list-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "business",
        title: "Business",
        icon: "system-users-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "riders",
        title: "Riders",
        icon: "embedded:rider",
        url: "https://hypr.land/news/26_lua/",
        group: Group::Work,
        parent: Some("business"),
    },
    Page {
        id: "assets",
        title: "Assets",
        icon: "package-x-generic-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "expenses",
        title: "Expenses",
        icon: "embedded:analytics", // or "wallet-symbolic"
        url: "https://hypr.land/news/26_lua/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "invoice",
        title: "Invoice",
        icon: "x-office-document-symbolic",
        url: "http://127.0.0.1/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "library",
        title: "Library",
        icon: "folder-symbolic",
        url: "https://hypr.land/news/26_lua/",
        group: Group::Work,
        parent: None,
    },
    Page {
        id: "help",
        title: "Help",
        icon: "help-faq-symbolic",
        url: "https://google.com",
        group: Group::Footer,
        parent: None,
    },
    Page {
        id: "trash",
        title: "Trash",
        icon: "user-trash-symbolic",
        url: "https://hypr.land/news/26_lua/",
        group: Group::Footer,
        parent: None,
    },
    Page {
        id: "settings",
        title: "Settings",
        icon: "applications-system-symbolic",
        url: "", // native: the settings page (see settings.rs)
        group: Group::Footer,
        parent: None,
    },
];

/// A page the user created (stored in state.json), shown as a WebView.
pub fn add_custom_view(stack: &Stack, cp: &CustomPage) {
    stack.add_titled(&webview::build(&cp.url), Some(&cp.id), &cp.title);
}

/// The widget that shows `page`. Pages that are not plain web pages are
/// listed here, and everything else becomes a WebView.
fn view_for(page: &Page, stack: &Stack, state: &Shared) -> Widget {
    match page.id {
        chat::PAGE_ID => chat::build().upcast(),
        "settings" => settings::build(stack, state).upcast(),
        _ => webview::build(page.url).upcast(),
    }
}

/// Build the stack: one child per page, then the user's own pages.
/// WebViews load their URL the first time they are shown.
pub fn build(state: &Shared) -> Stack {
    let stack = Stack::builder()
        .transition_type(StackTransitionType::Crossfade)
        .hexpand(true)
        .vexpand(true)
        .build();

    for page in PAGES {
        // Settings needs the finished stack to reach the WebViews, so it is
        // built after the others.
        if page.id == "settings" {
            continue;
        }
        stack.add_titled(&view_for(page, &stack, state), Some(page.id), page.title);
    }
    if let Some(page) = PAGES.iter().find(|p| p.id == "settings") {
        stack.add_titled(&view_for(page, &stack, state), Some(page.id), page.title);
    }

    for cp in state.borrow().custom_pages.iter() {
        add_custom_view(&stack, cp);
    }

    stack
}

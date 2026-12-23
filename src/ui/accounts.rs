//src/ui/accounts.rs
//! The account button in the header and its popover, laid out like Brave's
//! profile menu: a card for the current account, a list of the other accounts,
//! then action rows (add, sign out, manage).

use gtk::prelude::*;
use gtk::{
    Align, Box as GtkBox, Button, Entry, Image, Label, ListBox, MenuButton, Orientation, Popover,
    Revealer, SelectionMode, Separator,
};
use std::rc::Rc;

use crate::state::Shared;

/// Round avatar with the account's initial, a stand-in for `adw::Avatar`.
fn avatar(size: i32, text: Option<&str>) -> Label {
    let l = Label::builder()
        .halign(Align::Center)
        .valign(Align::Center)
        .width_request(size)
        .height_request(size)
        .css_classes(["avatar"])
        .build();
    set_avatar_text(&l, text);
    l
}

fn set_avatar_text(avatar: &Label, text: Option<&str>) {
    for i in 0..6 {
        avatar.remove_css_class(&format!("avatar-{i}"));
    }
    let text = text.unwrap_or("").trim();
    let initial = text
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    avatar.set_label(&initial);

    // Same name -> same colour.
    let hash = text
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    avatar.add_css_class(&format!("avatar-{}", hash % 6));
}

/// A full-width menu row: icon, then text, left-aligned.
fn action_row(icon: &str, text: &str) -> Button {
    let inner = GtkBox::new(Orientation::Horizontal, 12);
    inner.append(&Image::from_icon_name(icon));
    inner.append(
        &Label::builder()
            .label(text)
            .xalign(0.0)
            .hexpand(true)
            .build(),
    );
    Button::builder()
        .child(&inner)
        .css_classes(["flat", "account-action"])
        .build()
}

fn thin_divider() -> Separator {
    let sep = Separator::new(Orientation::Horizontal);
    sep.set_margin_top(6);
    sep.set_margin_bottom(6);
    sep
}

#[derive(Clone)]
pub struct Accounts {
    pub button: MenuButton,
    state: Shared,
    popover: Popover,
    list: ListBox,
    others_label: Label,
    small_avatar: Label,
    big_avatar: Label,
    name: Label,
    subtitle: Label,
    sign_out: Button,
    on_change: Rc<dyn Fn(Option<String>)>,
}

impl Accounts {
    /// `on_change` runs whenever the active account changes (None = signed out).
    pub fn new(state: &Shared, on_change: impl Fn(Option<String>) + 'static) -> Self {
        let small_avatar = avatar(24, None);

        // Card for the current account: big avatar, name, status.
        let big_avatar = avatar(64, None);
        big_avatar.add_css_class("avatar-big");
        let name = Label::builder().css_classes(["account-name"]).build();
        let subtitle = Label::builder().css_classes(["account-sub"]).build();
        let card = GtkBox::new(Orientation::Vertical, 6);
        card.add_css_class("account-card");
        card.append(&big_avatar);
        card.append(&name);
        card.append(&subtitle);

        // The other accounts.
        let others_label = Label::builder()
            .label("Other accounts")
            .xalign(0.0)
            .css_classes(["account-heading"])
            .build();
        let list = ListBox::builder()
            .selection_mode(SelectionMode::None)
            .css_classes(["navigation-sidebar"])
            .build();

        // Actions. "Add account" reveals an entry inline, with no separate dialog.
        let entry = Entry::builder()
            .placeholder_text("Account name")
            .margin_start(4)
            .margin_end(4)
            .margin_bottom(4)
            .build();
        let entry_revealer = Revealer::builder().child(&entry).build();
        let add_btn = action_row("contact-new-symbolic", "Add account");
        let sign_out = action_row("system-log-out-symbolic", "Sign out");
        let manage = action_row("applications-system-symbolic", "Manage accounts");

        let content = GtkBox::new(Orientation::Vertical, 2);
        content.set_margin_top(8);
        content.set_margin_bottom(8);
        content.set_margin_start(8);
        content.set_margin_end(8);
        content.set_width_request(300);
        content.append(&card);
        content.append(&others_label);
        content.append(&list);
        content.append(&thin_divider());
        content.append(&add_btn);
        content.append(&entry_revealer);
        content.append(&sign_out);
        content.append(&manage);

        let popover = Popover::new();
        popover.set_has_arrow(false);
        popover.set_child(Some(&content));
        let button = MenuButton::builder()
            .child(&small_avatar)
            .popover(&popover)
            .build();

        let this = Self {
            button,
            state: state.clone(),
            popover,
            list,
            others_label,
            small_avatar,
            big_avatar,
            name,
            subtitle,
            sign_out: sign_out.clone(),
            on_change: Rc::new(on_change),
        };

        add_btn.connect_clicked({
            let (r, e) = (entry_revealer.clone(), entry.clone());
            move |_| {
                r.set_reveal_child(true);
                e.grab_focus();
            }
        });
        entry.connect_activate({
            let (this, r) = (this.clone(), entry_revealer.clone());
            move |e| {
                this.add(e.text().trim());
                e.set_text("");
                r.set_reveal_child(false);
            }
        });
        sign_out.connect_clicked({
            let this = this.clone();
            move |_| this.set_active(None)
        });
        // Opens the Settings page through the app's "preferences" action.
        manage.connect_clicked({
            let popover = this.popover.clone();
            move |b| {
                popover.popdown();
                let _ = b.activate_action("app.preferences", None);
            }
        });
        this.popover.connect_closed({
            let r = entry_revealer.clone();
            move |_| r.set_reveal_child(false)
        });

        this.refresh();
        this
    }

    fn add(&self, name: &str) {
        if name.is_empty() {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if !s.accounts.iter().any(|a| a == name) {
                s.accounts.push(name.to_string());
            }
        }
        self.set_active(Some(name.to_string()));
    }

    fn remove(&self, name: &str) {
        let was_active = {
            let mut s = self.state.borrow_mut();
            s.accounts.retain(|a| a != name);
            s.account.as_deref() == Some(name)
        };
        if was_active {
            self.set_active(None);
        } else {
            self.refresh();
        }
    }

    fn set_active(&self, name: Option<String>) {
        self.state.borrow_mut().account = name.clone();
        self.refresh();
        self.popover.popdown();
        (self.on_change)(name);
    }

    fn refresh(&self) {
        let (accounts, active) = {
            let s = self.state.borrow();
            (s.accounts.clone(), s.account.clone())
        };

        // The card and the header button.
        self.name
            .set_label(active.as_deref().unwrap_or("Not signed in"));
        self.subtitle.set_label(if active.is_some() {
            "Signed in"
        } else {
            "Pick an account below"
        });
        set_avatar_text(&self.small_avatar, active.as_deref());
        set_avatar_text(&self.big_avatar, active.as_deref());
        self.sign_out.set_sensitive(active.is_some());

        // The list shows the other accounts only, like Brave.
        let others: Vec<String> = accounts
            .into_iter()
            .filter(|a| Some(a.as_str()) != active.as_deref())
            .collect();
        self.others_label.set_visible(!others.is_empty());
        self.list.set_visible(!others.is_empty());

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        for acc in others {
            let label_box = GtkBox::new(Orientation::Horizontal, 12);
            label_box.append(&avatar(28, Some(&acc)));
            label_box.append(
                &Label::builder()
                    .label(&acc)
                    .hexpand(true)
                    .xalign(0.0)
                    .build(),
            );

            let pick = Button::builder()
                .child(&label_box)
                .hexpand(true)
                .css_classes(["flat", "account-action"])
                .build();
            pick.connect_clicked({
                let (this, acc) = (self.clone(), acc.clone());
                move |_| this.set_active(Some(acc.clone()))
            });

            let del = Button::builder()
                .icon_name("user-trash-symbolic")
                .css_classes(["flat", "row-action"])
                .valign(Align::Center)
                .tooltip_text("Remove account")
                .build();
            del.connect_clicked({
                let (this, acc) = (self.clone(), acc.clone());
                move |_| {
                    // Deferred: the rebuild destroys this button.
                    let (this, acc) = (this.clone(), acc.clone());
                    gtk::glib::idle_add_local_once(move || this.remove(&acc));
                }
            });

            let row = GtkBox::new(Orientation::Horizontal, 0);
            row.append(&pick);
            row.append(&del);
            self.list.append(&row);
        }
    }
}

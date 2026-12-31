//src/ui/sidebar.rs
//! The sidebar. Every category (Main, Overview, Work) has a header with a "+"
//! button, and most top-level pages have a "+" for adding sub pages. The More
//! category is fixed: always open, no "+".
//! Rows come from `pages::entries()`: the built-in PAGES table plus the user's
//! own pages from state.json.

use super::pages::{self, Entry, Group};
use crate::state::badges;
use crate::state::{CustomPage, Shared};
use crate::theme::icons;
use gtk::prelude::*;
use gtk::{
    glib, Align, Box as GtkBox, Button, Entry as TextEntry, Image, Label, ListBox, ListBoxRow,
    Orientation, Overlay, PolicyType, Popover, PositionType, Revealer, RevealerTransitionType, ScrolledWindow, SelectionMode,
    Separator, Stack, Window,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const WIDTH: i32 = 200;
const RAIL_WIDTH: i32 = 60;

// ---------- what is currently in the sidebar ----------

thread_local! {
    static ENTRIES: RefCell<Vec<Entry>> = RefCell::new(Vec::new());
    /// Each foldable section: its list and the chevron showing its state.
    static SECTIONS: RefCell<Vec<(Revealer, Image)>> = RefCell::new(Vec::new());
}

/// Every page shown in the sidebar right now (built-in and user-made).
pub fn entries() -> Vec<Entry> {
    ENTRIES.with(|e| e.borrow().clone())
}

fn find(id: &str) -> Option<Entry> {
    ENTRIES.with(|e| e.borrow().iter().find(|x| x.id == id).cloned())
}

/// Shared by every handler in the sidebar.
struct Ctx {
    stack: Stack,
    state: Shared,
    lists: Vec<(Group, ListBox)>,
}

impl Ctx {
    fn boxes(&self) -> Vec<ListBox> {
        self.lists.iter().map(|(_, l)| l.clone()).collect()
    }
}

// ---------- adding and deleting user pages ----------

fn add_custom(ctx: &Rc<Ctx>, group: Group, parent: Option<String>, title: String, url: String) {
    let cp = CustomPage {
        id: format!("custom-{}", glib::real_time()),
        title,
        url,
        group: group.key().to_string(),
        parent,
    };
    ctx.state.borrow_mut().custom_pages.push(cp.clone());
    crate::state::save(&ctx.state.borrow());
    pages::add_custom_view(&ctx.stack, &cp);
    rebuild(ctx);
    ctx.stack.set_visible_child_name(&cp.id);
}

/// Deleting a page also deletes its sub pages.
fn delete_custom(ctx: &Rc<Ctx>, id: &str) {
    let mut gone: Vec<String> = vec![id.to_string()];
    {
        let s = ctx.state.borrow();
        loop {
            let before = gone.len();
            for cp in &s.custom_pages {
                let child = cp.parent.as_ref().is_some_and(|p| gone.contains(p));
                if child && !gone.contains(&cp.id) {
                    gone.push(cp.id.clone());
                }
            }
            if gone.len() == before {
                break;
            }
        }
    }

    ctx.state
        .borrow_mut()
        .custom_pages
        .retain(|p| !gone.contains(&p.id));
    let showing_one = ctx
        .stack
        .visible_child_name()
        .is_some_and(|n| gone.iter().any(|g| g == n.as_str()));
    if showing_one {
        ctx.stack.set_visible_child_name("home");
    }
    for g in &gone {
        if let Some(child) = ctx.stack.child_by_name(g) {
            ctx.stack.remove(&child);
        }
    }
    crate::state::save(&ctx.state.borrow());
    rebuild(ctx);
}

/// Small modal dialog asking for a title and a URL.
fn ask_new_page(
    from: &impl IsA<gtk::Widget>,
    heading: &str,
    on_ok: impl Fn(String, String) + 'static,
) {
    let title = TextEntry::builder().placeholder_text("Title").build();
    let url = TextEntry::builder()
        .placeholder_text("https://example.com")
        .build();
    let cancel = Button::with_label("Cancel");
    let create = Button::with_label("Create");
    create.add_css_class("suggested-action");

    let buttons = GtkBox::new(Orientation::Horizontal, 8);
    buttons.set_halign(Align::End);
    buttons.append(&cancel);
    buttons.append(&create);

    let body = GtkBox::new(Orientation::Vertical, 10);
    body.append(&title);
    body.append(&url);
    body.append(&buttons);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.set_margin_start(16);
    body.set_margin_end(16);

    let mut win = Window::builder()
        .title(heading)
        .modal(true)
        .default_width(360)
        .child(&body);
    if let Some(parent) = from.root().and_then(|r| r.downcast::<Window>().ok()) {
        win = win.transient_for(&parent);
    }
    let win = win.build();

    let submit = Rc::new({
        let (win, title, url) = (win.clone(), title.clone(), url.clone());
        move || {
            let mut u = url.text().trim().to_string();
            if u.is_empty() {
                return;
            }
            if !u.starts_with("http://") && !u.starts_with("https://") {
                u = format!("https://{u}");
            }
            let t = title.text().trim().to_string();
            let t = if t.is_empty() { u.clone() } else { t };
            on_ok(t, u);
            win.close();
        }
    });
    create.connect_clicked({
        let s = submit.clone();
        move |_| s()
    });
    url.connect_activate({
        let s = submit.clone();
        move |_| s()
    });
    cancel.connect_clicked({
        let w = win.clone();
        move |_| w.close()
    });
    win.present();
}

// ---------- small pieces ----------

fn divider() -> Separator {
    let sep = Separator::new(Orientation::Horizontal);
    sep.set_margin_top(6);
    sep.set_margin_bottom(6);
    sep.set_margin_start(8);
    sep.set_margin_end(8);
    sep
}

/// "▾ Title ........ +" above a list. `collapsible` adds the chevron and lets a
/// click on the title fold the list; `addable` adds the "+" button.
fn section_header(
    title: &str,
    body: &Revealer,
    collapsible: bool,
    addable: bool,
    on_add: impl Fn(&Button) + 'static,
) -> GtkBox {
    let name = Label::builder()
        .label(title)
        .xalign(0.0)
        .hexpand(true)
        .css_classes(["section-label"])
        .build();

    let header = GtkBox::new(Orientation::Horizontal, 0);
    header.set_margin_start(6);
    header.set_margin_end(12);
    header.add_css_class("rail-hide");

    if collapsible {
        // Clicking the title folds or unfolds the list.
        let chevron = Image::from_icon_name("pan-down-symbolic");
        let inner = GtkBox::new(Orientation::Horizontal, 6);
        inner.append(&chevron);
        inner.append(&name);

        let toggle = Button::builder()
            .child(&inner)
            .hexpand(true)
            .css_classes(["flat", "section-toggle"])
            .build();
        toggle.connect_clicked({
            let (body, chevron) = (body.clone(), chevron.clone());
            move |_| {
                let open = !body.reveals_child();
                body.set_reveal_child(open);
                chevron.set_icon_name(Some(if open {
                    "pan-down-symbolic"
                } else {
                    "pan-end-symbolic"
                }));
            }
        });
        SECTIONS.with(|s| s.borrow_mut().push((body.clone(), chevron)));
        header.append(&toggle);
    } else {
        // Plain title: no chevron, nothing to click. The margin lines the text
        // up with the other headers (button padding + chevron + gap).
        name.set_margin_start(30);
        header.append(&name);
    }

    if addable {
        let add = Button::builder()
            .icon_name("list-add-symbolic")
            .css_classes(["flat", "section-add"])
            .tooltip_text("New page")
            .build();
        add.connect_clicked(move |b| on_add(b));
        header.append(&add);
    }

    header
}

fn new_list() -> ListBox {
    ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .build()
}

/// Pages that can't have sub pages: sub pages themselves, the More category,
/// and the pages listed here.
fn takes_sub_pages(entry: &Entry) -> bool {
    const NO_SUBS: [&str; 3] = [crate::net::chat::PAGE_ID, "settings", "trash"];
    entry.parent.is_none() && entry.group != Group::Footer && !NO_SUBS.contains(&entry.id.as_str())
}

// ---------- rows ----------

/// A count pill that hides itself at zero.
fn count_badge(id: &str) -> Label {
    let badge = Label::builder()
        .css_classes(["count-badge"])
        .valign(Align::Center)
        .visible(false)
        .build();
    let weak = badge.downgrade();
    badges::watch(id, move |n| {
        if let Some(b) = weak.upgrade() {
            b.set_visible(n > 0);
            b.set_label(&if n > 99 {
                "99+".to_string()
            } else {
                n.to_string()
            });
        }
    });
    badge
}

/// Has the user still to open this new page?
fn is_new(id: &str, state: &Shared) -> bool {
    pages::NEW_PAGES.contains(&id) && !state.borrow().seen_new.iter().any(|s| s == id)
}

/// Hide `badge` and remember the page once it is the one showing.
fn clear_when_opened(badge: &Label, id: &str, ctx: &Rc<Ctx>) {
    let (weak, id, state) = (badge.downgrade(), id.to_string(), ctx.state.clone());
    let check = move |stack: &Stack| {
        let Some(badge) = weak.upgrade() else { return };
        if stack.visible_child_name().as_deref() != Some(id.as_str()) {
            return;
        }
        badge.set_visible(false);
        if is_new(&id, &state) {
            state.borrow_mut().seen_new.push(id.clone());
            crate::state::save(&state.borrow());
        }
    };
    check(&ctx.stack);
    ctx.stack.connect_visible_child_name_notify(check);
}

fn make_row(entry: &Entry, has_children: bool, ctx: &Rc<Ctx>) -> ListBoxRow {
    let content = GtkBox::new(Orientation::Horizontal, 12);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);
    // The icon, with room for a corner badge in icon-only mode.
    let icon = Overlay::new();
    icon.set_child(Some(&icons::icon(&entry.icon)));
    content.append(&icon);
    content.append(
        &Label::builder()
            .label(entry.title.trim())
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["rail-hide"])
            .build(),
    );

    // "new" pill, or a dot on the icon when only icons show. The wrappers carry
    // the rail classes, so a cleared badge stays hidden when the mode changes.
    if is_new(&entry.id, &ctx.state) {
        let pill = Label::builder()
            .label("new")
            .css_classes(["new-badge"])
            .valign(Align::Center)
            .build();
        let holder = GtkBox::new(Orientation::Horizontal, 0);
        holder.add_css_class("rail-hide");
        holder.append(&pill);
        content.append(&holder);
        clear_when_opened(&pill, &entry.id, ctx);

        let dot = Label::builder().css_classes(["new-badge", "new-dot"]).build();
        let corner = GtkBox::new(Orientation::Horizontal, 0);
        corner.add_css_class("rail-only");
        corner.set_visible(false);
        corner.set_halign(Align::Start);
        corner.set_valign(Align::Start);
        corner.append(&dot);
        icon.add_overlay(&corner);
        clear_when_opened(&dot, &entry.id, ctx);
    }

    // Count badges (built-in pages only), driven by badges.rs
    if !entry.custom {
        let holder = GtkBox::new(Orientation::Horizontal, 0);
        holder.add_css_class("rail-hide");
        holder.append(&count_badge(&entry.id));
        content.append(&holder);

        let corner = GtkBox::new(Orientation::Horizontal, 0);
        corner.add_css_class("rail-only");
        corner.set_visible(false);
        corner.set_halign(Align::End);
        corner.set_valign(Align::Start);
        let small = count_badge(&entry.id);
        small.add_css_class("rail-badge");
        corner.append(&small);
        icon.add_overlay(&corner);
    }

    if has_children {
        let arrow = Image::from_icon_name("pan-end-symbolic");
        arrow.add_css_class("rail-hide");
        content.append(&arrow);
    }

    // "+" adds a sub page (one level deep, and not on every page).
    if takes_sub_pages(entry) {
        let add = Button::builder()
            .icon_name("list-add-symbolic")
            .css_classes(["flat", "row-action", "rail-hide"])
            .valign(Align::Center)
            .tooltip_text("Add sub page")
            .build();
        add.connect_clicked({
            let (ctx, parent, group) = (ctx.clone(), entry.id.clone(), entry.group);
            move |b| {
                let (ctx, parent) = (ctx.clone(), parent.clone());
                ask_new_page(b, "New sub page", move |t, u| {
                    add_custom(&ctx, group, Some(parent.clone()), t, u)
                });
            }
        });
        content.append(&add);
    }

    // Trash on user-made pages.
    if entry.custom {
        let del = Button::builder()
            .icon_name("user-trash-symbolic")
            .css_classes(["flat", "row-action", "rail-hide"])
            .valign(Align::Center)
            .tooltip_text("Delete page")
            .build();
        del.connect_clicked({
            let (ctx, id) = (ctx.clone(), entry.id.clone());
            move |_| {
                // Deferred: the rebuild destroys this button.
                let (ctx, id) = (ctx.clone(), id.clone());
                glib::idle_add_local_once(move || delete_custom(&ctx, &id));
            }
        });
        content.append(&del);
    }

    let row = ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_widget_name(&entry.id); // used to find the page, no index needed
    row
}

/// Fill one category's list: its top-level pages, each followed by its
/// (initially hidden) sub pages.
fn fill_list(ctx: &Rc<Ctx>, group: Group, list: &ListBox, all: &[Entry]) {
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }

    // A page is top-level if it has no parent, or its parent no longer exists.
    let is_top = |e: &Entry| {
        e.group == group
            && e.parent
                .as_ref()
                .map_or(true, |p| !all.iter().any(|x| &x.id == p))
    };

    for e in all.iter().filter(|e| is_top(*e)) {
        let kids: Vec<&Entry> = all
            .iter()
            .filter(|c| c.parent.as_deref() == Some(e.id.as_str()))
            .collect();
        list.append(&make_row(e, !kids.is_empty(), ctx));
        for k in kids {
            let r = make_row(k, false, ctx);
            r.set_margin_start(20); // indent
            r.set_visible(false); // collapsed by default
            list.append(&r);
        }
    }
}

/// Rebuild every list from the current pages, then restore the selection.
fn rebuild(ctx: &Rc<Ctx>) {
    let all = pages::entries(&ctx.state);
    ENTRIES.with(|e| *e.borrow_mut() = all.clone());
    for (group, list) in &ctx.lists {
        fill_list(ctx, *group, list, &all);
    }
    if let Some(name) = ctx.stack.visible_child_name() {
        select_by_name(&ctx.boxes(), &name);
    }
}

/// Show/hide the sub pages of `parent_id`. `None` flips the current state.
fn toggle_children(list: &ListBox, parent_id: &str, show: Option<bool>) {
    let mut target = show;
    let mut child = list.first_child();

    while let Some(w) = child {
        let name = w.widget_name();
        let is_child = find(name.as_str()).is_some_and(|e| e.parent.as_deref() == Some(parent_id));
        if is_child {
            let v = target.unwrap_or(!w.is_visible());
            target = Some(v);
            w.set_visible(v);
        }
        child = w.next_sibling();
    }
}

/// Popover with one button per sub page. Does nothing if there are none.
fn show_children_menu(row: &ListBoxRow, parent_id: &str, stack: &Stack) {
    let kids: Vec<Entry> = entries()
        .into_iter()
        .filter(|e| e.parent.as_deref() == Some(parent_id))
        .collect();
    if kids.is_empty() {
        return;
    }

    let menu = GtkBox::new(Orientation::Vertical, 2);
    let popover = Popover::builder()
        .child(&menu)
        .position(PositionType::Right)
        .has_arrow(false)
        .build();
    for kid in kids {
        let line = GtkBox::new(Orientation::Horizontal, 10);
        line.append(&icons::icon(&kid.icon));
        line.append(&Label::new(Some(&kid.title)));
        let button = Button::builder().child(&line).css_classes(["flat"]).build();
        button.connect_clicked({
            let (stack, popover, id) = (stack.clone(), popover.clone(), kid.id);
            move |_| {
                popover.popdown();
                stack.set_visible_child_name(&id);
            }
        });
        menu.append(&button);
    }
    popover.set_parent(row);
    // Deferred, so the popover isn't destroyed while it is still closing.
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}

/// Select the row named `name` in whichever list contains it.
fn select_by_name(lists: &[ListBox], name: &str) {
    let parent = find(name).and_then(|e| e.parent);

    for list in lists {
        if let Some(parent) = &parent {
            toggle_children(list, parent, Some(true));
        }

        let mut child = list.first_child();
        while let Some(w) = child {
            if w.widget_name() == name {
                if let Ok(row) = w.clone().downcast::<ListBoxRow>() {
                    list.select_row(Some(&row));
                }
                return;
            }
            child = w.next_sibling();
        }
    }
}

// ---------- sidebar filter (used by the header search, ">" mode) ----------

/// Show only rows whose title contains `query`. Empty query restores the
/// normal view (sub pages collapsed, except a selected one).
pub fn filter(root: &Revealer, query: &str) {
    let q = query.trim().to_lowercase();
    if let Some(child) = root.child() {
        walk(&child, &q);
    }
}

fn walk(w: &gtk::Widget, q: &str) {
    if let Some(row) = w.downcast_ref::<ListBoxRow>() {
        let name = row.widget_name();
        if let Some(page) = find(name.as_str()) {
            let show = if q.is_empty() {
                page.parent.is_none() || row.is_selected()
            } else {
                page.title.to_lowercase().contains(q)
            };
            row.set_visible(show);
        }
        return; // don't descend into the row's contents
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        walk(&x, q);
        c = x.next_sibling();
    }
}

// ---------- collapsing ----------

thread_local! {
    static COLLAPSED: Cell<bool> = Cell::new(false);
    /// true = collapsing hides the sidebar; false = it shrinks to icons.
    static COLLAPSE_HIDES: Cell<bool> = Cell::new(false);
    static ROOT: RefCell<Option<Revealer>> = RefCell::new(None);
}

pub fn set_collapsed(root: &Revealer, collapsed: bool) {
    COLLAPSED.set(collapsed);
    apply_collapse(root);
}

/// Changed in Settings: takes effect straight away.
pub fn set_collapse_hides(hides: bool) {
    COLLAPSE_HIDES.set(hides);
    ROOT.with(|r| {
        if let Some(root) = r.borrow().as_ref() {
            apply_collapse(root);
        }
    });
}

fn apply_collapse(root: &Revealer) {
    let (collapsed, hides) = (COLLAPSED.get(), COLLAPSE_HIDES.get());
    set_compact(root, collapsed && !hides);
    root.set_reveal_child(!(collapsed && hides));
}

/// Shrink the sidebar to a strip of icons, or restore it.
fn set_compact(root: &Revealer, compact: bool) {
    let Some(outer) = root.child() else { return };
    outer.set_width_request(if compact { RAIL_WIDTH } else { WIDTH });
    apply_compact(&outer, compact);

    // Folded sections can't be opened without their headers, so show them all.
    SECTIONS.with(|s| {
        for (body, chevron) in s.borrow().iter() {
            let open = chevron.icon_name().as_deref() == Some("pan-down-symbolic");
            body.set_reveal_child(compact || open);
        }
    });
}

fn apply_compact(w: &gtk::Widget, compact: bool) {
    if w.has_css_class("rail-hide") {
        w.set_visible(!compact);
        return;
    }
    if w.has_css_class("rail-only") {
        w.set_visible(compact);
        return;
    }
    if let Some(scroller) = w.downcast_ref::<ScrolledWindow>() {
        scroller.set_min_content_width(if compact { RAIL_WIDTH } else { WIDTH });
    }
    if let Some(row) = w.downcast_ref::<ListBoxRow>() {
        if let Some(page) = find(row.widget_name().as_str()) {
            // The title becomes a tooltip, and sub pages lose their indent.
            row.set_tooltip_text(compact.then(|| page.title.trim()));
            if page.parent.is_some() {
                row.set_margin_start(if compact { 0 } else { 20 });
            }
        }
        if let Some(content) = row.child() {
            content.set_halign(if compact { Align::Center } else { Align::Fill });
        }
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        apply_compact(&x, compact);
        c = x.next_sibling();
    }
}

// ---------- the sidebar ----------

pub fn build(stack: &Stack, state: &Shared) -> Revealer {
    let title = Label::builder()
        .label("Duck Finance ") /*Management*/
        .halign(Align::Start)
        .xalign(0.0)
        .wrap(false)
        .max_width_chars(12)
        .margin_top(14)
        .margin_bottom(10)
        .margin_start(12)
        .css_classes(["app-title", "rail-hide"])
        .build();

    let column = GtkBox::new(Orientation::Vertical, 0);
    column.append(&title);

    // One list per category.
    let lists: Vec<(Group, ListBox)> = Group::ALL.iter().map(|g| (*g, new_list())).collect();
    let ctx = Rc::new(Ctx {
        stack: stack.clone(),
        state: state.clone(),
        lists,
    });

    // Each category: a header, and its list. More is pinned below the
    // scrolling area, always open, and has no "+".
    // app-title
    let mut footer: Option<(GtkBox, Revealer)> = None;
    let mut first = true;
    for (group, list) in &ctx.lists {
        let group = *group;
        let body = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .reveal_child(true)
            .child(list)
            .build();
        let on_add = {
            let ctx = ctx.clone();
            move |b: &Button| {
                let ctx = ctx.clone();
                ask_new_page(b, &format!("New page in {}", group.title()), move |t, u| {
                    add_custom(&ctx, group, None, t, u)
                });
            }
        };
        let fixed = group == Group::Footer;
        let header = section_header(group.title(), &body, !fixed, !fixed, on_add);

        if fixed {
            footer = Some((header, body));
            continue;
        }
        if !first {
            column.append(&divider());
        }
        first = false;
        column.append(&header);
        column.append(&body);
    }

    // Selecting a row: open its page and clear selection in the other lists.
    let boxes = ctx.boxes();
    for list in &boxes {
        list.connect_row_selected({
            let (stack, boxes) = (stack.clone(), boxes.clone());
            move |this, row| {
                let Some(row) = row else { return };
                for other in boxes.iter().filter(|l| *l != this) {
                    other.unselect_all();
                }
                stack.set_visible_child_name(&row.widget_name());
            }
        });
        // Clicking a parent toggles its sub pages.
        // Icon-only sidebar: list them by name in a menu beside the icon.
        let stack = stack.clone();
        list.connect_row_activated(move |list, row| {
            let id = row.widget_name();
            if COLLAPSED.get() && !COLLAPSE_HIDES.get() {
                show_children_menu(row, id.as_str(), &stack);
            } else {
                toggle_children(list, id.as_str(), None);
            }
        });
    }

    // Page changed from elsewhere (menu, search, restored state): follow it.
    stack.connect_visible_child_name_notify({
        let boxes = boxes.clone();
        move |stack| {
            if let Some(name) = stack.visible_child_name() {
                select_by_name(&boxes, &name);
            }
        }
    });

    // Fill the lists (also selects the page that is showing).
    rebuild(&ctx);

    let outer = GtkBox::new(Orientation::Vertical, 0);
    outer.add_css_class("sidebar-col");
    outer.set_width_request(WIDTH);
    outer.set_hexpand(false); // the sidebar keeps its own width

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vexpand(true)
        .propagate_natural_width(false)
        .min_content_width(WIDTH)
        .child(&column)
        .build();

    outer.append(&scroller);
    if let Some((header, body)) = footer {
        outer.append(&divider());
        outer.append(&header);
        outer.append(&body);
    }

    let root = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideRight)
        .transition_duration(250)
        .reveal_child(true)
        .hexpand(false)
        .child(&outer)
        .build();
    COLLAPSE_HIDES.set(state.borrow().collapse_hides);
    ROOT.with(|r| *r.borrow_mut() = Some(root.clone()));
    root
}

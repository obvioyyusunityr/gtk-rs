//! Native messages / chat page using the same TCP protocol as chat-app2.
//!
//! Protocol:
//! - Length-prefixed JSON: 10-digit decimal length + JSON payload
//! - Payload: { first_connect, username, message, is_emoji }

use gtk::prelude::*;
use gtk::{
    Align, Box as GtkBox, Button, Entry, Label, ListBox, ListBoxRow, Orientation, PolicyType,
    ScrolledWindow, ToggleButton,
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use gtk::glib;

#[derive(Debug, Serialize, Deserialize, Clone)]
struct Message {
    first_connect: bool,
    username: String,
    message: String,
    is_emoji: bool,
}

struct ChatState {
    stream: Option<TcpStream>,
    username: String,
}

/// Events the network thread can send to the UI.
enum NetEvent {
    Status(String),
    Connected,
    Incoming(Message),
    Error(String),
}

/// Build the Inbox / Messages page (native GTK, chat-app protocol).
pub fn build() -> gtk::Widget {
    let root = GtkBox::new(Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.add_css_class("messages-page");

    // --- Connect screen ---
    let connect_screen = GtkBox::new(Orientation::Vertical, 16);
    connect_screen.set_valign(Align::Center);
    connect_screen.set_halign(Align::Center);
    connect_screen.set_margin_start(40);
    connect_screen.set_margin_end(40);
    connect_screen.set_margin_top(40);
    connect_screen.set_margin_bottom(40);
    connect_screen.set_hexpand(true);
    connect_screen.set_vexpand(true);

    let title = Label::new(Some("Messages"));
    title.add_css_class("title-1");
    connect_screen.append(&title);

    let mode_box = GtkBox::new(Orientation::Horizontal, 8);
    mode_box.set_halign(Align::Center);
    let server_btn = ToggleButton::builder()
        .label("Host (server)")
        .active(true)
        .build();
    let client_btn = ToggleButton::builder().label("Join (client)").build();
    server_btn.set_group(Some(&client_btn));
    mode_box.append(&server_btn);
    mode_box.append(&client_btn);
    connect_screen.append(&mode_box);

    let host_entry = Entry::builder()
        .placeholder_text("Host:port  e.g. 127.0.0.1:54321")
        .sensitive(false)
        .width_request(280)
        .build();
    connect_screen.append(&host_entry);

    let user_entry = Entry::builder()
        .placeholder_text("Your username")
        .width_request(280)
        .build();
    connect_screen.append(&user_entry);

    let status = Label::new(Some("Choose host or join, then connect."));
    status.add_css_class("dim-label");
    connect_screen.append(&status);

    let connect_btn = Button::with_label("Connect");
    connect_btn.add_css_class("suggested-action");
    connect_btn.set_halign(Align::Center);
    connect_screen.append(&connect_btn);

    // --- Chat screen (hidden until connected) ---
    let chat_screen = GtkBox::new(Orientation::Vertical, 0);
    chat_screen.set_hexpand(true);
    chat_screen.set_vexpand(true);
    chat_screen.set_visible(false);

    let peer_label = Label::new(Some("Not connected"));
    peer_label.set_margin_top(12);
    peer_label.set_margin_bottom(8);
    peer_label.set_margin_start(16);
    peer_label.set_margin_end(16);
    peer_label.set_halign(Align::Start);
    peer_label.add_css_class("heading");
    chat_screen.append(&peer_label);

    let list = ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["messages-list"])
        .build();
    let scroller = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(PolicyType::Never)
        .child(&list)
        .build();
    chat_screen.append(&scroller);

    let input_row = GtkBox::new(Orientation::Horizontal, 8);
    input_row.set_margin_start(12);
    input_row.set_margin_end(12);
    input_row.set_margin_top(8);
    input_row.set_margin_bottom(12);

    let msg_entry = Entry::builder()
        .placeholder_text("Message…")
        .hexpand(true)
        .build();
    let send_btn = Button::from_icon_name("mail-send-symbolic");
    send_btn.add_css_class("suggested-action");
    send_btn.set_tooltip_text(Some("Send"));

    input_row.append(&msg_entry);
    input_row.append(&send_btn);
    const EMOJIS: &[&str] = &[
        "😀", "😁", "😂", "😃", "😄", "😈", "😉", "😊", "😍", "😎", "✋", "🤚", "👊",
    ];
    let emoji_row = GtkBox::new(Orientation::Horizontal, 4);
    emoji_row.add_css_class("emoji-bar");
    // each emoji is a Button; click inserts at the entry cursor
    chat_screen.append(&emoji_row);
    chat_screen.append(&input_row);

    root.append(&connect_screen);
    root.append(&chat_screen);

    let state = Arc::new(Mutex::new(ChatState {
        stream: None,
        username: String::new(),
    }));

    // Mode toggle: host field only when joining
    {
        let host_entry = host_entry.clone();
        server_btn.connect_toggled(move |b| {
            host_entry.set_sensitive(!b.is_active());
        });
    }

    let append_bubble = {
        let list = list.clone();
        let scroller = scroller.clone();
        move |text: &str, outgoing: bool, is_emoji: bool| {
            let row = ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);

            let bubble = Label::new(Some(text));
            bubble.set_wrap(true);
            bubble.set_xalign(if outgoing { 1.0 } else { 0.0 });
            bubble.set_margin_top(4);
            bubble.set_margin_bottom(4);
            bubble.set_margin_start(12);
            bubble.set_margin_end(12);
            if is_emoji {
                bubble.add_css_class("title-2");
            } else if outgoing {
                bubble.add_css_class("outgoing-bubble");
            } else {
                bubble.add_css_class("incoming-bubble");
            }
            row.set_child(Some(&bubble));
            list.append(&row);

            let adj = scroller.vadjustment();
            glib::idle_add_local_once(move || {
                adj.set_value(adj.upper());
            });
        }
    };

    // Single channel for all network → UI events
    let (tx, rx) = async_channel::unbounded::<NetEvent>();

    // UI event loop
    {
        let status = status.clone();
        let connect_screen = connect_screen.clone();
        let chat_screen = chat_screen.clone();
        let peer_label = peer_label.clone();
        let append_bubble = append_bubble.clone();
        glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    NetEvent::Status(s) => status.set_text(&s),
                    NetEvent::Error(s) => status.set_text(&s),
                    NetEvent::Connected => {
                        connect_screen.set_visible(false);
                        chat_screen.set_visible(true);
                        peer_label.set_text("Connected");
                    }
                    NetEvent::Incoming(msg) => {
                        if msg.first_connect {
                            peer_label.set_text(&format!("Chat with {}", msg.username));
                        }
                        if !msg.message.is_empty() {
                            append_bubble(&msg.message, false, msg.is_emoji);
                        }
                    }
                }
            }
        });
    }

    // Connect button
    {
        let state = state.clone();
        let host_entry = host_entry.clone();
        let user_entry = user_entry.clone();
        let server_btn = server_btn.clone();
        let status = status.clone();
        let tx = tx.clone();

        connect_btn.connect_clicked(move |_| {
            let username = user_entry.text().trim().to_string();
            if username.is_empty() {
                status.set_text("Enter a username.");
                return;
            }

            let is_server = server_btn.is_active();
            let host = host_entry.text().trim().to_string();

            let _ = tx.send_blocking(NetEvent::Status(if is_server {
                "Waiting for peer…".into()
            } else {
                "Connecting…".into()
            }));

            let state = state.clone();
            let tx = tx.clone();

            thread::spawn(move || {
                let result: Result<TcpStream, String> = if is_server {
                    match TcpListener::bind("127.0.0.1:0") {
                        Ok(listener) => {
                            let addr = listener
                                .local_addr()
                                .map(|a| a.to_string())
                                .unwrap_or_default();
                            let _ = tx.send_blocking(NetEvent::Status(format!(
                                "Listening on {addr} — waiting for peer…"
                            )));
                            match listener.accept() {
                                Ok((stream, _)) => Ok(stream),
                                Err(e) => Err(format!("Accept failed: {e}")),
                            }
                        }
                        Err(e) => Err(format!("Bind failed: {e}")),
                    }
                } else if host.is_empty() {
                    Err("Enter host:port".into())
                } else {
                    TcpStream::connect(&host).map_err(|e| format!("Connect failed: {e}"))
                };

                match result {
                    Ok(mut stream) => {
                        let greeting = Message {
                            first_connect: true,
                            username: username.clone(),
                            message: format!("{username} connected"),
                            is_emoji: false,
                        };
                        if let Ok(payload) = serde_json::to_string(&greeting) {
                            let _ = stream
                                .write_all(format!("{:010}{}", payload.len(), payload).as_bytes());
                        }

                        if let Ok(reader) = stream.try_clone() {
                            let tx = tx.clone();
                            thread::spawn(move || read_loop(reader, tx));
                        }

                        {
                            let mut st = state.lock().unwrap();
                            st.stream = Some(stream);
                            st.username = username;
                        }

                        let _ = tx.send_blocking(NetEvent::Connected);
                    }
                    Err(e) => {
                        let _ = tx.send_blocking(NetEvent::Error(e));
                    }
                }
            });
        });
    }

    // Send
    {
        let state = state.clone();
        let msg_entry = msg_entry.clone();
        let append_bubble = append_bubble.clone();

        let do_send = {
            let state = state.clone();
            let msg_entry = msg_entry.clone();
            let append_bubble = append_bubble.clone();
            move || {
                let text = msg_entry.text().trim().to_string();
                if text.is_empty() {
                    return;
                }
                msg_entry.set_text("");
                append_bubble(&text, true, false);

                let mut st = state.lock().unwrap();
                let username = st.username.clone();
                if let Some(ref mut stream) = st.stream {
                    let msg = Message {
                        first_connect: false,
                        username,
                        message: text,
                        is_emoji: false,
                    };
                    if let Ok(payload) = serde_json::to_string(&msg) {
                        let _ = stream
                            .write_all(format!("{:010}{}", payload.len(), payload).as_bytes());
                    }
                }
            }
        };

        send_btn.connect_clicked({
            let do_send = do_send.clone();
            move |_| do_send()
        });
        msg_entry.connect_activate(move |_| do_send());
    }

    root.upcast()
}

fn read_loop(mut stream: TcpStream, tx: async_channel::Sender<NetEvent>) {
    loop {
        let mut len_buf = [0u8; 10];
        if stream.read_exact(&mut len_buf).is_err() {
            break;
        }
        let len_str = match std::str::from_utf8(&len_buf) {
            Ok(s) => s.trim(),
            Err(_) => break,
        };
        let size: usize = match len_str.parse() {
            Ok(n) => n,
            Err(_) => break,
        };
        let mut body = vec![0u8; size];
        if stream.read_exact(&mut body).is_err() {
            break;
        }
        if let Ok(s) = String::from_utf8(body) {
            if let Ok(msg) = serde_json::from_str::<Message>(s.trim()) {
                if tx.send_blocking(NetEvent::Incoming(msg)).is_err() {
                    break;
                }
            }
        }
    }
}

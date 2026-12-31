//src/ui/chat.rs
//! The chat app as a page. The UI is `assets/chat.html` (the Tauri app's page);
//! this file replaces Tauri's backend: JS `invoke(...)` arrives here through a
//! WebKit script-message handler, and incoming messages go back by evaluating JS.
//!
//! Wire format is the same as the Tauri app: 10 digits of payload length, then JSON.
//Event

use async_channel::Sender;
use gtk::prelude::*;
use gtk::{gio, glib};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use webkit6::prelude::*;
use webkit6::WebView;

use crate::web::webview;

const HTML: &str = include_str!("../../assets/chat.html");
// The sidebar page id for chat. used by pages.rs and the unread badge.
pub const PAGE_ID: &str = "chat";

/// Largest frame we accept (images are scaled in the page, so this is generous).
const MAX_FRAME: usize = 8 * 1024 * 1024;

/// Largest image file we will read when the user pastes a copied file.
const MAX_FILE: u64 = 15 * 1024 * 1024;

/// Stands in for `window.__TAURI__` so the page runs unchanged.
const SHIM: &str = r#"
(function () {
  const listeners = {};
  window.__TAURI__ = {
    core: {
      invoke: function (cmd, args) {
        window.webkit.messageHandlers.chat.postMessage(JSON.stringify({ cmd: cmd, args: args || {} }));
        return Promise.resolve();
      }
    },
    event: {
      listen: function (name, cb) {
        (listeners[name] = listeners[name] || []).push(cb);
        return Promise.resolve(function () {});
      }
    }
  };
  window.__chat_emit = function (name, payload) {
    (listeners[name] || []).forEach(function (cb) { cb({ event: name, payload: payload }); });
  };
})();
"#;

// ---------- data ----------

#[derive(Serialize, Deserialize)]
struct Message {
    first_connect: bool,
    username: String,
    message: String,
    is_emoji: bool,
    /// A `data:image/...;base64,...` URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

/// Commands the page sends (the same three as the Tauri app).
#[derive(Deserialize)]
struct Call {
    cmd: String,
    #[serde(default)]
    args: Args,
}

#[derive(Deserialize, Default)]
struct Args {
    host: Option<String>,
    username: Option<String>,
    message: Option<String>,
    is_emoji: Option<bool>,
    image: Option<String>,
    path: Option<String>,
}

/// Worker threads -> UI thread. The `u64` is the session number: events from an
/// older session (after the page was reloaded and joined again) are ignored.
enum Event {
    Notice(u64, String),
    Connected(u64, TcpStream),
    Incoming(u64, String),
    Closed(u64),
    /// An image file read for the page: the JSON `{"image": "data:..."}`, or an error notice.
    LocalImage(String),
    Status(String),
}

#[derive(Default)]
struct Session {
    stream: Option<TcpStream>,
    username: String,
}

// ---------- the page ----------

pub fn build() -> WebView {
    let webview = webview::bare();

    // Right-click keeps Copy, Paste and the rest, but without "Insert Emoji".
    // Emojis come from the bar in the chat page.
    webview.connect_context_menu(|_, menu, _| {
        for item in menu.items() {
            if item.stock_action() == webkit6::ContextMenuAction::InsertEmoji {
                menu.remove(&item);
            }
        }
        false // false = still show the menu
    });

    let (tx, rx) = async_channel::unbounded::<Event>();
    let current = Arc::new(AtomicU64::new(0));
    let session = Rc::new(RefCell::new(Session::default()));

    // JS -> Rust
    if let Some(ucm) = webview.user_content_manager() {
        ucm.register_script_message_handler("chat", None);
        ucm.connect_script_message_received(Some("chat"), {
            let (tx, current, session) = (tx.clone(), current.clone(), session.clone());
            move |_, value| {
                let Ok(call) = serde_json::from_str::<Call>(&value.to_str()) else {
                    return;
                };
                handle(call, &tx, &current, &session);
            }
        });
    }

    // Rust -> JS (runs on the GTK main thread)
    // Rust -> JS (runs on the GTK main thread)
    glib::spawn_future_local({
        let weak = webview.downgrade();
        let (current, session) = (current.clone(), session.clone());
        async move {
            while let Ok(ev) = rx.recv().await {
                let Some(wv) = weak.upgrade() else { break };
                let now = current.load(Ordering::SeqCst);
                match ev {
                    Event::LocalImage(data_url) => emit(&wv, "local_image", &data_url),
                    Event::Status(text) => emit(&wv, "message", &notice(&text)),
                    Event::Notice(g, text) if g == now => emit(&wv, "message", &notice(&text)),
                    Event::Connected(g, stream) if g == now => {
                        session.borrow_mut().stream = Some(stream);
                    }
                    Event::Incoming(g, json) if g == now => {
                        // Unread when the page is hidden, or this window isn't in front.
                        let in_front = wv.is_mapped()
                            && wv
                                .root()
                                .and_then(|r| r.downcast::<gtk::Window>().ok())
                                .map_or(true, |w| w.is_active());
                        if !in_front {
                            if let Ok(m) = serde_json::from_str::<Message>(&json) {
                                if !m.first_connect {
                                    crate::state::badges::add(PAGE_ID, 1);
                                }
                            }
                        }
                        emit(&wv, "message", &json);
                    }
                    Event::Closed(g) if g == now => {
                        session.borrow_mut().stream = None;
                        emit(&wv, "message", &notice("Connection closed"));
                    }
                    _ => {} // stale session
                }
            }
        }
    });

    // Load the page the first time it is shown, like the other pages do.
    let loaded = Cell::new(false);
    webview.connect_map(move |wv| {
        crate::state::badges::set(PAGE_ID, 0); // opening the page clears the count
        if !loaded.replace(true) {
            let html = HTML.replacen("<head>", &format!("<head><script>{SHIM}</script>"), 1);
            wv.load_html(&html, None);
        }
    });

    webview
}
fn handle(
    call: Call,
    tx: &Sender<Event>,
    current: &Arc<AtomicU64>,
    session: &Rc<RefCell<Session>>,
) {
    match call.cmd.as_str() {
        "server_listen" | "client_connect" => {
            let name = clean_name(call.args.username);
            // A new join replaces any older connection (for example after Ctrl+R).
            let gen = {
                let mut s = session.borrow_mut();
                if let Some(old) = s.stream.take() {
                    let _ = old.shutdown(Shutdown::Both);
                }
                s.username = name.clone();
                current.fetch_add(1, Ordering::SeqCst) + 1
            };
            if call.cmd == "server_listen" {
                spawn_server(tx.clone(), current.clone(), gen, name);
            } else {
                let host = call.args.host.unwrap_or_default().trim().to_string();
                spawn_client(tx.clone(), gen, host, name);
            }
        }
        "read_image" => {
            if let Some(path) = call.args.path {
                spawn_read_image(tx.clone(), path);
            }
        }
        "notify" => {
            if let Some(text) = call.args.message {
                crate::ui::notifications::notify(&text);
            }
        }
        "send" => {
            let s = session.borrow();
            let Some(stream) = s.stream.as_ref() else {
                let _ = tx.try_send(Event::Status("Not connected yet, nothing was sent.".into()));
                return;
            };
            let msg = Message {
                first_connect: false,
                username: s.username.clone(),
                message: call.args.message.unwrap_or_default(),
                is_emoji: call.args.is_emoji.unwrap_or(false),
                image: valid_image(call.args.image),
            };
            if msg.message.is_empty() && msg.image.is_none() {
                return;
            }
            if write_frame(stream, &msg).is_err() {
                let _ = tx.try_send(Event::Closed(current.load(Ordering::SeqCst)));
            }
        }
        _ => {}
    }
}

// ---------- networking (worker threads) ----------

fn spawn_server(tx: Sender<Event>, current: Arc<AtomicU64>, gen: u64, name: String) {
    thread::spawn(move || {
        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => {
                let _ = tx.send_blocking(Event::Notice(gen, format!("Could not listen: {e}")));
                return;
            }
        };
        if let Ok(addr) = listener.local_addr() {
            let _ = tx.send_blocking(Event::Notice(
                gen,
                format!("Listening on {addr}. Give this address to the other person."),
            ));
        }
        let _ = listener.set_nonblocking(true);

        // Poll so a newer join can cancel this wait.
        let stream = loop {
            if current.load(Ordering::SeqCst) != gen {
                return;
            }
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    let _ = tx.send_blocking(Event::Notice(gen, format!("Accept failed: {e}")));
                    return;
                }
            }
        };
        run_session(stream, &name, &tx, gen);
    });
}

fn spawn_client(tx: Sender<Event>, gen: u64, host: String, name: String) {
    thread::spawn(move || match TcpStream::connect(&host) {
        Ok(stream) => run_session(stream, &name, &tx, gen),
        Err(e) => {
            let _ = tx.send_blocking(Event::Notice(
                gen,
                format!("Could not connect to {host}: {e}"),
            ));
        }
    });
}

/// Say hello, hand the writing half to the UI thread, then read until the peer leaves.
fn run_session(stream: TcpStream, name: &str, tx: &Sender<Event>, gen: u64) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);

    let hello = Message {
        first_connect: true,
        username: name.to_string(),
        message: format!("{name} connected"),
        is_emoji: false,
        image: None,
    };
    let writer = match write_frame(&stream, &hello).and_then(|_| stream.try_clone()) {
        Ok(w) => w,
        Err(_) => {
            let _ = tx.send_blocking(Event::Closed(gen));
            return;
        }
    };
    if tx.send_blocking(Event::Connected(gen, writer)).is_err() {
        return;
    }
    read_loop(stream, tx, gen);
}

fn read_loop(mut stream: TcpStream, tx: &Sender<Event>, gen: u64) {
    loop {
        let mut head = [0u8; 10];
        if stream.read_exact(&mut head).is_err() {
            break;
        }
        let Some(len) = std::str::from_utf8(&head)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        else {
            break; // not our protocol
        };
        if len > MAX_FRAME {
            break;
        }
        let mut body = vec![0u8; len];
        if stream.read_exact(&mut body).is_err() {
            break;
        }
        let Ok(text) = String::from_utf8(body) else {
            continue;
        };
        // Only forward well-formed messages, with a safe image field.
        let Ok(mut msg) = serde_json::from_str::<Message>(&text) else {
            continue;
        };
        msg.image = valid_image(msg.image);
        let Ok(clean) = serde_json::to_string(&msg) else {
            continue;
        };
        if tx.send_blocking(Event::Incoming(gen, clean)).is_err() {
            return;
        }
    }
    let _ = tx.send_blocking(Event::Closed(gen));
}

fn write_frame(stream: &TcpStream, msg: &Message) -> io::Result<()> {
    let payload = serde_json::to_string(msg).map_err(io::Error::other)?;
    let mut w = stream; // `&TcpStream` implements Write
    w.write_all(format!("{:010}{}", payload.len(), payload).as_bytes())
}

// ---------- pasted image files ----------

/// Read an image the user copied in the file manager (pasted as its path)
/// and give it to the page as a data URL. The page scales it before sending.
fn spawn_read_image(tx: Sender<Event>, path: String) {
    thread::spawn(move || {
        let event = match read_image(&path) {
            Ok(data_url) => Event::LocalImage(data_url),
            Err(why) => Event::Status(format!("Could not paste image: {why}")),
        };
        let _ = tx.send_blocking(event);
    });
}

fn read_image(path: &str) -> Result<String, String> {
    // The clipboard gives either a plain path or a file:// URI.
    let path = if path.starts_with("file://") {
        gio::File::for_uri(path).path().ok_or("bad file address")?
    } else {
        std::path::PathBuf::from(path)
    };

    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a file".into());
    }
    if meta.len() > MAX_FILE {
        return Err("file is larger than 15 MB".into());
    }

    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    // Decide the type from the file's contents, not its name.
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return Err("not a PNG, JPEG, GIF or WebP image".into());
    };

    Ok(format!(
        "data:{mime};base64,{}",
        glib::base64_encode(&bytes)
    ))
}

// ---------- helpers ----------

fn clean_name(name: Option<String>) -> String {
    let n: String = name.unwrap_or_default().trim().chars().take(32).collect();
    if n.is_empty() {
        "Anonymous".into()
    } else {
        n
    }
}

/// Only accept real image data URLs.
fn valid_image(image: Option<String>) -> Option<String> {
    const OK: [&str; 4] = [
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/gif;base64,",
        "data:image/webp;base64,",
    ];
    image.filter(|s| OK.iter().any(|p| s.starts_with(p)))
}

/// A status line shown in the chat as an incoming message.
fn notice(text: &str) -> String {
    serde_json::to_string(&Message {
        first_connect: false,
        username: String::new(),
        message: text.to_string(),
        is_emoji: false,
        image: None,
    })
    .unwrap_or_default()
}

/// Deliver a string to the page's `listen(name, ...)` callbacks.
fn emit(wv: &WebView, name: &str, payload: &str) {
    let arg = serde_json::to_string(payload).unwrap_or_else(|_| "\"\"".into());
    let js = format!("window.__chat_emit && window.__chat_emit('{name}', {arg});");
    wv.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
}

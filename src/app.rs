//! The window: a web view with the page built in. It has no network and talks only to `handle`.
use crate::store::{Note, Store};
use serde_json::{json, Value};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

fn short(n: &Note) -> Value {
    json!({"id": n.id, "title": n.title, "project": n.project, "by": n.by, "summary": n.summary, "public": n.public, "own": n.own, "updated": n.updated})
}

pub fn handle(store: &Store, m: &Value) -> Value {
    let s = |k: &str| m[k].as_str().unwrap_or("");
    let id = m["id"].as_str().filter(|i| !i.is_empty());
    match s("do") {
        "list" => json!({"list": store.search(s("query")).iter().map(short).collect::<Vec<_>>()}),
        "read" => store.get(s("id")).map_or(json!({"error": "This note is gone."}), |n| {
            let mut v = short(&n);
            v["body"] = n.body.into();
            json!({"note": v})
        }),
        "save" => {
            // never write over a version the user has not seen
            if id.and_then(|i| store.get(i)).is_some_and(|n| m["seen"].as_u64().is_some_and(|seen| n.updated > seen)) {
                return json!({"error": "An agent changed this note since you opened it. Copy your text, then open the note again."});
            }
            match store.save(id, s("title"), s("project"), s("body"), "you", m["public"] == true) {
                Ok(id) => json!({"saved": id}),
                Err(e) => json!({"error": e}),
            }
        }
        "delete" => store.delete(s("id")).map_or_else(|e| json!({"error": e}), |_| json!({"deleted": s("id")})),
        _ => json!({"error": "unknown request"}),
    }
}

pub fn open(store: Store) {
    use muda::{accelerator::{Accelerator, Code, Modifiers}, Menu, MenuEvent, MenuItem, PredefinedMenuItem as Item, Submenu};
    let events = EventLoopBuilder::<Value>::with_user_event().build();
    let window = WindowBuilder::new().with_title("Corvus").with_inner_size(LogicalSize::new(1040.0, 680.0))
        .with_min_inner_size(LogicalSize::new(720.0, 420.0)).build(&events).expect("no window");
    // macOS sends copy, paste and quit through the menu; the only item of our own is quit, which asks about unsaved text first
    let quit = MenuItem::new("Quit Corvus", true, Some(Accelerator::new(Modifiers::META, Code::KeyQ)));
    let file = Submenu::with_items("Corvus", true, &[&Item::hide(None), &quit]).expect("menu");
    let edit = Submenu::with_items("Edit", true, &[&Item::undo(None), &Item::redo(None), &Item::separator(), &Item::cut(None),
        &Item::copy(None), &Item::paste(None), &Item::select_all(None)]).expect("menu");
    let menu = Menu::with_items(&[&file, &edit]).expect("menu");
    #[cfg(target_os = "macos")]
    menu.init_for_nsapp();
    let (proxy, asked) = (events.create_proxy(), events.create_proxy());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |_| { let _ = asked.send_event("close".into()); })));
    let view = WebViewBuilder::new()
        .with_html(include_str!("page.html"))
        .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:"))
        .with_ipc_handler(move |r| {
            if let Ok(m) = serde_json::from_str::<Value>(r.body()) {
                let _ = proxy.send_event(if m["do"] == "quit" { "quit".into() } else { handle(&store, &m) });
            }
        })
        .build(&window).expect("no web view");
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = &menu;
        match event {
            Event::UserEvent(v) if v == "quit" => *flow = ControlFlow::Exit,
            Event::UserEvent(v) if v == "close" => { let _ = view.evaluate_script("closing()"); }
            Event::UserEvent(v) => { let _ = view.evaluate_script(&format!("got({v})")); }
            Event::WindowEvent { event: WindowEvent::Focused(true), .. } => { let _ = view.evaluate_script("window.refresh && refresh()"); }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { let _ = view.evaluate_script("closing()"); }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_requests() {
        let root = std::env::temp_dir().join(format!("corvus-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let s = Store::open(root, false).unwrap();
        let save = |id: &str, body: &str, public: bool| handle(&s, &json!({"do": "save", "id": id, "title": "A note", "project": "p", "body": body, "public": public}));
        assert_eq!(save("", "one", false)["saved"], "a-note");
        assert!(save("", "two", false)["error"].is_string(), "a new note never replaces another");
        assert_eq!(save("a-note", "two", true)["saved"], "a-note");
        let note = handle(&s, &json!({"do": "read", "id": "a-note"}))["note"].clone();
        assert!(note["body"] == "two" && note["public"] == true && note["by"] == "you");
        let old = json!({"do": "save", "id": "a-note", "title": "A note", "body": "mine", "seen": 1});
        assert!(handle(&s, &old)["error"].is_string(), "someone else's newer text is not overwritten");
        save("a-note", "two", false);
        assert_eq!(handle(&s, &json!({"do": "list", "query": "two"}))["list"][0]["public"], false);
        assert_eq!(handle(&s, &json!({"do": "delete", "id": "a-note"}))["deleted"], "a-note");
        assert_eq!(handle(&s, &json!({"do": "list", "query": ""}))["list"], json!([]));
    }
}

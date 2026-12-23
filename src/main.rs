//! Corvus: one memory for every AI agent. `corvus` opens the app, `corvus mcp` serves an agent.
mod app;
mod mcp;
mod store;

use std::{io::Read, path::PathBuf};
use store::Store;

const HELP: &str = "corvus                          open the app
corvus mcp <agent> [--public]   serve one agent over stdio (--public: only notes you marked public)
corvus search <words>           find notes
corvus read <id>                print a note
corvus save <title> [project]   save a note, text from stdin
Notes: ~/.corvus/notes (set CORVUS_HOME to move). Extra read-only folders: ~/.corvus/sources.txt, one name=/folder or name=/folder/*/FILE.md per line.";

/// The name of the agent. None for anything but one name and --public: a mistyped --public must not open everything.
fn agent(rest: &[String]) -> Option<&str> {
    let mut names = rest.iter().map(String::as_str).filter(|a| *a != "--public");
    let name = names.next().unwrap_or("agent");
    (names.next().is_none() && name.starts_with(char::is_alphanumeric)).then_some(name)
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let public = args.iter().any(|a| a == "--public");
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let root = std::env::var_os("CORVUS_HOME").map_or_else(|| PathBuf::from(home).join(".corvus"), PathBuf::from);
    let store = Store::open(root, public).map_err(|e| e.to_string())?;
    let arg = |n: usize| args.get(n).map(String::as_str).filter(|a| !a.starts_with("--"));
    match arg(0) {
        None if args.is_empty() => app::open(store),
        Some("mcp") => return mcp::serve(&store, agent(&args[1..]).ok_or(HELP)?).map_err(|e| e.to_string()),
        Some("search") => store.search(&args[1..].join(" ")).iter().take(20).for_each(|n| println!("{} | {}", n.id, n.summary)),
        Some("read") => println!("{}", store.get(arg(1).unwrap_or("")).ok_or("no such note")?.body),
        Some("save") => {
            let title = arg(1).ok_or(HELP)?;
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
            println!("{}", store.save(None, title, arg(2).unwrap_or(""), &text, "terminal", public)?);
        }
        _ => println!("{HELP}"),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("corvus: {e}");
        std::process::exit(1);
    }
}

#[test]
fn a_mistyped_public_starts_nothing() {
    let name = |words: &str| agent(&words.split(' ').map(str::to_string).collect::<Vec<_>>()).map(str::to_string);
    assert_eq!(name("claude --public"), name("--public claude"));
    assert_eq!(name("claude").as_deref(), Some("claude"));
    assert_eq!(name("--public").as_deref(), Some("agent"));
    for wrong in ["claude --pubic", "claude -public", "\u{2014}public", "claude public"] {
        assert_eq!(name(wrong), None, "{wrong}");
    }
}

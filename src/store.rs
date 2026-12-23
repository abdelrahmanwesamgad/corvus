//! Notes are plain Markdown files, one per note. Corvus writes only its own folder; other folders
//! (such as Claude's memory) are listed in `sources.txt` and are read only.
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Default)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub project: String,
    pub by: String,
    pub summary: String,
    pub body: String,
    pub public: bool,
    pub own: bool,
    pub updated: u64,
    path: PathBuf,
}

/// More is a log or a report, not a note.
const LARGEST: usize = 256_000;

pub struct Store {
    pub root: PathBuf,
    /// Sees and writes only notes marked public.
    pub public_only: bool,
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn words(query: &str) -> Vec<String> {
    query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn slug(title: &str) -> String {
    let words: String = title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    words.split_whitespace().collect::<Vec<_>>().join("-").chars().take(60).collect::<String>().trim_end_matches('-').into()
}

/// Catches keys pasted by mistake. It is a net, not a guarantee.
pub fn looks_secret(text: &str) -> bool {
    let long = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).count() >= 16;
    let prefixed = ["sk-", "ghp_", "gho_", "github_pat_", "xoxb-", "xoxp-", "AKIA", "AIza", "glpat-"];
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY") {
        return true;
    }
    if text.split(|c: char| c.is_whitespace() || "\"'`=:,()".contains(c)).any(|w| prefixed.iter().any(|p| w.starts_with(p) && long(w))) {
        return true;
    }
    text.lines().any(|line| {
        let low = line.to_lowercase();
        ["password", "passwd", "api_key", "api key", "secret", "token"].iter().any(|k| {
            low.find(k).is_some_and(|at| {
                let rest = low[at + k.len()..].trim_start();
                rest.strip_prefix([':', '=']).is_some_and(|v| {
                    let v = v.trim().trim_matches(['"', '\'', '`']);
                    v.len() >= 6 && !v.contains(' ') && v.chars().any(|c| c.is_ascii_digit())
                })
            })
        })
    })
}

fn parse(path: &Path, text: &str) -> Note {
    let mut note = Note { path: path.into(), ..Default::default() };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let text = text.replace("\r\n", "\n");
    let (head, body) = text.strip_prefix("---\n").and_then(|t| t.split_once("\n---")).unwrap_or(("", &text));
    for line in head.lines() {
        let Some((key, value)) = line.trim().split_once(':') else { continue };
        let value = value.trim();
        let value: String = serde_json::from_str(value).unwrap_or_else(|_| value.into()); // "quoted" YAML text
        match key {
            "title" | "name" => note.title = value,
            "description" => note.summary = value,
            "project" => note.project = value,
            "by" => note.by = value,
            "public" => note.public = value == "true",
            "type" if note.project.is_empty() => note.project = value,
            _ => {}
        }
    }
    note.body = body.trim().to_string();
    if note.title.is_empty() {
        note.title = stem;
    }
    if note.summary.is_empty() {
        note.summary = one_line(&note.body).chars().take(140).collect();
    }
    note.updated = fs::metadata(path).and_then(|m| m.modified()).ok().map_or(0, seconds);
    note
}

fn seconds(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Store {
    pub fn open(root: PathBuf, public_only: bool) -> io::Result<Store> {
        use std::os::unix::fs::PermissionsExt;
        for dir in ["notes", "history"] {
            fs::create_dir_all(root.join(dir))?;
        }
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
        Ok(Store { root, public_only })
    }

    /// `dir` is a folder of notes, or `/folder/*/FILE.md`: that file from every folder below, named after its folder.
    fn read_dir(&self, dir: &str, prefix: &str, own: bool, out: &mut Vec<Note>) {
        let (dir, file) = dir.split_once("/*/").map_or((dir, None), |(d, f)| (d, Some(f)));
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = file.map_or_else(|| entry.path(), |f| entry.path().join(f));
            if path.extension().is_none_or(|e| e != "md") || path.file_name().is_some_and(|n| n == "MEMORY.md") {
                continue;
            }
            if fs::metadata(&path).is_ok_and(|m| m.len() > LARGEST as u64) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let mut note = parse(&path, &text);
            let name = if file.is_some() { entry.file_name() } else { path.file_stem().unwrap_or_default().into() };
            note.id = format!("{prefix}{}", name.to_string_lossy());
            if file.is_some() {
                (note.title, note.project) = (format!("{} {}", name.to_string_lossy(), note.title), name.to_string_lossy().into());
            }
            note.own = own;
            if !own {
                note.public = false; // other folders never opted in to sharing
                note.by = prefix.trim_end_matches('/').into();
            }
            if note.public || !self.public_only {
                out.push(note);
            }
        }
    }

    /// Every note this reader may see, newest first.
    pub fn all(&self) -> Vec<Note> {
        let mut out = vec![];
        self.read_dir(&self.root.join("notes").to_string_lossy(), "", true, &mut out);
        // each line: name=/folder or name=/folder/*/FILE.md
        for line in fs::read_to_string(self.root.join("sources.txt")).unwrap_or_default().lines() {
            if let Some((name, dir)) = line.split_once('=') {
                self.read_dir(dir.trim(), &format!("{}/", name.trim()), false, &mut out);
            }
        }
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.id.cmp(&b.id)));
        out
    }

    /// Ids are matched against the list, never joined to a path.
    pub fn get(&self, id: &str) -> Option<Note> {
        self.all().into_iter().find(|n| n.id == id)
    }

    /// Notes with the most of the query's words first; an empty query gives the newest.
    pub fn search(&self, query: &str) -> Vec<Note> {
        let words = words(query);
        let mut hits: Vec<(usize, usize, Note)> = self.all().into_iter().filter_map(|n| {
            let (title, about, body) = (format!("{} {}", n.id, n.title).to_lowercase(), format!("{} {} {}", n.project, n.by, n.summary).to_lowercase(), n.body.to_lowercase());
            let (mut found, mut score) = (0, 0);
            for w in &words {
                let s = 5 * title.contains(w) as usize + 3 * about.contains(w) as usize + body.matches(w).count().min(3);
                found += (s > 0) as usize;
                score += s;
            }
            (found > 0 || words.is_empty()).then_some((found, score, n))
        }).collect();
        hits.sort_by_key(|h| std::cmp::Reverse((h.0, h.1))); // stable, so ties stay newest first
        hits.into_iter().map(|h| h.2).collect()
    }

    /// One writer at a time across all agents' processes, until the file is dropped.
    fn lock(&self) -> io::Result<fs::File> {
        let file = fs::File::create(self.root.join(".lock"))?;
        file.lock()?;
        Ok(file)
    }

    /// Same id = new version; the old one is kept in history. Without an id the title must be new.
    pub fn save(&self, id: Option<&str>, title: &str, project: &str, body: &str, by: &str, public: bool) -> Result<String, String> {
        let title = one_line(title);
        let new = id.is_none();
        let id = id.map_or_else(|| slug(&title), str::to_string);
        if looks_secret(body) || looks_secret(&title) || looks_secret(project) {
            return Err("this looks like it holds a password or key; save where it is kept instead".into());
        }
        let public = public || self.public_only;
        let text = format!("---\ntitle: {title}\nproject: {}\nby: {}\npublic: {public}\n---\n\n{}\n", one_line(project), one_line(by), body.trim());
        if text.len() > LARGEST {
            return Err("too long for a note; save it in parts, or save where the file is".into());
        }
        let _lock = self.lock().map_err(|e| e.to_string())?;
        let old = Store { root: self.root.clone(), public_only: false }.get(&id);
        // a file someone made by hand may have a name of any kind
        if body.trim().is_empty() || old.is_none() && (id.is_empty() || id != slug(&id)) {
            return Err("a note needs a title with letters or numbers, and some text".into());
        }
        match old {
            Some(old) if !old.own => return Err("this note belongs to another folder and is read only here".into()),
            Some(old) if self.public_only && !old.public => return Err("that title is taken, pick another".into()),
            Some(_) if new => return Err("a note with this title exists; read it and pass its id to replace it, or pick another title".into()),
            Some(old) => self.keep_old(&old).map_err(|e| e.to_string())?,
            None if self.root.join(format!("notes/{id}.md")).exists() => return Err("that title is taken, pick another".into()),
            None => {}
        }
        let temp = self.root.join(format!("notes/.{id}.{}.tmp", std::process::id()));
        fs::write(&temp, text).and_then(|_| fs::rename(&temp, self.root.join(format!("notes/{id}.md")))).map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// Moves the note to history.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let _lock = self.lock().map_err(|e| e.to_string())?;
        let note = self.get(id).ok_or("no such note")?;
        if !note.own {
            return Err("this note belongs to another folder and is read only here".into());
        }
        self.keep_old(&note).and_then(|_| fs::remove_file(&note.path)).map_err(|e| e.to_string())
    }

    fn keep_old(&self, note: &Note) -> io::Result<()> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        fs::copy(&note.path, self.root.join(format!("history/{}.{nanos}.md", note.id))).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let root = std::env::temp_dir().join(format!("corvus-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Store::open(root, false).unwrap()
    }

    #[test]
    fn save_search_update_delete() {
        let s = store("basic");
        s.save(None, "Printer nozzle", "printer", "Use the 0.4 mm nozzle", "claude", false).unwrap();
        s.save(None, "متجر الطلبات", "shop", "الدفع عند الاستلام", "codex", false).unwrap();
        assert_eq!(s.search("nozzle printer")[0].id, "printer-nozzle");
        assert_eq!(s.search("الدفع")[0].by, "codex");
        assert!(s.search("zebra").is_empty());
        s.save(Some("printer-nozzle"), "Printer nozzle", "printer", "Use 0.6", "codex", false).unwrap();
        assert_eq!(s.get("printer-nozzle").unwrap().body, "Use 0.6");
        assert_eq!(s.all().len(), 2);
        s.delete("printer-nozzle").unwrap();
        assert!(s.get("printer-nozzle").is_none());
        assert_eq!(fs::read_dir(s.root.join("history")).unwrap().count(), 2);
    }

    #[test]
    fn writers_at_the_same_time_lose_nothing() {
        let s = store("race");
        let at_once = |id: Option<&'static str>| std::thread::scope(|t| {
            let all: Vec<_> = (0..16).map(|i| { let s = &s; t.spawn(move || s.save(id, "Same", "", &format!("text {i}"), "a", false).is_ok()) }).collect();
            all.into_iter().map(|h| h.join().unwrap() as usize).sum::<usize>()
        });
        assert_eq!(at_once(None), 1, "only one can create it");
        assert_eq!(at_once(Some("same")), 16);
        let kept: std::collections::HashSet<String> = fs::read_dir(s.root.join("history")).unwrap().map(|f| fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        assert_eq!(fs::read_dir(s.root.join("history")).unwrap().count(), 16);
        assert!(kept.len() >= 15, "every replaced version is kept"); // one text may be saved twice
    }

    #[test]
    fn public_reader_sees_only_public() {
        let s = store("public");
        s.save(None, "Private plan", "", "customer list", "claude", false).unwrap();
        s.save(None, "Open thing", "", "fine to share", "claude", true).unwrap();
        let p = Store { root: s.root.clone(), public_only: true };
        assert_eq!(p.all().len(), 1);
        assert!(p.get("private-plan").is_none() && p.delete("private-plan").is_err());
        assert!(p.save(None, "Private plan", "", "overwrite", "gemini", false).is_err());
        p.save(None, "From gemini", "", "hello", "gemini", false).unwrap();
        assert!(s.get("from-gemini").unwrap().public);
        assert_eq!(s.get("private-plan").unwrap().body, "customer list");
    }

    #[test]
    fn other_folders_are_read_only_and_private() {
        let s = store("source");
        let dir = s.root.join("other");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.md"), "---\nname: a\ndescription: \"about \\\"old\\\" cars\"\npublic: true\n---\n\ntext").unwrap();
        fs::write(s.root.join("sources.txt"), format!("claude={}", dir.display())).unwrap();
        assert_eq!(s.search("cars")[0].id, "claude/a");
        assert_eq!(s.search("cars")[0].summary, "about \"old\" cars");
        assert!(s.delete("claude/a").is_err() && dir.join("a.md").exists());
        for project in ["shop", "robot"] {
            fs::create_dir_all(dir.join(project)).unwrap();
            fs::write(dir.join(project).join("HANDOFF.md"), format!("# Where the {project} stands")).unwrap();
        }
        fs::write(s.root.join("sources.txt"), format!("claude={0}\nhandoff={0}/*/HANDOFF.md", dir.display())).unwrap();
        assert_eq!(s.all().len(), 3);
        assert_eq!(s.search("robot stands")[0].id, "handoff/robot");
        assert!(s.delete("handoff/robot").is_err() && s.get("handoff/shop").unwrap().body.contains("the shop"));
        assert!(Store { root: s.root.clone(), public_only: true }.all().is_empty());
    }

    #[test]
    fn bad_ids_and_secrets_are_refused() {
        let s = store("bad");
        assert!(s.save(Some("../../x"), "x", "", "text", "a", false).is_err());
        assert!(s.save(None, "!!!", "", "text", "a", false).is_err());
        assert!(s.save(None, "key", "", "use sk-abcdefghijklmnop1234", "a", false).is_err());
        assert!(s.save(None, "login", "", "password: hunter22", "a", false).is_err());
        assert!(!looks_secret("token: usage is about 20k per job") && !looks_secret("the password is in the keychain"));
        assert!(s.save(None, "key", "sk-abcdefghijklmnop1234", "text", "a", false).is_err());
        s.save(None, "head", "x\npublic: true", "body", "a", false).unwrap();
        assert!(!s.get("head").unwrap().public, "a field cannot smuggle in another line");
    }

    #[test]
    fn a_save_never_hides_or_replaces_a_file_that_is_not_listed() {
        let s = store("unlisted");
        assert!(s.save(None, "Long", "", &"x".repeat(LARGEST), "a", false).is_err());
        let hand = |name: &str, text: &[u8]| fs::write(s.root.join("notes").join(name), text).unwrap();
        hand("report.md", &vec![b'x'; LARGEST + 1]);
        hand("latin.md", b"caf\xe9");
        for title in ["Report", "Latin"] {
            assert!(s.save(None, title, "", "text", "a", false).is_err(), "{title}");
        }
        hand("My Note.md", b"by hand");
        s.save(Some("My Note"), "My Note", "", "changed", "you", false).unwrap();
        assert_eq!(s.get("My Note").unwrap().body, "changed");
        assert_eq!(fs::read_dir(s.root.join("history")).unwrap().count(), 1);
    }
}

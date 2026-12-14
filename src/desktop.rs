//! Read desktop metadata once. Never run launcher commands.
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::PathBuf,
};

#[derive(Default)]
pub struct Catalog {
    names: HashMap<String, String>,
    paths: HashMap<String, Option<String>>,
}

fn entry(text: &str) -> Option<(&str, Option<&str>)> {
    let mut fields = HashMap::new();
    for line in text
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
    {
        if let Some((k, v)) = line.split_once('=') {
            fields.insert(k, v);
        }
    }
    if fields.get("Type") != Some(&"Application") || fields.get("Hidden") == Some(&"true") {
        return None;
    }
    let name = *fields.get("Name")?;
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    let exe = fields.get("Exec").and_then(|v| {
        if let Some(q) = v.strip_prefix('"') {
            Some(q.split_once('"')?.0)
        } else {
            v.split_whitespace().next()
        }
    });
    Some((name, exe))
}

impl Catalog {
    pub fn load() -> Self {
        let home = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
        let dirs = env::var_os("XDG_DATA_DIRS")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut seen = HashSet::new();
        let mut catalog = Self::default();
        for root in home
            .into_iter()
            .chain(env::split_paths(&dirs))
            .filter(|p| p.is_absolute())
        {
            for file in fs::read_dir(root.join("applications"))
                .into_iter()
                .flatten()
                .flatten()
            {
                let filename = file.file_name();
                let Some(id) = filename.to_str().and_then(|s| s.strip_suffix(".desktop")) else {
                    continue;
                };
                if !seen.insert(id.to_owned()) || !file.path().is_file() {
                    continue;
                }
                if let Ok(text) = fs::read_to_string(file.path()) {
                    catalog.insert(id, &text);
                }
            }
        }
        catalog
    }
    pub(crate) fn insert(&mut self, id: &str, text: &str) {
        let Some((name, exe)) = entry(text) else {
            return;
        };
        self.names.insert(id.into(), name.into());
        let Some(exe) = exe else { return };
        let path = PathBuf::from(exe);
        let path = if path.is_absolute() {
            path
        } else {
            if exe.contains('/') {
                return;
            }
            let Some(found) = env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .filter(|d| d.is_absolute())
                .map(|d| d.join(exe))
                .find(|p| p.is_file())
            else {
                return;
            };
            found
        };
        let path = path.canonicalize().unwrap_or(path);
        let Some(path) = path.to_str() else { return };
        self.paths
            .entry(path.into())
            .and_modify(|v| *v = None)
            .or_insert_with(|| Some(id.into()));
    }
    pub fn by_path(&self, path: &str) -> Option<&str> {
        self.paths.get(path)?.as_deref()
    }
    pub fn name(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }
}
#[test]
fn launcher_sections_and_collisions() {
    let mut c = Catalog::default();
    let text = "[Desktop Entry]\nType=Application\nName=Editor\nExec=\"/opt/My Editor/app\" %F\n[Desktop Action New]\nName=Wrong\nExec=/other";
    c.insert("one", text);
    assert_eq!(c.name("one"), Some("Editor"));
    assert_eq!(c.by_path("/opt/My Editor/app"), Some("one"));
    c.insert("two", text);
    assert_eq!(c.by_path("/opt/My Editor/app"), None);
    c.insert(
        "hidden",
        "[Desktop Entry]\nType=Application\nName=Hidden\nHidden=true",
    );
    assert_eq!(c.name("hidden"), None);
}

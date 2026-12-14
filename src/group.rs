use crate::{account::*, linux::*};
use std::collections::{HashMap, HashSet};
#[derive(Default)]
pub struct App {
    pub key: String,
    pub name: String,
    pub rows: Vec<Proc>,
    pub pss: Total,
    pub rss: Total,
    pub private: Total,
    pub swap: Total,
    pub proportional: Total,
    pub cpu: Option<f64>,
}
impl App {
    pub fn n(&self) -> usize {
        self.rows.len()
    }
    pub fn swap(&self) -> (Total, &'static str) {
        if self.proportional.count == self.n() {
            (self.proportional, "SwapPss")
        } else {
            (self.swap, "Swap")
        }
    }
}
pub fn executable(p: &Proc) -> &str {
    if p.exe.is_empty() {
        &p.name
    } else {
        p.exe.rsplit('/').next().unwrap_or(&p.name)
    }
}
fn scope(p: &Proc) -> Option<String> {
    let unit = p
        .scope
        .rsplit('/')
        .find(|s| s.starts_with("app-") && (s.ends_with(".scope") || s.ends_with(".service")))?;
    let id = unit.strip_prefix("app-")?.rsplit_once('.')?.0;
    let id = id
        .strip_prefix("gnome-")
        .or_else(|| id.strip_prefix("flatpak-"))
        .unwrap_or(id);
    let id = id.split('@').next()?;
    let id = id
        .rsplit_once('-')
        .filter(|(_, tail)| {
            tail.parse::<u64>().is_ok()
                || (tail.len() == 32 && tail.chars().all(|c| c.is_ascii_hexdigit()))
        })
        .map_or(id, |(head, _)| head);
    if [
        "terminal",
        "konsole",
        "alacritty",
        "kitty",
        "wezterm",
        "foot",
        "xterm",
    ]
    .iter()
    .any(|x| id.to_lowercase().contains(x))
    {
        return None;
    }
    Some(id.replace("\\x2d", "-"))
}
fn identity(p: &Proc) -> (String, String) {
    let exe = executable(p);
    if let Some(id) = scope(p) {
        return (format!("desktop:{id}"), id);
    }
    // Both the packaged server and the CLI use versioned installation paths.
    // Respect desktop ownership above, including ChatGPT's embedded Codex.
    let path = p.exe.trim_end_matches(" (deleted)");
    if (path.contains("/.codex/packages/app-server-daemon/releases/")
        && (path.ends_with("/bin/codex") || path.ends_with("/bin/codex-code-mode-host")))
        || (path.contains("/mise/installs/codex/") && path.ends_with("/bin/codex"))
    {
        return ("app:codex".into(), "Codex".into());
    }
    let runtime = exe.starts_with("python")
        || matches!(
            exe,
            "java"
                | "node"
                | "nodejs"
                | "electron"
                | "ruby"
                | "perl"
                | "deno"
                | "bun"
                | "bash"
                | "sh"
                | "zsh"
        );
    if runtime {
        let arg = p
            .args
            .iter()
            .skip(1)
            .find(|s| !s.starts_with('-') && !s.is_empty())
            .filter(|_| {
                !p.args
                    .iter()
                    .any(|s| matches!(s.as_str(), "-c" | "-e" | "--eval"))
            });
        if let Some(a) = arg {
            let name = a.rsplit('/').next().unwrap_or(a);
            if a.starts_with('/') {
                return (format!("{}:{a}", p.exe), format!("{name} ({exe})"));
            }
            return (format!("{:?}", p.id), format!("{name} ({exe})"));
        }
    }
    if runtime || p.exe.is_empty() {
        return (format!("{:?}", p.id), exe.into());
    }
    (p.exe.clone(), exe.into())
}
fn resolve(p: &Proc, map: &HashMap<u32, &Proc>) -> (String, String) {
    let mut cur = p;
    let mut seen = HashSet::new();
    while seen.insert(cur.id) && seen.len() < 64 {
        if scope(cur).is_some() {
            break;
        }
        let Some(parent) = map.get(&cur.parent) else {
            break;
        };
        if parent.id.1 > cur.id.1 || parent.id.0 <= 1 {
            break;
        }
        let helper = cur.args.iter().any(|s| s.starts_with("--type="))
            || matches!(
                executable(cur),
                "chrome_crashpad_handler"
                    | "chrome-sandbox"
                    | "WebKitWebProcess"
                    | "WebKitNetworkProcess"
            );
        let same = !cur.exe.is_empty() && cur.exe == parent.exe;
        if !(same || helper && !matches!(executable(parent), "systemd" | "bash" | "sh" | "zsh")) {
            break;
        }
        if same && !helper && identity(cur) != identity(parent) && scope(parent).is_none() {
            break;
        }
        cur = parent
    }
    identity(cur)
}
fn display(s: &str) -> String {
    match s.to_lowercase().as_str() {
        "brave" | "brave-browser" | "com.brave.browser" | "brave-browser-stable" => "Brave".into(),
        "org.gnome.software" | "gnome-software" => "GNOME Software".into(),
        "org.gnome.shell" | "gnome-shell" => "GNOME Shell".into(),
        "google-chrome" | "chrome" => "Google Chrome".into(),
        _ => s.into(),
    }
}
pub fn group(rows: Vec<Proc>) -> Vec<App> {
    let map = rows.iter().map(|p| (p.id.0, p)).collect();
    // A launcher may reuse a Chromium desktop ID for a branded browser.
    let brand = |p: &Proc| match executable(p).trim_end_matches(" (deleted)") {
        "brave" | "brave-browser" => Some("Brave"),
        "obsidian" => Some("Obsidian"),
        "ChatGPT" | "chatgpt" => Some("ChatGPT"),
        "signal-desktop" => Some("Signal"),
        _ => None,
    };
    let scopes: HashMap<_, _> = rows
        .iter()
        .filter(|p| scope(p).is_some())
        .filter_map(|p| Some((p.scope.as_str(), brand(p)?)))
        .filter(|(s, _)| {
            s.rsplit('/')
                .next()
                .is_some_and(|u| u.starts_with("app-") && u.ends_with(".scope"))
        })
        .collect();
    let keys: Vec<_> = rows
        .iter()
        .map(|p| {
            let (key, name) = resolve(p, &map);
            if let Some(b) = brand(p)
                .or_else(|| scopes.get(p.scope.as_str()).copied())
                .or(match name.as_str() {
                    "brave" => Some("Brave"),
                    "obsidian" => Some("Obsidian"),
                    "ChatGPT" | "chatgpt" => Some("ChatGPT"),
                    "signal-desktop" => Some("Signal"),
                    _ => None,
                })
            {
                (format!("brand:{b}"), b.to_string())
            } else {
                (key, name)
            }
        })
        .collect();
    let mut apps = HashMap::new();
    for (p, (key, name)) in rows.into_iter().zip(keys) {
        let a = apps.entry(key.clone()).or_insert_with(|| App {
            key,
            name: display(&name),
            cpu: Some(0.),
            ..Default::default()
        });
        a.pss.add(p.mem.pss);
        a.private.add(p.mem.private);
        a.rss.add(p.mem.rss);
        a.swap.add(p.mem.swap);
        a.proportional.add(p.mem.proportional);
        a.cpu = a.cpu.zip(p.cpu).map(|(x, y)| x + y);
        a.rows.push(p);
    }
    let mut apps: Vec<_> = apps.into_values().collect();
    for a in &mut apps {
        a.rows.sort_by_key(|p| p.id)
    }
    apps
}
#[cfg(test)]
mod tests {
    use super::*;
    fn proc(id: u32, exe: &str, arg: &str) -> Proc {
        Proc {
            id: (id, id as u64),
            parent: 2,
            exe: exe.into(),
            args: vec![exe.into(), arg.into()],
            ..Default::default()
        }
    }
    #[test]
    fn chromium_scopes() {
        let mut p = proc(2, "/opt/brave", "");
        let mut q = proc(3, "/usr/lib/chatgpt/ChatGPT", "");
        p.scope = "/app-org.chromium.Chromium-2.scope".into();
        q.scope = "/app-org.chromium.Chromium-3.scope".into();
        let mut helper = proc(4, "/opt/helper", "");
        helper.scope = p.scope.clone();
        let apps = group(vec![p, q, helper]);
        assert_eq!(apps.len(), 2);
        assert!(apps.iter().any(|a| a.name == "Brave" && a.n() == 2));
        assert!(apps.iter().any(|a| a.name == "ChatGPT" && a.n() == 1));
    }
    #[test]
    fn browser() {
        let mut orphan = proc(4, "/opt/brave", "--type=gpu");
        orphan.parent = 1;
        let a = group(vec![
            proc(2, "/opt/brave", ""),
            proc(3, "/opt/helper", "--type=renderer"),
            orphan,
        ]);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].name, "Brave");
        assert_eq!(a[0].n(), 3);
    }
    #[test]
    fn runtimes() {
        for exe in ["python3", "node", "electron", "java"] {
            assert_eq!(
                group(vec![proc(2, exe, "/foo"), proc(3, exe, "/bar")]).len(),
                2
            )
        }
    }
    #[test]
    fn desktop() {
        let mut p = proc(2, "electron", "/foo");
        p.scope = "/app.slice/app-gnome-org.example.App-123.scope".into();
        let mut q = proc(3, "gpu", "");
        q.scope = p.scope.clone();
        q.parent = 1;
        assert_eq!(group(vec![p, q]).len(), 1)
    }
}

#[test]
fn codex_installations_and_desktop_ownership() {
    let rows = [
        (
            "/home/u/.codex/packages/app-server-daemon/releases/v1/bin/codex",
            "",
        ),
        (
            "/home/u/.codex/packages/app-server-daemon/releases/v1/bin/codex-code-mode-host",
            "",
        ),
        ("/home/u/.local/share/mise/installs/codex/v2/bin/codex", ""),
        (
            "/usr/lib/chatgpt/resources/codex",
            "/app-org.chromium.Chromium-12.scope",
        ),
        (
            "/usr/lib/chatgpt/ChatGPT",
            "/app-org.chromium.Chromium-12.scope",
        ),
        ("/tmp/codex", ""),
        (
            "/usr/bin/gnome-software",
            "/app-org.gnome.Software-42.scope",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (exe, scope))| Proc {
        id: (i as u32 + 2, 1),
        exe: exe.into(),
        scope: scope.into(),
        ..Default::default()
    })
    .collect();
    let apps = group(rows);
    assert_eq!(apps.len(), 4);
    for (name, n) in [
        ("Codex", 3),
        ("ChatGPT", 2),
        ("GNOME Software", 1),
        ("codex", 1),
    ] {
        assert!(apps.iter().any(|a| a.name == name && a.n() == n));
    }
}

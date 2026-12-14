use crate::account::*;
use std::{
    collections::HashMap,
    fs, io,
    path::Path,
    time::{Duration, Instant},
};
pub type Id = (u32, u64);
#[derive(Default, Debug)]
pub struct Proc {
    pub id: Id,
    pub parent: u32,
    pub name: String,
    pub exe: String,
    pub args: Vec<String>,
    pub scope: String,
    pub mem: Mem,
    pub cpu: Option<f64>,
    pub(crate) ticks: u64,
}
fn stat(pid: u32, s: &str) -> Option<Proc> {
    let (left, right) = s.rsplit_once(')')?;
    let f: Vec<_> = right.split_whitespace().collect();
    let num = |i: usize| f.get(i)?.parse::<u64>().ok();
    Some(Proc {
        id: (pid, num(19)?),
        parent: num(1)? as u32,
        name: left.split_once('(')?.1.into(),
        ticks: num(11)? + num(12)?,
        ..Default::default()
    })
}
fn read(p: &Path, file: &str) -> String {
    fs::read(p.join(file))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}
fn confirm(mut p: Proc, s: &str) -> Option<Proc> {
    let end = stat(p.id.0, s)?;
    if end.id != p.id || end.name != p.name {
        return None;
    }
    p.ticks = end.ticks;
    Some(p)
}
fn collect(
    dir: &Path,
    pid: u32,
    heavy: bool,
    old: &HashMap<Id, (u64, Mem)>,
    elapsed: f64,
) -> Option<Proc> {
    let mut p = stat(pid, &read(dir, "stat"))?;
    p.exe = fs::read_link(dir.join("exe"))
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    p.args = read(dir, "cmdline")
        .split_terminator('\0')
        .take(64)
        .map(String::from)
        .collect();
    p.scope = read(dir, "cgroup")
        .lines()
        .find_map(|l| l.strip_prefix("0::"))
        .unwrap_or("")
        .into();
    if heavy {
        p.mem = Mem::parse(&read(dir, "smaps_rollup"));
        if p.mem.rss.is_none() {
            let s = read(dir, "status");
            p.mem.rss = field(&s, "VmRSS:");
            p.mem.swap = field(&s, "VmSwap:")
        }
    }
    let mut p = confirm(p, &read(dir, "stat"))?;
    if let Some((ticks, mem)) = old.get(&p.id) {
        p.cpu = cpu(*ticks, p.ticks, elapsed);
        if !heavy {
            p.mem = *mem
        }
    }
    Some(p)
}
fn system_cpu(s: &str) -> Option<(u64, u64)> {
    let v: Vec<u64> = s
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let total = v.iter().sum::<u64>();
    Some((total - v.get(3)? - v.get(4)?, total))
}
pub fn percent(c: Option<f64>) -> String {
    c.map_or("?".into(), |x| format!("{x:.1}%"))
}
fn overview(c: Option<f64>) -> String {
    let root = Path::new("/proc");
    let m = read(root, "meminfo");
    let pair = |a, b| {
        field(&m, a)
            .zip(field(&m, b))
            .map(|(t, f)| format!("{}/{}", units(t.saturating_sub(f)), units(t)))
            .unwrap_or("?".into())
    };
    let up = field(&read(root, "uptime").replace('.', " "), "")
        .map(|s| format!("{}d {:02}h{:02}m", s / 86400, s / 3600 % 24, s / 60 % 60))
        .unwrap_or("?".into());
    format!(
        "CPU {}  Load {}  Up {}\nRAM {}  Available {}  Swap {}",
        percent(c),
        read(root, "loadavg")
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
        up,
        pair("MemTotal:", "MemAvailable:"),
        field(&m, "MemAvailable:").map(units).unwrap_or("?".into()),
        pair("SwapTotal:", "SwapFree:")
    )
}
pub struct Sample {
    pub at: Instant,
    pub memory_at: Instant,
    pub fresh: bool,
    pub overview: String,
    pub processes: Vec<Proc>,
    pub cost: Duration,
}
#[derive(Default)]
pub struct Collector {
    last: Option<Instant>,
    memory_at: Option<Instant>,
    old: HashMap<Id, (u64, Mem)>,
    system: Option<(u64, u64)>,
}
impl Collector {
    pub fn sample(&mut self) -> io::Result<Sample> {
        let at = Instant::now();
        let fresh = self
            .memory_at
            .is_none_or(|t| at.duration_since(t).as_secs() >= 5);
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        let elapsed = self
            .last
            .map_or(0., |t| at.duration_since(t).as_secs_f64() * hz as f64);
        let processes: Vec<_> = fs::read_dir("/proc")?
            .flatten()
            .filter_map(|e| {
                collect(
                    &e.path(),
                    e.file_name().to_str()?.parse().ok()?,
                    fresh,
                    &self.old,
                    elapsed,
                )
            })
            .collect();
        let now = system_cpu(&fs::read_to_string("/proc/stat").unwrap_or_default());
        let c = self
            .system
            .zip(now)
            .and_then(|((a, b), (x, y))| cpu(a, x, y.checked_sub(b)? as f64));
        self.system = now;
        self.old = processes.iter().map(|p| (p.id, (p.ticks, p.mem))).collect();
        self.last = Some(at);
        if fresh {
            self.memory_at = Some(at)
        }
        Ok(Sample {
            at,
            memory_at: self.memory_at.unwrap_or(at),
            fresh,
            processes,
            overview: overview(c),
            cost: at.elapsed(),
        })
    }
}
#[test]
fn races() {
    let s = "1 (a ) b) S 7 0 0 0 0 0 0 0 0 0 11 12 0 0 0 0 0 0 42";
    let p = || stat(1, s).unwrap();
    assert_eq!((p().ticks, p().parent, p().id), (23, 7, (1, 42)));
    assert!(confirm(p(), "").is_none());
    assert!(confirm(p(), &s.replace("42", "43")).is_none());
    assert_eq!(system_cpu("cpu 1 2 3 4 5 6 7 8 9"), Some((27, 36)));
}
#[test]
fn missing_rollup() {
    let root = std::env::temp_dir().join(format!("trutina-fixture-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("stat"),
        "1 (test) S 7 0 0 0 0 0 0 0 0 0 11 12 0 0 0 0 0 0 42",
    )
    .unwrap();
    fs::write(root.join("status"), "VmRSS: 120 kB\nVmSwap: 5 kB").unwrap();
    let p = collect(&root, 1, true, &HashMap::new(), 1.).unwrap();
    assert_eq!(
        (p.mem.pss, p.mem.rss, p.mem.swap),
        (None, Some(120), Some(5))
    );
    fs::remove_dir_all(root).unwrap()
}

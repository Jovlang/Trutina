#[derive(Default, Clone, Copy, Debug)]
pub struct Mem {
    pub pss: Option<u64>,
    pub rss: Option<u64>,
    pub private: Option<u64>,
    pub swap: Option<u64>,
    pub proportional: Option<u64>,
}
pub fn field(s: &str, key: &str) -> Option<u64> {
    s.lines()
        .find_map(|l| l.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
}
impl Mem {
    pub fn parse(s: &str) -> Self {
        Self {
            pss: field(s, "Pss:"),
            rss: field(s, "Rss:"),
            private: field(s, "Private_Clean:")
                .zip(field(s, "Private_Dirty:"))
                .map(|(a, b)| a + b),
            swap: field(s, "Swap:"),
            proportional: field(s, "SwapPss:"),
        }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Total {
    pub sum: u64,
    pub count: usize,
}
impl Total {
    pub fn add(&mut self, v: Option<u64>) {
        if let Some(x) = v {
            self.sum += x;
            self.count += 1
        }
    }
    pub fn show(self, n: usize) -> String {
        if self.count == 0 {
            "?".into()
        } else {
            format!(
                "{}{}",
                if self.count < n { "~" } else { "" },
                units(self.sum)
            )
        }
    }
    pub fn complete(self, n: usize) -> Option<u64> {
        (self.count == n).then_some(self.sum)
    }
}
pub fn units(k: u64) -> String {
    if k >= 1048576 {
        format!("{:.2} GiB", k as f64 / 1048576.)
    } else if k >= 1024 {
        format!("{:.1} MiB", k as f64 / 1024.)
    } else {
        format!("{k} KiB")
    }
}
pub fn cpu(old: u64, new: u64, elapsed: f64) -> Option<f64> {
    if elapsed <= 0. {
        return None;
    }
    Some(new.checked_sub(old)? as f64 * 100. / elapsed)
}
#[test]
fn partial() {
    let m = Mem::parse(
        "Pss: 30 kB\nRss: 90 kB\nPrivate_Clean: 2 kB\nPrivate_Dirty: 10 kB\nSwapPss: 1 kB",
    );
    assert_eq!(m.private, Some(12));
    assert_eq!(m.proportional, Some(1));
    let mut t = Total::default();
    for x in [m, m, Mem::parse("Rss: 100 kB")] {
        t.add(x.pss)
    }
    assert_eq!(t.complete(2), Some(60));
    assert_eq!(t.complete(3), None);
    assert_eq!(t.show(3), "~60 KiB");
    assert_eq!(cpu(1, 26, 50.), Some(50.));
    assert_eq!(cpu(5, 1, 10.), None);
}

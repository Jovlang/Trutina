use crate::{group::*, history::History, linux::*};
use std::{cmp::Reverse, collections::HashMap, time::Instant};
#[derive(Default)]
pub struct State {
    pub catalog: crate::desktop::Catalog,
    pub apps: Vec<App>,
    pub history: HashMap<String, History>,
    pub at: Option<Instant>,
    pub overview: String,
    pub selected: usize,
    pub filter: String,
    pub editing: bool,
    pub expanded: bool,
    pub offset: usize,
    pub detail: bool,
    pub sort: usize,
    pub reverse: bool,
    pub window: usize,
    pub error: String,
}
pub const SORT: [&str; 7] = [
    "PSS",
    "CPU",
    "Private",
    "Change",
    "RSS",
    "Processes",
    "Application",
];
impl State {
    pub fn seconds(&self) -> u64 {
        [300, 1800, 3600][self.window]
    }
    pub fn update(&mut self, s: Sample) {
        let key = self.apps.get(self.selected).map(|a| a.key.clone());
        let old: HashMap<_, _> = self.apps.iter().map(|a| (&a.key, a)).collect();
        let apps = group_with(s.processes, &self.catalog);
        let mut next = HashMap::new();
        for a in &apps {
            let mut h = self.history.remove(&a.key).unwrap_or_default();
            if old
                .get(&a.key)
                .is_some_and(|b| !a.rows.iter().any(|p| b.rows.iter().any(|q| p.id == q.id)))
            {
                h = History {
                    restarted: true,
                    ..Default::default()
                }
            }
            if s.fresh {
                h.record(s.at, a.pss.complete(a.n()))
            }
            next.insert(a.key.clone(), h);
        }
        self.history = next;
        self.apps = apps;
        self.at = Some(s.memory_at);
        self.overview = s.overview;
        self.error.clear();
        self.order(key)
    }
    pub fn delta(&self, a: &App) -> Option<i64> {
        self.history
            .get(&a.key)?
            .delta(self.at?, self.seconds(), a.pss.complete(a.n()))
    }
    pub fn visible(&self) -> Vec<usize> {
        let q = self.filter.to_lowercase();
        self.apps
            .iter()
            .enumerate()
            .filter(|(_, a)| a.name.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }
    fn order(&mut self, key: Option<String>) {
        let w = self.seconds();
        let value = |a: &App| match self.sort {
            1 => a.cpu.map(|c| (c * 1000.) as i64),
            2 => (a.private.count > 0).then_some(a.private.sum as i64),
            3 => self
                .history
                .get(&a.key)?
                .delta(self.at?, w, a.pss.complete(a.n())),
            4 => (a.rss.count > 0).then_some(a.rss.sum as i64),
            5 => Some(a.n() as i64),
            6 => Some(0),
            _ => (a.pss.count > 0).then_some(a.pss.sum as i64),
        };
        self.apps.sort_by_cached_key(|a| {
            let v = value(a);
            (
                v.is_none(),
                Reverse(if self.reverse { v.map(|x| -x) } else { v }),
                if self.reverse && self.sort == 6 {
                    Reverse(a.name.clone())
                } else {
                    Reverse(String::new())
                },
                a.name.clone(),
                a.key.clone(),
            )
        });
        let visible = self.visible();
        if let Some(i) = visible
            .iter()
            .find(|&&i| Some(&self.apps[i].key) == key.as_ref())
        {
            self.selected = *i
        } else {
            self.selected = visible.first().copied().unwrap_or(0);
            self.offset = 0;
            self.expanded = false
        }
    }
    pub fn input(&mut self, k: crossterm::event::KeyCode) -> bool {
        use crossterm::event::KeyCode::*;
        let key = self.apps.get(self.selected).map(|a| a.key.clone());
        if self.editing {
            match k {
                Esc => {
                    self.editing = false;
                    self.filter.clear()
                }
                Enter => self.editing = false,
                Backspace => {
                    self.filter.pop();
                }
                Char(c) => self.filter.push(c),
                _ => {}
            }
            self.order(key);
            return false;
        }
        match k {
            Char('q') => return true,
            Char('/') => self.editing = true,
            Esc => {
                self.filter.clear();
                self.detail = false;
                self.expanded = false
            }
            Char('s') => {
                self.sort = (self.sort + 1) % SORT.len();
                self.reverse = false
            }
            Char('r') => self.reverse = !self.reverse,
            Char('w') => self.window = (self.window + 1) % 3,
            Char('h') => self.detail = !self.detail,
            Enter => {
                self.expanded = !self.expanded;
                self.offset = 0
            }
            PageDown => self.offset += 1,
            PageUp => self.offset = self.offset.saturating_sub(1),
            Up | Down | Char('j' | 'k') => {
                let v = self.visible();
                let pos = v.iter().position(|i| *i == self.selected).unwrap_or(0);
                let i = if matches!(k, Up | Char('k')) {
                    pos.saturating_sub(1)
                } else {
                    pos + 1
                };
                if let Some(&idx) = v.get(i) {
                    self.selected = idx;
                    self.offset = 0;
                    self.expanded = false
                }
                return false;
            }
            _ => {}
        }
        self.order(key);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyCode::*;
    use std::time::Duration;
    #[test]
    fn selection_and_restart() {
        let mut s = State::default();
        let start = Instant::now();
        let sample = |i: u64, birth: u64| {
            let mut processes = vec![];
            for (pid, name, value) in [(1, "/a", 20), (2, "/b", 10 + i * 20)] {
                let mut p = Proc {
                    id: (pid, if pid == 2 { birth } else { 1 }),
                    exe: name.into(),
                    ..Default::default()
                };
                p.mem.pss = Some(value);
                processes.push(p);
            }
            let t = start + Duration::from_secs(i * 5);
            Sample {
                at: t,
                memory_at: t,
                fresh: true,
                overview: String::new(),
                processes,
                cost: Duration::ZERO,
            }
        };
        s.update(sample(0, 1));
        s.input(Down);
        s.update(sample(1, 1));
        assert_eq!(s.selected, 0);
        assert_eq!(s.delta(&s.apps[0]), Some(20));
        s.update(sample(2, 2));
        assert_eq!(s.delta(&s.apps[0]), None);
        assert!(s.history["/b"].restarted);
        s.input(Char('/'));
        s.input(Char('a'));
        assert_eq!(s.visible(), vec![1]);
    }
}

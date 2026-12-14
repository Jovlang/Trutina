use std::{collections::VecDeque, time::Instant};
#[derive(Default)]
pub struct History {
    pub(crate) points: VecDeque<(Instant, Option<u64>)>,
    pub restarted: bool,
}
impl History {
    pub fn record(&mut self, t: Instant, v: Option<u64>) {
        if self
            .points
            .back()
            .is_some_and(|(last, _)| t.duration_since(*last).as_secs() > 10)
        {
            self.points.push_back((t, None))
        }
        self.points.push_back((t, v));
        while self.points.len() > 722
            || self
                .points
                .front()
                .is_some_and(|(start, _)| t.duration_since(*start).as_secs() > 3600)
        {
            self.points.pop_front();
        }
    }
    fn window(&self, t: Instant, w: u64) -> impl Iterator<Item = (Instant, Option<u64>)> + '_ {
        self.points
            .iter()
            .rev()
            .copied()
            .take_while(move |(at, _)| t.duration_since(*at).as_secs() <= w)
    }
    pub fn change_label(&self, t: Instant, w: u64, current: Option<u64>) -> String {
        if current.is_none() {
            return "Change unavailable".into();
        }
        let Some((start, Some(_))) = self.window(t, w).last() else {
            return "No baseline".into();
        };
        let span = t.duration_since(start).as_secs();
        if span == 0 {
            return "Awaiting 2nd sample".into();
        }
        format!("Change {}m{:02}s", span / 60, span % 60)
    }
    pub fn delta(&self, t: Instant, w: u64, current: Option<u64>) -> Option<i64> {
        let (start, first) = self.window(t, w).last()?;
        if start == t {
            return None;
        }
        Some(current? as i64 - first? as i64)
    }
    pub fn details(&self, t: Instant, w: u64, width: usize) -> (String, String) {
        let mut data: Vec<_> = self.window(t, w).collect();
        data.reverse();
        let values = data.iter().filter_map(|x| x.1);
        let Some(lo) = values.clone().min() else {
            return ("No complete PSS samples".into(), String::new());
        };
        let hi = values.max().unwrap_or(lo);
        let span = t.duration_since(data[0].0).as_secs();
        let graph = data
            .chunks(data.len().div_ceil(width.max(1)))
            .map(|chunk| {
                if chunk.iter().any(|x| x.1.is_none()) {
                    return '·';
                }
                let v = chunk.last().unwrap().1.unwrap();
                ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][((v - lo) * 7 / (hi - lo).max(1)) as usize]
            })
            .collect();
        let growth = span >= 300
            && data
                .windows(2)
                .all(|x| matches!((x[0].1,x[1].1),(Some(a),Some(b)) if b>=a))
            && hi > lo;
        use crate::account::units;
        (
            format!(
                "{}s  Min {}  Max {}  {}{}",
                span,
                units(lo),
                units(hi),
                if self.restarted { "New session  " } else { "" },
                if growth { "Sustained growth" } else { "" }
            ),
            graph,
        )
    }
}
#[test]
fn retention() {
    let mut h = History::default();
    let t = Instant::now();
    for i in 0..900 {
        h.record(t + std::time::Duration::from_secs(i * 5), Some(i))
    }
    let end = t + std::time::Duration::from_secs(899 * 5);
    assert_eq!(h.points.len(), 721);
    assert_eq!(h.delta(end, 300, Some(899)), Some(60));
    h.record(end, None);
    assert!(h.details(end, 300, 40).1.contains('·'))
}

#[test]
fn change_span() {
    let mut h = History::default();
    let t = Instant::now();
    h.record(t, Some(1));
    assert_eq!(h.change_label(t, 300, Some(1)), "Awaiting 2nd sample");
    let end = t + std::time::Duration::from_secs(65);
    h.record(end, Some(2));
    assert_eq!(h.change_label(end, 300, Some(2)), "Change 1m05s");
    assert_eq!(h.change_label(end, 300, None), "Change unavailable");
}

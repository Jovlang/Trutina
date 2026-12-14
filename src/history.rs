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
        let trend = trend(&data).map_or_else(String::new, |(rate, growing)| {
            format!(
                "  {:+.1} MiB/h{}",
                rate,
                if growing { "  Sustained growth" } else { "" }
            )
        });
        use crate::account::units;
        (
            format!(
                "{}s  Min {}  Max {}  {}{}",
                span,
                units(lo),
                units(hi),
                if self.restarted { "New session  " } else { "" },
                trend
            ),
            graph,
        )
    }
}
type Point = (Instant, Option<u64>);

// Fit PSS against actual elapsed seconds, allowing for scan jitter.
fn fit(data: &[Point]) -> Option<(f64, f64)> {
    let start = data.first()?.0;
    let n = data.len() as f64;
    let mut mean_x = 0.;
    let mut mean_y = 0.;
    for &(t, y) in data {
        mean_x += t.duration_since(start).as_secs_f64();
        mean_y += y? as f64;
    }
    mean_x /= n;
    mean_y /= n;
    let (mut xx, mut xy, mut yy) = (0., 0., 0.);
    for &(t, y) in data {
        let x = t.duration_since(start).as_secs_f64() - mean_x;
        let y = y? as f64 - mean_y;
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    if xx == 0. {
        return None;
    }
    Some((xy / xx, if yy == 0. { 0. } else { xy * xy / (xx * yy) }))
}

fn trend(data: &[Point]) -> Option<(f64, bool)> {
    let (first, last) = (data.first()?, data.last()?);
    let span = last.0.duration_since(first.0);
    // A five-minute window usually loses a fraction of one sample at its edge.
    if span.as_secs() < 295 || data.len() < 30 {
        return None;
    }
    let (slope, r2) = fit(data)?;
    let middle = data.partition_point(|(t, _)| t.duration_since(first.0) < span / 2);
    let sustained = last.1?.saturating_sub(first.1?) >= 1024
        && slope > 0.
        && r2 >= 0.65
        && fit(&data[..middle])?.0 > 0.
        && fit(&data[middle..])?.0 > 0.;
    Some((slope * 3600. / 1024., sustained))
}

#[test]
fn noisy_growth_and_false_positives() {
    let start = Instant::now();
    let samples = |f: fn(u64) -> u64| {
        (0..=60)
            .map(|i| (start + std::time::Duration::from_secs(i * 5), Some(f(i))))
            .collect::<Vec<_>>()
    };
    let mut series = samples(|i| 10000 + 128 * i + 256 * (i % 2));
    let (rate, growing) = trend(&series).unwrap();
    assert!(growing && (rate - 90.).abs() < 0.01);
    assert!(trend(&series[..50]).is_none());
    series[10].1 = None;
    assert!(trend(&series).is_none());
    for data in [
        samples(|i| i),
        samples(|i| 10000 - i * 100),
        samples(|i| if i < 30 { 0 } else { 8192 }),
        samples(|i| i % 2 * 4096),
        samples(|_| 42),
    ] {
        assert!(!trend(&data).unwrap().1);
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

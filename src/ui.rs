use crate::{account::*, group::*, linux::*, state::*};
use ratatui::{prelude::*, widgets::Paragraph};
fn row(width: usize, name: &str, fields: [String; 5]) -> String {
    let widths = [11, 5, 8, 11, 12];
    let n = match width {
        0..=30 => 1,
        31..=40 => 2,
        41..=54 => 3,
        55..=68 => 4,
        _ => 5,
    };
    let pad = width
        .saturating_sub(widths[..n].iter().sum::<usize>())
        .min(48);
    let name: String = name.chars().filter(|c| !c.is_control()).take(pad).collect();
    let mut out = format!("{name:<pad$}");
    for i in [1, 2, 0, 3, 4] {
        if i < n {
            out += &format!("{:>w$}", fields[i], w = widths[i])
        }
    }
    out
}
pub fn draw(f: &mut Frame, s: &State) {
    let area = f.area();
    let w = area.width as usize;
    let h = area.height as usize;
    let mut lines = Vec::<Line>::new();
    let age =
        s.at.map_or("…".into(), |t| format!("{}s", t.elapsed().as_secs()));
    let v = s.visible();
    let span = if !v.is_empty() && w >= 64 && !s.editing && s.error.is_empty() {
        let a = &s.apps[s.selected];
        s.history[&a.key].change_label(s.at.unwrap(), s.seconds(), a.pss.complete(a.n()))
    } else {
        String::new()
    };
    let status = format!(
        "Trutina  PSS {age}  {}{}  {}m  {span}  /{} {}",
        SORT[s.sort],
        if s.reverse { "↑" } else { "↓" },
        s.seconds() / 60,
        s.filter,
        s.error
    );
    lines.push(status.cyan().bold().into());
    if h >= 10 {
        lines.extend(s.overview.lines().map(Line::from))
    }
    let help = if s.editing {
        "Type to filter   Enter apply   Esc clear"
    } else if s.expanded {
        "PgUp/PgDn processes   Enter collapse   h history   q quit"
    } else {
        "↑↓ move  Enter PIDs  / find  s sort  r flip  h history  w window  q quit"
    };
    if v.is_empty() {
        lines.push(
            if s.at.is_none() {
                "Sampling…"
            } else {
                "No matches"
            }
            .into(),
        )
    } else {
        let a = &s.apps[s.selected];
        let n = a.n();
        let mut footer = vec![];
        if h >= 9 {
            let (swap, label) = a.swap();
            footer.push(
                Line::from(format!(
                    "PSS {}/{}  RSS {}  {label} {}  ~ partial  ? unknown",
                    a.pss.count,
                    n,
                    a.rss.show(n),
                    swap.show(n)
                ))
                .dark_gray(),
            );
        }
        if s.detail && h >= 8 {
            let (stats, graph) = s.history[&a.key].details(s.at.unwrap(), s.seconds(), w);
            footer.push(
                Line::from(format!(
                    "{} · PSS {} · change over available history",
                    a.name,
                    a.pss.show(n)
                ))
                .bold(),
            );
            footer.push(stats.into());
            footer.push(Line::from(graph).cyan());
            footer.push("Oldest → newest   · gap   w window   h close".into())
        }
        lines.push(
            Line::from(row(
                w,
                "Application",
                ["PSS", "Procs", "CPU", "Private", "Change"].map(String::from),
            ))
            .bold(),
        );
        let room = h.saturating_sub(lines.len() + footer.len() + 1).max(1);
        let children = if s.expanded { n.min(room - 1) } else { 0 };
        let pos = v.iter().position(|&i| i == s.selected).unwrap_or(0);
        let start = pos
            .saturating_sub((room - children) / 2)
            .min(v.len().saturating_sub(room - children));
        for &i in v.iter().skip(start).take(room - children) {
            let a = &s.apps[i];
            let n = a.n();
            let change = s.delta(a).map_or("—".into(), |d| {
                format!(
                    "{}{}",
                    if d < 0 { "-" } else { "+" },
                    units(d.unsigned_abs())
                )
            });
            let l = Line::from(row(
                w,
                &a.name,
                [
                    a.pss.show(n),
                    n.to_string(),
                    percent(a.cpu),
                    a.private.show(n),
                    change,
                ],
            ));
            lines.push(if i == s.selected {
                l.black().on_cyan()
            } else {
                l
            });
            if i == s.selected && children > 0 {
                for p in a
                    .rows
                    .iter()
                    .skip(s.offset.min(n - children))
                    .take(children)
                {
                    let show = |v: Option<u64>| v.map_or("?".into(), units);
                    lines.push(
                        Line::from(row(
                            w,
                            &format!("  {} {}", p.id.0, executable(p)),
                            [
                                show(p.mem.pss),
                                "".into(),
                                percent(p.cpu),
                                show(p.mem.private),
                                "".into(),
                            ],
                        ))
                        .yellow(),
                    )
                }
            }
        }
        lines.extend(footer)
    }
    lines.truncate(h.saturating_sub(1));
    lines.push(help.cyan().into());
    f.render_widget(Paragraph::new(lines), area)
}

mod account;
mod desktop;
mod group;
mod history;
mod linux;
mod state;
mod ui;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use state::State;
use std::{io, sync::mpsc, thread, time::Duration};
fn run(terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut collector = linux::Collector::default();
        loop {
            let sample = collector.sample();
            let wait = sample.as_ref().map_or(Duration::from_secs(1), |s| {
                Duration::from_secs(1)
                    .saturating_sub(s.cost)
                    .max(Duration::from_millis(200))
            });
            if tx.send(sample).is_err() {
                break;
            }
            thread::sleep(wait)
        }
    });
    let mut state = State {
        catalog: desktop::Catalog::load(),
        ..Default::default()
    };
    let mut dirty = true;
    loop {
        match rx.try_recv() {
            Ok(result) => {
                match result {
                    Ok(s) => state.update(s),
                    Err(e) => state.error = e.to_string(),
                }
                dirty = true
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(io::Error::other("collector stopped"));
            }
            _ => {}
        }
        if dirty {
            terminal.draw(|f| ui::draw(f, &state))?;
            dirty = false
        }
        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL))
                        || state.input(k.code)
                    {
                        return Ok(());
                    }
                    dirty = true
                }
                Event::Resize(..) => dirty = true,
                _ => {}
            }
        }
    }
}
fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--snapshot") {
        let sample = linux::Collector::default().sample()?;
        eprintln!("{}\nScan {:?}", sample.overview, sample.cost);
        let mut state = State {
            catalog: desktop::Catalog::load(),
            ..Default::default()
        };
        state.update(sample);
        println!("Application\tPSS_KiB\tMeasured\tPIDs");
        for a in state.apps {
            println!(
                "{}\t{}\t{}/{}\t{}",
                a.name.escape_default(),
                if a.pss.count == 0 {
                    "?".into()
                } else {
                    a.pss.sum.to_string()
                },
                a.pss.count,
                a.n(),
                a.rows
                    .iter()
                    .map(|p| p.id.0.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
        return Ok(());
    }
    let mut terminal = ratatui::try_init()?;
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

# Trutina

**Stop counting processes. Start monitoring applications.**

Trutina is an application-centric Linux system monitor with proportional memory accounting and historical resource usage.

![Trutina showing 43 Brave processes grouped into one row with 2.41 GiB PSS and five minutes of memory history](docs/trutina.png)

In one desktop session, Trutina grouped 43 Brave processes into a single row showing 2.4 GiB of proportional resident memory (PSS). Press Enter to inspect the processes or `h` to see how memory use has changed over the past hour.

Trutina runs in the terminal and sorts applications by PSS by default. History starts when you launch it.

## Quick start

Install on Linux with Git and current stable Rust.

```sh
cargo install --git https://github.com/Jovlang/Trutina.git --locked
trutina
```

To build from a local checkout instead:

```sh
git clone https://github.com/Jovlang/Trutina.git
cd Trutina
cargo install --path . --locked
trutina
```

No root access or configuration required. Run `trutina --snapshot` for a tab-separated list with PSS in KiB, coverage and member PIDs.

| Key | Action |
| --- | --- |
| ↑ ↓ or j k | Select application |
| Enter | Show or hide member PIDs and executables |
| PgUp / PgDn | Scroll through members |
| / | Filter by application name, then Enter to apply |
| Esc | Clear filter and close details |
| s / r | Cycle sort column / reverse order |
| h / w | Toggle history / cycle 5, 30 and 60 minutes |
| q or Ctrl-C | Quit |

PSS divides shared resident pages among their users. Closing an application may free a different amount. RSS counts shared pages in each process. Private sums private clean and dirty memory. SwapPss divides shared swap proportionally. Swap shows ordinary swap when proportional coverage is insufficient.

A tilde marks a partial sum. A question mark means unavailable. The selected row shows PSS coverage. CPU needs two scans and 100% per application represents one logical CPU. RAM used is total minus MemAvailable.

Change compares the current complete total with the oldest sample inside the selected window, which may cover less time during startup. The header shows the actual comparison span for the selected application on terminals at least 64 columns wide. A dash means there is no usable comparison. History shows the observed span, range and a graph scaled to that range. Dots mark gaps. After about five minutes of continuous measurements, history shows a fitted rate in MiB/h. This describes the selected interval, even when it covers less than an hour. “Sustained growth” allows small dips and requires a consistent upward trend across both halves. It cannot establish a leak.

See [architecture and validation](ARCHITECTURE.md) for sampling costs, grouping limitations and test commands.

## License

Trutina is licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`).

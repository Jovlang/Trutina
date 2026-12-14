# Architecture

- `linux.rs` reads procfs in a worker. A bounded channel separates collection from the Crossterm event loop. Scans target one second. Memory refreshes every five seconds or later if busy. The header shows age from scan start. Membership updates between scans, so new members may temporarily lack memory data.
- `account.rs` parses KiB fields and tracks a separate count for each metric. Missing smaps_rollup leaves PSS and private unknown. VmRSS and VmSwap can still supply diagnostics. System CPU uses deltas of the first eight aggregate counters, excluding idle and iowait from busy time. Process tick deltas use the host clock frequency and elapsed monotonic time.
- `desktop.rs` reads top-level application launchers in XDG data directories once at startup, preferring user entries. It uses the unlocalized Name and the first Exec token without running it. Only unique executable paths participate in matching. Shared runtimes, wrappers and ambiguous launchers may need scope information. If several candidate applications share a scope, the scope ID takes precedence. Known browser aliases and Codex package conventions remain fallbacks.
- `group.rs` assigns one key per process. It recognizes systemd app scopes and services in unified cgroups, removes common launcher prefixes and instance suffixes, and avoids common terminal scopes. Known branded executables can override generic desktop labels. Outside scopes, helper arguments, executable paths and ancestry provide evidence. Shared runtimes use an absolute script path when available or a process identity for ambiguous invocations. Missing executable paths generally leave separate rows. A second stat read rejects vanished or changed identities. Cached samples use PID and start tick.
- `state.rs` preserves selection by key. `history.rs` keeps at most 722 entries and one hour per active group. Only fresh memory scans append measurements. Incomplete samples and long gaps break growth observations. A complete membership replacement resets the series. Absent groups are discarded. A least-squares fit uses actual sample times. The hourly rate requires 30 complete samples spanning at least 295 seconds (one sample of tolerance at the five-minute window edge) with no gaps. The sustained growth label additionally requires at least 1 MiB net growth, positive slopes overall and in each half, and an overall R² of at least 0.65. These heuristic thresholds limit sensitivity to small fluctuations and isolated steps. Legitimate cache growth can still qualify. Graph buckets show the last value or a gap.
- `ui.rs` renders Ratatui lines and drops secondary columns as width shrinks. `main.rs` handles terminal lifecycle and the one-shot report.

## Limits

A scan spans time. Hidden PIDs and unreadable stat files cannot contribute to coverage counts. Fast execs, reused PIDs within one clock tick, reparenting, shared scopes, unusual launchers and ambiguous interpreter options can defeat grouping. Multiple instances can share a row. Inspect member PIDs to verify. A surviving helper can mask a restart. History lasts only for the current run.

Application PSS covers mapped resident pages visible to the collector. System used memory also reflects kernel allocations, unmapped cache, reclaimability estimates and inaccessible processes. Rounding and different measurement times also affect totals.

## Validation

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --release`. For a live comparison use `target/release/trutina --snapshot`. Inspect each member's /proc/PID/cgroup and exe, then sum the Pss fields from smaps_rollup promptly.

On one desktop with roughly 440 processes a release memory scan took 139–145 ms. One Brave sample measured 2,519,440 KiB over 43 PIDs against 2,519,443 KiB on immediate reread. Obsidian measured 880,443 KiB over 13 PIDs on both passes. Brave and ChatGPT had separate scopes sharing a Chromium desktop ID. These checks apply only to this workload.

A 12-second pseudo-terminal run exercised filtering, expansion, history, window changes, sorting, resizing and quit. It used 4.3% of one core on average, 5,140 KiB RSS and 3,171 KiB PSS near exit. Short runs include startup and do not establish long-session overhead. Page table walks can cost considerably more on other workloads.

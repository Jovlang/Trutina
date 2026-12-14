# Changelog

## Unreleased

- Use desktop launcher metadata for application names and grouping across installations.
- Show a fitted PSS rate in MiB/h and tolerate small dips during sustained growth.
- Document Git installation and check formatting, Clippy and tests on pushes and pull requests.

- Combine Codex server, helper and mise CLI installations while preserving desktop ownership.
- Show GNOME Software by name and the selected application’s actual change interval in the header.

## 0.1.0

- Group Linux processes into applications and show expandable, searchable rows sorted by PSS.
- Report CPU, memory coverage, private memory, RSS, swap and system utilization.
- Track up to one hour of in-memory PSS history and export one-shot snapshots.

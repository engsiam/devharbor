<div align="center">

<img src="docs/icon-source.png" width="96" alt="DevHarbor" />

# ⚓ DevHarbor

**Which process owns which port? Now you know.**

Ports · Processes · .env · PATH — one small, fast, free developer utility for **Windows, macOS and Linux**.

[![CI](https://github.com/engsiam/devharbor/actions/workflows/ci.yml/badge.svg)](https://github.com/engsiam/devharbor/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/engsiam/devharbor)](https://github.com/engsiam/devharbor/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-teal.svg)](LICENSE)

![DevHarbor ports view](docs/screenshot.png)

</div>

## Why

`EADDRINUSE: port 3000 is already in use` — every developer meets it weekly.
The fix is usually a ritual: `netstat -ano | findstr :3000`, read the PID,
open Task Manager, hunt it down, kill it. DevHarbor turns that ritual into
one screen and one click.

## Features

- **⇄ Ports** — every listening TCP/UDP socket with its owning process.
  Search by port, process or PID; copy the port; **kill the owner** (with a
  confirmation, and it refuses system PIDs and itself).
- **▦ Processes** — all processes with live CPU %, RAM and the ports each
  one holds. Sort by CPU, RAM or name; copy PID; kill.
- **⚿ .env viewer/editor** — open any `.env`, secrets (`API_KEY`, `DATABASE_URL`,
  `TOKEN`, …) are **masked by default** with a reveal toggle. Saving keeps
  your comments and writes a `.bak` backup first.
- **⛏ PATH viewer** — every PATH entry, with **missing folders and duplicates
  flagged** — the silent cause of half of all "command not found" mysteries.
- **Quick actions** — open a terminal at home, copy PID/port/path anywhere.
- **Dark + light theme, English + বাংলা UI**, draggable window.
- **CLI included** — the same core in your terminal:

```bash
devharbor ports 3000     # who owns port 3000?
devharbor ps node        # processes matching "node", with CPU/RAM/ports
devharbor kill 12480     # kill by PID
devharbor env .env       # show .env, secrets masked
devharbor path           # PATH with missing/duplicate flags
```

## Download

Grab the latest from **[Releases](https://github.com/engsiam/devharbor/releases)**:

| OS | File |
| --- | --- |
| Windows | `DevHarbor_*_x64-setup.exe` (or `.msi`) |
| macOS | `DevHarbor_*_universal.dmg` (Apple Silicon + Intel) |
| Linux | `DevHarbor_*_amd64.AppImage` / `.deb` |
| CLI | `devharbor-cli-*` for your platform |

Honest notes: builds are not yet code-signed — Windows SmartScreen may ask
(More info → Run anyway) and macOS needs right-click → Open on first launch.
Some system processes only reveal their owner/name with administrator rights.

## Build from source

```bash
git clone https://github.com/engsiam/devharbor
cd devharbor
npm install
npm run tauri dev      # desktop app
cargo test --workspace # core tests
cargo run -p devharbor-cli -- ports
```

Rust + Tauri 2 + React. Workspace layout: `crates/devharbor-core`
(ports/process/.env/PATH logic, unit-tested parsers for Windows `netstat`,
Linux `ss`/`netstat`, macOS `lsof`), `crates/devharbor-cli`, `src-tauri`
(desktop shell), `src` (UI).

## Roadmap

- [ ] Auto-refresh + port-change notifications
- [ ] Docker container ports
- [ ] Environment variable editor (user/system) on Windows
- [ ] Code signing (SignPath Foundation, like BoltArc)

## Also by INFINISOFT

- ⚡ [BoltArc](https://github.com/engsiam/boltarc) — free open-source archive manager (right-click ZIP, password ZIP, 7z/RAR extract)
- 🧠 [SaaS Builder Skills](https://github.com/engsiam/saas-builder-skills) — Agent Skills for Claude Code / Codex

---

Built by **Md. Shohrab Hossain** / **INFINISOFT TECHNOLOGY** —
[infinisoftech.com](https://infinisoftech.com) ·
[GitHub](https://github.com/engsiam) ·
[LinkedIn](https://www.linkedin.com/in/md-shohrab-hossain-dev)

MIT licensed. No ads, no telemetry. A ⭐ helps other developers find it.

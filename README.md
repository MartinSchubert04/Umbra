# Umbra

[![Escritorio](https://github.com/MartinSchubert04/Umbra/actions/workflows/desktop.yml/badge.svg)](https://github.com/MartinSchubert04/Umbra/actions/workflows/desktop.yml)

Invisible meeting copilot for Windows. Umbra listens to Google Meet, Teams, Zoom, Discord or any
other app, transcribes the call live, spots the questions you get and hands them to Claude Code
over MCP. Claude's answer appears on a small Neovim-styled overlay that screen sharing, recordings
and screenshots can't see.

```
╭ answer  How would you scale this service?                          ╮
│ I'd scale it horizontally behind a load balancer and move the       │
│ session state to Redis, so any instance can take any request.       │
│  - stateless API pods, HPA on p95 latency                           │
│  - read replicas for the hot queries                                │
├ transcript  12 lines                                          clear │
│  2 ▎ ok, let's move to the system design part                       │
│  1 ▎ How would you scale this service?                              │
│ NORMAL ● REC ▁▂▃▅  chrome.exe        deepgram  claude 1.4s  mcp  ◢  │
╰─────────────────────────────────────────────────────────────────────╯
```

## How it works

1. **Capture** with WASAPI: the whole system output, or one app and its child processes (only the
   meeting, without music or notifications), plus your microphone if you want both sides.
2. **Transcribe** with Deepgram nova-3 (streaming, ~300 ms, Spanish + English mixed) or Whisper on
   your PC (nothing leaves the machine).
3. **Detect questions** ("¿cómo…?", "contame…", "walk me through…") or ask by hand with
   `Ctrl+Shift+Enter`.
4. **Push to Claude Code** as a channel event: Claude answers right away with the `answer` tool.
5. **Show** the answer on the overlay, excluded from capture (`WDA_EXCLUDEFROMCAPTURE`), with no
   taskbar button and out of Alt+Tab.

## Install

Download `Umbra-x.y.z-setup.exe` from [Releases](https://github.com/MartinSchubert04/Umbra/releases).
It installs for your user only, without admin rights.

Then open settings (`s` in the window) → **engine** to paste a Deepgram key (or download a Whisper
model), and → **claude** to copy the Claude Code commands.

## Connect Claude Code

Fastest, with a channel (questions are pushed to Claude, no polling):

```powershell
claude mcp add umbra -- "C:\Users\<you>\AppData\Local\Umbra\umbra.exe" --channel
claude --dangerously-load-development-channels server:umbra
```

Or as a plain MCP server (Claude loops `wait` → `answer`):

```powershell
claude mcp add --transport http umbra http://127.0.0.1:47330/mcp --header "Authorization: Bearer <token from settings>"
```

Tools: `wait`, `answer`, `transcript`, `status`.

## Hotkeys

| Keys | Action |
|---|---|
| `Ctrl+Shift+Space` | show / hide |
| `Ctrl+Shift+L` | start / stop listening |
| `Ctrl+Shift+Enter` | ask Claude about what was just said |
| `Ctrl+Shift+X` | click-through on / off |
| `Ctrl+Shift+↑ / ↓` | scroll the answer |

In the window: `i` type a question, `:` commands, `j/k` scroll, `s` settings, `?` help, `q` hide.

## Develop

```powershell
. .\scripts\env.ps1   # libclang for whisper.cpp
npm install
npm run dev
cargo test
```

Tauri 2 + Svelte 5; the core (audio, transcription, MCP) is `crates/umbra-core`, without a UI.
See `CLAUDE.md` and `DESIGN.md`.

Recording a conversation can require the consent of the other people depending on where you
are: check before using it.

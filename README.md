# Umbra

[![Desktop](https://github.com/MartinSchubert04/Umbra/actions/workflows/desktop.yml/badge.svg)](https://github.com/MartinSchubert04/Umbra/actions/workflows/desktop.yml)

Invisible meeting copilot for Windows. Umbra listens to Google Meet, Teams, Zoom, Discord or any
other app, transcribes the call live, spots the questions you get and hands them to Claude Code
over MCP. Claude's answer appears in a small window (dark, with the look of Ethereon's Neovim
theme) that screen sharing, recordings and screenshots can't see.

```
╭──────────────────────────────────────────────╮
│ ◐ Umbra                [● ▂▃▅ Stop]  ⚙  ⇱  – │
│ ┌ ANSWER                         1.4 s    ⧉ ┐ │
│ │ How would you scale this service?         │ │
│ │ Horizontally behind a load balancer, with │ │
│ │ the session state in Redis.               │ │
│ │  • stateless API pods, HPA on p95 latency │ │
│ └───────────────────────────────────────────┘ │
│ ┌ TRANSCRIPT 12                       Clear ┐ │
│ │ ● ok, let's move to the system design     │ │
│ │ ● How would you scale this service?  [Ask]│ │
│ └───────────────────────────────────────────┘ │
│ [ Ask Claude…                      ] [↑ Ask] │
│ (Chrome) (Deepgram) (MCP)                  ◢ │
╰──────────────────────────────────────────────╯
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

## Resources and requirements

Measured on an i5-12600KF (10 cores / 16 threads) with Windows 11, release build:

| | RAM | CPU |
|---|---|---|
| Window open, not listening (Umbra + its WebView2 processes) | ~170 MB private | ~0 % |
| Listening with Deepgram | a few MB more (no model; not measured) | ~0 %; upload 256 kbps per side (~115 MB per hour) |
| Listening with Whisper `tiny` / `base` / `small` | + 230 / 340 / 780 MB | bursts on 8 threads while transcribing, ~0 % in silence |

Whisper time per sentence, from the end of the sentence to the text:

| Model | Download | Per sentence | Average CPU while people talk non-stop |
|---|---|---|---|
| `tiny` | 75 MB | ~0.15 s (rough in Spanish) | ~0.3 cores |
| `base` (recommended) | 142 MB | ~0.3 s | ~0.9 cores |
| `small` | 466 MB | ~1 s | ~3 cores |
| `turbo` | 547 MB | 5–15 s: not usable live on a CPU | |

**Minimum:** Windows 10 1809 or later, 64-bit, a CPU with AVX2 (Intel 2013+, AMD 2015+), 4 GB of
RAM, WebView2 (built into Windows 11). Deepgram needs an internet connection; Whisper doesn't.

**Recommended:** 4+ cores / 8 threads from 2018 on and 8 GB of RAM for Whisper `base`; 6+ cores
and 16 GB for `small`. With Deepgram any PC that runs the meeting app is enough.

## Hotkeys

| Keys | Action |
|---|---|
| `Ctrl+Shift+Space` | show / hide |
| `Ctrl+Shift+L` | start / stop listening |
| `Ctrl+Shift+Enter` | ask Claude about what was just said |
| `Ctrl+Shift+X` | click-through on / off |
| `Ctrl+Shift+↑ / ↓` | scroll the answer |

In the window: `Ctrl+,` opens Settings, `Esc` closes it, `Enter` in the Ask field sends.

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

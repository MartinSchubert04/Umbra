# CLAUDE.md

Umbra: a meeting copilot for Windows. It captures the audio of any meeting app (Meet, Teams, Zoom,
Discord…), transcribes it live, detects the questions and hands them to Claude Code over MCP; the
answer shows on an overlay that screen sharing can't see. Tauri 2 + Svelte 5, with the core in a
separate Rust crate. Same structure and rules as Ethereon.

## Where each decision lives

| Question | File |
|---|---|
| What the user asked for | `docs/spec.md` |
| How the interface should look | `DESIGN.md` |
| What each core module does | header comment of each file in `crates/umbra-core/src/` |

## Commands

```powershell
. .\scripts\env.ps1   # once per terminal: libclang for whisper.cpp's bindgen
npm run dev           # the app with live reload
npm run check         # svelte-check
cargo test            # core tests
cargo run -p umbra-core --example listen [app.exe]   # capture test without UI
cargo run -p umbra-core --release --example transcribe <dir> [secs] [app.exe|system] [model]   # Whisper end to end
cargo run -p umbra-core --release --example wav <dir> <model> <lang> a.wav ...    # Whisper on WAV files, timed
cargo run -p umbra-core --release --example sim <dir> <port>   # MCP without audio: "them: ..." lines on stdin
```

Test audio silently: synthesize speech to a WAV file (System.Speech `SetOutputToWaveFile`) and feed
it with the `wav` example; never play sound on the speakers.

Before calling a change done: `cargo test` and `npm run check` with no errors or warnings.

## Versions: commit, tag and push

Every finished fix or feature (tests and check green) gets published without waiting to be asked:
bump the version, commit, tag, and push `main` and the tag. CI builds the installer from the tag.

- **Which number goes up** (semver, `MAJOR.MINOR.PATCH`):
  - `x.y.Z` (patch): fixes and small tweaks to something that already existed.
  - `x.Y.0` (minor): something new that can be used (an option, a command, a hotkey), without
    breaking anything.
  - `X.0.0` (major): breaks something that already exists (the MCP tools, `config.json` without a
    migration, removing a feature). Ask before bumping it.
- **Where the version lives** (all the same): `apps/desktop/package.json`,
  `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src-tauri/Cargo.toml`,
  `crates/umbra-core/Cargo.toml`, and the `umbra` / `umbra-core` entries in `Cargo.lock` and
  `@umbra/desktop` in `package-lock.json` (careful with blind replacing: other dependencies may
  have the same number).
- **Commit**: `vX.Y.Z: <summary>`, a blank line, and in the body one line per change, in Spanish,
  ending with the version (see `git log`). Tag `vX.Y.Z` on that commit. No `Co-Authored-By`.
- Changes that are neither a fix nor a feature (docs, this file, CI) are committed and pushed
  without a tag.

## Structure

```
crates/umbra-core/src/      core without a UI
  audio.rs                WASAPI: system loopback, one-app loopback (with its child processes), mic
  vad.rs                  energy voice detection (cuts sentences for Whisper)
  stt/deepgram.rs         streaming websocket, partials, sentence assembly, reconnect
  stt/whisper.rs          whisper.cpp per side, hallucination filter
  transcript.rs           finished sentences with a cursor + the sentence in progress
  trigger.rs              is this sentence a question? (es + en, cheap on purpose)
  answer.rs               Ask (question + context) and the answer shown on the overlay
  hub.rs                  ties everything together; the only thing the UI and the MCP use
  mcp.rs                  MCP server (HTTP, hand-written JSON-RPC) + /events for the bridge
  bridge.rs               `umbra.exe --channel`: stdio MCP that pushes questions to Claude Code
  config.rs, secret.rs    config.json; Deepgram key encrypted with DPAPI
  models.rs               Whisper models, downloaded on demand
apps/desktop/src-tauri/   overlay window (window.rs), global hotkeys (hotkeys.rs), tray, commands
apps/desktop/src/         UI: components/, lib/ (state, api, commands, md), styles/
```

## Project rules

- **Latency first.** Nothing on the path audio → transcript → question → Claude → overlay may
  block or batch: audio channels drop instead of queueing, `wait` returns the newest question,
  the overlay renders each `answer` call as it arrives.
- **Invisible means invisible.** Every window is created with `content_protected` (and
  `WS_EX_TOOLWINDOW`, no taskbar button); a new window that skips it is a bug. Nothing shows
  notifications.
- **Tauri commands are thin.** The logic goes in `umbra-core`.
- **One theme: Ethereon's Neovim theme**, as a look only: the app is a normal app (buttons,
  fields, switches), no modal keys. Colors only in `src/styles/theme.css`; components
  have no hardcoded colors. See `DESIGN.md`.
- Docs in English; code comments in Spanish; interface text in English, literal.
- **Updates** (`updater.rs`, like Ethereon): every 5 minutes it checks `latest.json` of the latest
  Release, downloads and verifies it, and installs it silently once Umbra isn't listening. CI signs
  with the `TAURI_SIGNING_PRIVATE_KEY` secret (local copy `~/.tauri/umbra.key`); without it the
  release has no `latest.json`. The channel bridge runs from a copy (`bridge\umbra-channel.exe` in
  the data folder) because the installer kills every `umbra.exe`.
- **whisper.cpp is built by `.cargo/config.toml`**: it forces `/O2` (cmake-rs drops it with MSVC
  and whisper ends up ~8x slower) and fixes the instruction set at AVX2 so the CI installer runs on
  any PC from 2015 on. Don't remove those lines.
- **whisper.cpp needs libclang.** `scripts/env.ps1` sets it (official LLVM if installed, else
  msys2's clang aimed at MSVC). CI uses the LLVM in `windows-latest`.
- **Rust disk space** (as in Ethereon): `--release` only to publish or to test the installer;
  worktrees build with `CARGO_TARGET_DIR` pointing to the main `target/`; `cargo clean` after
  testing a task that compiled, with the test instance closed first.

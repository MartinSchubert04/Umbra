# DESIGN.md

Umbra's design system. Format: [awesome-design-md](https://github.com/VoltAgent/awesome-design-md)
(nine sections), like Ethereon. Read before touching the interface.

## 1. Visual theme and atmosphere

A Neovim window floating over the meeting: one buffer for Claude's answer, one for the transcript,
a statusline and a command line. Nothing else. It has to be readable at a glance while talking,
and it must not look like an app in case someone sees the screen.

- **Density:** high, like an editor. One font size, no cards, no padding beyond what Neovim has.
- **Voice:** literal and lowercase like Neovim's own messages ("listening", "not listening",
  `E: add a Deepgram API key in Settings`).
- **One theme.** Neovim 0.10's default colorscheme. No theme picker.

## 2. Colors and roles

All colors are variables in `apps/desktop/src/styles/theme.css`, named after Neovim's palette
(`--nvim-dark-grey2`…) and mapped to highlight-group roles.

| Variable | Neovim group | Use |
|---|---|---|
| `--normal-bg` | Normal (`NvimDarkGrey2` with `--alpha`) | window background |
| `--float-bg` | NormalFloat (`NvimDarkGrey1`) | floats (settings, help), code blocks |
| `--fg`, `--fg-strong`, `--comment` | Normal, Title, Comment | text |
| `--linenr`, `--separator`, `--cursorline` | LineNr, WinSeparator, CursorLine | buffer chrome |
| `--statusline-bg/fg`, `--statusline-nc-bg` | StatusLine, StatusLineNC | statusline, winbars |
| `--identifier`, `--function`, `--string`, `--todo` | Identifier, Function, String, Todo | accents |
| `--diag-error/warn/ok/info` | Diagnostic* | states |
| `--them`, `--me` | (cyan, green) | sign column per speaker |
| `--mode-normal/insert/command` | (blue, green, yellow) | mode chip |

Opacity (Settings → overlay, 30–100 %) only changes `--alpha` on the background; text never fades.

## 3. Typography

JetBrains Mono Variable for everything, bundled (no network), 13 px, line height 1.45, ligatures
off. Answers are 1 px bigger and brighter (`--fg-strong`): they are what gets read during the call.
No other font, no icon font: glyphs are plain Unicode (`▎ ● ○ ◢ ▁▂▃▅▇`).

## 4. Components

- **Answer pane:** winbar with the question (ellipsis), then the answer rendered by `lib/md.ts`
  (paragraphs, bullets, `code`, **bold**, code blocks). `~` lines when empty, like an empty buffer.
- **Transcript pane:** relative line numbers, `▎` sign in the speaker's color, partial sentence in
  italic comment color. Double click a line to ask Claude about it.
- **Statusline:** mode chip · REC (red, inverted) or idle · level meter · source · fill (errors in
  italic) · click-through · engine · `claude 1.2s` latency · `mcp` (struck through if down) · resize
  grip. The whole bar drags the window.
- **Command line:** messages in NORMAL; `:` commands and `ask>` questions with history (↑ ↓).
- **Float:** rounded 1 px border, title `╭─ name ─`, Esc / q / click outside closes.
- **Check:** `[x]` / `(•)` drawn in text; the whole row is the hit area; focus outline on the row.
- **Tabs (settings):** `role="tablist"`, ← → move between them, active one bold with a 2 px
  underline in `--identifier` (not color alone).
- **Buttons:** plain text in `--identifier`, inverted on hover. Destructive ones (`remove`, `quit`)
  in `--diag-error` and always visible, never hover-only.

## 5. Layout

One frameless window, 460 × 560 by default (minimum 320 × 220), top right of the main monitor,
always on top. Rows: answer (3fr) · separator · transcript (2fr) · statusline (20 px) · command
line (20 px). Floats cover the window with an 8 px margin.

## 5b. Motion

None, like Neovim. The only animated thing is the `claude...` dots while waiting.

## 6. Depth

No shadows. Depth is the float background (`NvimDarkGrey1`) and its border.

## 7. Do's and don'ts

- Do: states with color and text at once (`● REC`, `mcp` struck through, `E:` messages).
- Do: every action reachable from the keyboard (keys, `:` commands, global hotkeys).
- Don't: hardcoded colors in components; a new color is a new variable in `theme.css`.
- Don't: anything that shows outside the window (notifications, taskbar, Alt+Tab).

## 8. Responsive behavior

Down to 320 × 220: winbars and statusline truncate with ellipsis; the source and engine segments
stay; the problem text goes first.

## 9. Agent guide

Before changing the interface: read this file and `styles/theme.css`. `npm run check` with no
warnings. Test with "Hide from screen sharing" off if you need a screenshot: with it on, captures
show what is behind the window.

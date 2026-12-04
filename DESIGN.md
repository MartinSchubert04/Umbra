# DESIGN.md

Umbra's design system. Format: [awesome-design-md](https://github.com/VoltAgent/awesome-design-md)
(nine sections), like Ethereon. Read before touching the interface.

## 1. Visual theme and atmosphere

A normal, small app window with the look of Ethereon's **Neovim theme**: near-black, greys, one
light accent for what matters, thin borders, little radius, everything in JetBrains Mono. It
borrows the editor's *aesthetic*, not its behaviour: there are no modes, no `:` commands, no
`j/k`. Everything is a button, a field or a switch, and the global `Ctrl+Shift` hotkeys work from
any app.

It has to be readable at a glance while talking, so the answer gets the most room and the most
contrast.

- **Density:** compact but comfortable (Ethereon's spacing scaled down for a 460 px window).
- **Voice:** literal sentence case ("Listen", "Waiting for Claude", "Hidden from screen sharing").
- **One theme.** No theme picker.

## 2. Colors and roles

All colors are variables in `apps/desktop/src/styles/theme.css`, copied from Ethereon's
`[data-theme="neovim"]` block.

| Variable | Value | Use |
|---|---|---|
| `--bg` | `#0c0c0c` with `--alpha` | window background (the opacity setting) |
| `--bg-solid` | `#0c0c0c` | Settings panel, code blocks |
| `--panel`, `--panel-2` | `#131313`, `#1b1b1b` | cards; fields, buttons, chips |
| `--line`, `--line-strong` | `#262626`, `#3a3a3a` | borders |
| `--text`, `--text-2`, `--text-3` | `#d4d4d4`, `#9a9a9a`, `#626262` | text, secondary, faint |
| `--accent`, `--accent-ink` | `#d0d0d0`, `#0c0c0c` | primary button (Ask), selected radio, switch on |
| `--danger`, `--warn`, `--ok` | `#e06c75`, `#d9bc6e`, `#98c379` | listening, problems, ready |
| `--them`, `--me` | `#5fb3c6`, `#98c379` | speaker dot in the transcript |

Opacity (Settings → Window, 30–100 %) only changes `--alpha` on the background; text never fades.
With Windows' "reduce transparency" the background is opaque.

## 3. Typography

JetBrains Mono Variable for everything, bundled (no network), 13 px, line height 1.45, ligatures
off. Answers are 13.5 px with line height 1.55. Section labels are 11 px uppercase with +0.06em
tracking (`.section-title`). Icons are Lucide (`@lucide/svelte`), 13–16 px, like Ethereon.

## 4. Components

- **Titlebar** (`Titlebar.svelte`): eclipse logo, "Umbra", an eye-off icon when hidden from
  capture, the **Listen / Stop** button (red with a pulsing dot and a 5-bar level meter while
  listening), then icon buttons: Settings, Click-through, Hide (–, keeps running) and Quit (×,
  red on hover, asks first in **ConfirmQuit**). Drag from any gap.
- **Answer card** (`AnswerCard.svelte`): "ANSWER" label, a chip ("Waiting for Claude",
  "Writing", or the latency), copy button; the question in two faint lines; the answer as light
  markdown (bold brighter, inline code in a bordered pill, code blocks on `--bg-solid`).
- **Transcript card** (`TranscriptCard.svelte`): count and Clear; each line is a colored dot +
  text, with an **Ask** button that appears on hover or focus. Partials are faint italic.
- **Footer** (`Footer.svelte`): the Ask field + primary button (empty asks about what was just
  said), then status chips (source, engine, MCP) or the latest message, the update chip, and the
  resize grip.
- **Settings** (`Settings.svelte`): a panel over everything with Ethereon's collapsible
  **Section** cards (icon, title, summary). Inside: radio lists, **Seg** (segmented control with a
  sliding pill), **Switch**, fields with hints, copyable command boxes. Bottom row: Check for
  updates (left), the version, Quit (right).
- **ConfirmQuit** (`ConfirmQuit.svelte`): a small dialog over a dark scrim before Umbra closes for
  good. Focus starts on Cancel; Esc or a click outside cancels; Quit is `.btn.danger.solid`.
- Buttons: `.btn` (lifts 1 px on hover, sinks on press), `.btn.primary`, `.btn.danger`,
  `.btn.ghost`, `.btn.sm`, `.icon-btn` (`.on` = inverted). Chips: `.chip` (`.ok/.warn/.bad`).

## 5. Layout

```
titlebar      42 px   logo · name · · · [● Listen] ⚙ ⇱ – ×
answer card   3 fr
transcript    2 fr
footer        [ Ask Claude…            ] [↑ Ask]
              chips · · · [Update x.y.z] ◢
```

Default 460 × 620, minimum 360 × 380, remembered position and size. 8 px gutters.

## 5b. Motion

Ethereon's: buttons lift on hover and sink on press, the switch thumb springs, the Seg pill slides,
Settings rises in 220 ms, the listening dot pulses. All off with `prefers-reduced-motion`.

## 6. Depth

Flat: depth comes from surface steps (`--bg` → `--panel` → `--panel-2`) and borders, not shadows.
Only button hover has a faint shadow.

## 7. Do's and don'ts

- Do keep every color in `theme.css`; components have none.
- Do make every action a visible control; hotkeys are shortcuts, never the only way.
- Do keep the window `content_protected` and out of the taskbar and Alt+Tab (see CLAUDE.md).
- Don't bring back modal keys (`:`, `j/k`, NORMAL/INSERT): the look is Neovim, the use is normal.
- Don't add notifications or sounds: the meeting would see or hear them.

## 8. Responsive behavior

The cards share the height 3:2 and scroll inside. At the minimum width the status chips shrink and
the latest message ellipsizes. Hover-only affordances (Ask on a line) are always visible on touch.

## 9. Agent guide

Before changing the UI, read this file and Ethereon's `apps/desktop/src/styles/base.css`: the
shared pieces (`.btn`, `.chip`, `.card`, `Switch`, `Seg`, `Section`) are copies of Ethereon's and
should stay in step with them. Check it with `npm run check` and look at the window (opened with
`UMBRA_DATA_DIR` pointing to a test folder and `hide_from_capture: false`, so a screenshot sees it).

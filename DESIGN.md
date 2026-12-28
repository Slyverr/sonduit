# Sonduit design system

How Sonduit looks, feels and is built. These rules are the source of truth: where a machine can check
them it does (see **Enforced by tests**), and a change that breaks one fixes the code, not the rule.
One screen serves the Android app and the desktop app; the code is in `apps/web/src`.

## Principles

1. **Quiet, compact, consistent.** A utility that lives next to your music and calls, not an
   app that asks for attention. One accent colour, few surfaces, no decoration without a job.
2. **Say it once, say it short.** A label is a word or two, a description is one line. People
   hate long text; so does a 360px screen in French.
3. **The parent owns the layout.** Children never push themselves around with margins; the
   container sets padding and gap for everything inside it.
4. **One value, everywhere.** If two places do the same job (page padding, card padding, tap
   height, section gap) they use the same token, not two similar numbers.
5. **The state is the truth.** Never show an invented state. If the host has not confirmed
   something (connected, allowed), show the neutral state and roll back optimistic UI.
6. **Alive, not busy.** Every tap answers within a frame (press feedback), transitions are short
   and calm, and nothing moves that did not change.
7. **Native feel on Android.** Safe areas respected, content clips at the bars instead of
   scrolling under them, no scrollbars on touch, Back closes the top-most thing first.
8. **Built to be checked.** Rules that can drift are tests, not conventions.

## Brand

| | |
|---|---|
| Mark | Two round-capped strokes forming a wave, **exactly 180° point-symmetric** (the green stroke is the blue one rotated about the centre). |
| Gradient | Linear, left→right, `#36baf4` → `#16b987`, applied in the mark's own coordinate space. |
| Source | `apps/web/src/assets/sonduit-logo.svg` (96×96 viewBox, stroke 5.6). Never rasterise it for in-app use. |

Keep the mark symmetric; if it is ever redrawn, check it by rotating 180° and overlaying.

## Colour

Tokens only; no raw Tailwind palette colours, hex values or `bg-white` in components
(scrims are the exception). Defined in `app.css`, switched with
`data-theme`.

| Token | Dark | Light | Use |
|---|---|---|---|
| `background` | `#090b10` | `#f4f6f9` | Page |
| `card` | `#11151f` | `#ffffff` | Surfaces |
| `muted` / `secondary` | `#181e2c` / `#171d2a` | `#eef2f6` / `#eff3f8` | Tracks, tiles, chips at rest |
| `border` | `#242c3e` | `#d9e1ec` | Hairlines (1px) |
| `foreground` / `muted-foreground` | `#eef2f7` / `#96a3bb` | `#0f172a` / `#506078` | Text / secondary text |
| `primary` | `#38bdf8` | `#0284c7` | The one accent: main action, selection, info |
| `success` | `#34d399` | `#059669` | Live / connected |
| `warning` | `#fbbf24` | `#b45309` | Needs attention |
| `destructive` | `#fb7185` | `#e11d48` | Disconnect, errors, Support heart |

Tinted fills are the token at 10–14% (`bg-primary/12`); borders of tinted surfaces at 25–30%.
A tone is one of `primary | success | warning | danger | muted`, never a free colour.

The theme is **Auto** by default: it follows the system, also while the app is open. Dark and Light in
Settings fix it. No `light-dark()`: old Android WebViews do not have it. Tailwind 4 needs Chrome 111, Safari 16.4 or newer.

### Backgrounds and glass

Plain by default. A background the user chooses (`lib/backdrop.svelte.js`) sets `data-glass` on the page, and
`styles/glass.css` does the rest: cards, bars and the media dock let 34% of it through; dialogs,
sheets and popovers stay solid. The drawn scenes are mixed from the tokens above, so they follow the
theme. A photo gets a layer of `background` over it, thicker the less its lightness suits the theme, so
text stays readable, and is softened once, when it is chosen. No `backdrop-filter`: it halves the frame rate
on phones. Components do not know about any of this: no glass classes in the markup.

## Spacing

One scale. Spacing exists only as **padding** and **gap**.

| Step | rem | px | Typical use |
|---|---|---|---|
| 0 | 0 | 0 | Reset |
| 1 | 0.25 | 4 | Icon↔label, stacked text, segmented control inset |
| 2 | 0.5 | 8 | Controls in a row, chips in a grid, nav bar padding |
| 3 | 0.75 | 12 | Notices, dock card, icon tile ↔ text |
| 4 | 1 | 16 | **Page padding, card padding, section gap** |
| 6 | 1.5 | 24 | Large separation (rare) |

Rules:

- **No margins.** No `m-*`, `mx-auto`, `space-x/y-*`, negative margins, or CSS `margin` (other
  than the `margin: 0` reset). To centre, the *parent* is `flex justify-center`; to separate
  siblings, the parent has `gap`; to inset content, the parent has `padding`.
- **No half steps or odd values** (`gap-1.5`, `p-5`, `pt-7`) and no arbitrary lengths, except
  `env(safe-area-inset-*)` and `var(--token)`.
- **A box has equal padding on all sides** (`p-4`). Only controls with a fixed height
  (button, chip, field, pill) pad horizontally (`h-10 px-3`) and let the height centre the text.
- **Vertical and horizontal use the same value** in the same component: a card that is `p-4`
  does not also have `px-6`.
- Layout tokens (`app.css`): `--page-x` 1rem, `--page-top` (safe area + 0.5rem), `--page-gap`
  1rem, `--nav-h` (measured), `--fab-size` 3.5rem, `--fab-gap` 0.75rem. Every page and floating
  control derives from these; nothing hard-codes its own distance from an edge.

## Type

Inter, `tabular-nums` for any number that updates. Utility classes in `styles/components.css`:

| Class | Size / weight | Use |
|---|---|---|
| `.t-heading` | 16 / 600 | Dialog and sheet titles |
| `.t-title` | 14 / 600 | Card and row titles |
| `.t-sub` | 12 / 400 muted | Descriptions, secondary lines |
| `.t-label` | 12 / 500 muted | Field and group labels |
| `.t-section` | 12 / 600 muted | List section headers |
| `.t-caption` | 11 / 400 muted | Fine print |
| `.t-mono` | mono, tabular | Versions, latency, PINs, IPs |

Three sizes cover almost everything (12, 14, 16). A new size needs a reason.

## Text

Short is a feature. Limits are in characters, apply to **every** locale (translate to fit; do not
widen the box) and are checked by `tests/i18n.test.js`:

| Kind | Max | Example |
|---|---|---|
| Tab label (`nav.*`) | 12 | Devices |
| Label, title, button (default) | 26 | Pair a phone |
| Route endpoint (`live.phone`) | 12 | Phone |
| Row description (`*Desc`, in a row) | 48 | |
| Hint (`*Hint`) | 48 | Tap + and enter the PIN from your PC. |
| Dialog body (`*Body`, `modals.*Desc`) | 110 | One short paragraph |

- A row title is **one line** (`truncate`). A row description is **at most two lines** (`line-clamp-2`)
  and is **always present** in a settings list, so row heights stay even.
- Never put a sentence in a button. Never a colon-ended sentence as a label.
- No jargon in labels; the technical word may live in a description.
- Sentence case. No trailing full stop on labels and titles. Use `·` to join two facts.
- Numbers and units are not translated (`23 ms`, `v0.2.0`).
- New string = all four locales (`en`, `fr`, `es`, `ar`) in the same change, with the same keys and
  placeholders (`{v}`, `{n}`). A key nothing uses is removed.
- Check French and Spanish on a phone. They are about 25% longer than English.
- Support text names no provider; the buttons are built from the funding links in `package.json`.

## Surfaces and components

Markup uses semantic names; the look lives in `styles/components.css` (`@layer components`)
built from tokens with `@apply`. Variants are **data attributes** (`data-tone`, `data-on`,
`data-active`, `data-size`), so Svelte toggles state, never class strings.

| Piece | Class / component | Notes |
|---|---|---|
| Card | `.card` + `.card-pad` / `.card-list` | 16px radius, 1px border, no shadow. `card-pad` = `p-4 gap-4`; `card-list` = rows divided by hairlines |
| Row | `.row` / `SettingRow` | `flex justify-between gap-3 p-4`. Title + description left, control right |
| Whole-row toggle | `SettingRow toggle` | The row is a `<label>`: the tap target is the row, not only the 44px switch. Press state `active:bg-secondary` |
| Text stack | `.text-stack` | Title over description, `gap-1`, `min-w-0` so it truncates |
| Icon tile | `IconTile` / `.tile` | 32 / 36 / 40px, tinted by tone; a picture fills it in place of the icon |
| Channel card | `ChannelCard` | Header (tile, title, route, switch) · level bar + % · expandable controls · full-width footer handle |
| Segmented | `SegmentedControl` / `.seg` | Equal-width items, 32px high, inset 4px |
| Chip | `.chip` | 40px (`lg`); on = tinted primary |
| Pill | `.pill` | 24px, header status / Support |
| Progress ring | `ProgressRing` / `.rim` | 3px rim touching a round 40px button: a light mix of `primary` on faint `primary`, with a still glow while playing (subtle on plain, stronger on glass, clipped inside `.dock-card`) |
| Notice | `Notice` / `.notice` | Tones `info | warning | danger`; inside a page or form, about what is beside it |
| Message | `messages.say()` / `.message` | Same tones; the app speaking, over the end of any page, with a close button |
| Button | `Button` | 40px (`sm` 32px, `lg` 48px, `icon` 32px); `.btn-cta` 44px for a dialog's links; one primary per card at most |
| Dialog / Sheet | `Dialog`, `Sheet` | `p-4 gap-3`/`gap-4`, portaled, close on Back |
| FAB | `Fab` | 56px, bottom-right, `--fab-gap` from nav and edge |
| Nav | `.nav-bar` | 4 tabs, label + icon pill, active = tinted pill |

Do not add one-off colour or size classes in a view when a class above exists; add or extend
the class instead. Views compose; they do not invent.

### Toggles: what is tappable

- **Settings row with a switch → the whole row toggles.** It is the larger, forgiving target
  and is how every platform's own settings work.
- **Channel card (mic, speaker) → only the switch toggles.** The card's main action is
  *expand*, so the body and footer open the controls and the switch stays a deliberate act.
- A control inside a tappable row (button, link) must stop being a `<label>` row.

## Interaction

- **Tap targets**: 40px tall by default. 32px controls (`sm` button, segment) only sit inside padded
  rows; the 44×24 switch always lives in a row-sized target. Small icons get padding, not size.
- **Press feedback on everything tappable**: a small scale on buttons (`active:scale-[0.94]`, 0.98 on
  the CTA), a background step on rows. Hover styles are a bonus, never the only signal.
- **Back** closes, in order: dialog / sheet → returns to Live → leaves. Each open thing is one history
  entry (`lib/back.js`); a new overlay counts itself there.
- **Safe areas**: content scrolls inside a region that clips at the header and the nav; nothing scrolls
  under the system bars. No `position: fixed` inside page content (a transformed ancestor re-anchors
  it); floating UI goes in the shell's `overlay`.
- **No scrollbars** on touch devices.
- **What the app has to say goes through `lib/messages.svelte.js`**: `say(from, list)` with all that part of the
  app says now. The shell shows it above the media card and the tabs, on every tab, and nothing moves to make
  room. A message stays until it is no longer true or is closed; only what needs no action is `brief`.
- **A question is a dialog**, such as the computer asking to connect.
- **What concerns one channel stays in its row**: a short reason takes the place of the route, so
  nothing below moves. Messages are for the link as a whole.

## Phone landscape

A phone held sideways has little height, so the layout changes in one media query in
`styles/layout.css` (touch, landscape, short): the tabs become a side rail with the logo on top and
Support at the bottom, the header row is gone and pages use two columns. Portrait and desktop are
unchanged.

## Desktop, wide window

The desktop app is often tiled or maximised. From 48rem wide, a labelled sidebar (logo, tabs,
Support) replaces the header and bottom tabs, and pages are a centred two-column layout
capped at 60rem. Narrower windows keep the compact layout.

Both columns start on the same line: no heading floats above a card. A paired device is one card built
from the phone's channel rows (switch = permission, slider = this computer's volume for that device).

## Motion

Durations from `lib/motion.js`: fast 140ms, base 200ms, slow 280ms, `cubicOut`. Everything
goes through `dur()` so *reduce motion* is honoured: the system's, or the choice in Settings over it
(`data-motion` on the page, never the media query). What comes and goes in a column uses
`transition:reveal`, which pushes the rest along with it. Animate `translate` / `scale`, never
`transform` on an element Tailwind positions. Use motion for: tab changes, accordions, sheets/dialogs, FAB pop, notices. Not for: static content, idle loops, anything > 300ms (the one
exception: a countdown bar draws each one-second tick over that second, so it does not step).

## Internationalisation

- Four locales: English, Arabic (RTL), French, Spanish. Default = saved choice, else the first language
  in the system's list we support (`pickLocale`: exact tag → base language → closest sibling → English).
- RTL: use logical properties and `rtl:` variants; icons that point (arrows, chevrons) mirror.
- Error messages from the shell and the host are not translated yet.

## How it is put together

| Layer | Where | Rule |
|---|---|---|
| Tokens | `app.css` | Colours and layout variables live here only |
| Classes | `styles/` | `components.css` (look), `layout.css` (frame, landscape, window), `motion.css` |
| Primitives | `lib/components/` | Thin wrappers over the classes |
| Views | `views/`, `modals/` | Compose primitives |
| State | `lib/phone/`, `lib/desktop/` | Views never call the shell or the host directly |
| Outside | `lib/shell.js`, `lib/desktop/api.js` | The only places that talk to Tauri and to the host |

## Enforced by tests

`cd apps/web && bun test tests/`

| Test | Guards |
|---|---|
| `design-rules.test.js` | no margins / `space-*`, spacing scale 0–4 and 6, no CSS margin |
| `i18n.test.js` | same keys and placeholders in all locales, text budgets, no unused or missing key |

## Preferences

- **Fewer, bigger, calmer controls** over many small ones: a single + button, a short "Support" pill
  instead of a banner.
- **Consistency over cleverness.** A fix lands in the system, not in one screen.
- **Real icons, real SVG.** No text arrows, no raster logos; icons mirror in RTL.
- **Nothing dead.** Remove a setting that does nothing instead of explaining it.
- **Honest UI.** Say what the host or the shell has confirmed, nothing more.
- **Feels alive.** Press feedback, quick transitions, no jumps.
- **Respect the phone.** Safe areas, no scrolling under bars, no work when idle, no permission nags.
- **Check it on a device**, in two languages, light and dark, before calling it done.

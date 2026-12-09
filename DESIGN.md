# DESIGN.md — Cohere Transcribe desktop (built system, Spec 3)

> Written from the shipped code (`src/app.rs` theme tokens + `apply_theme`,
> `src/main.rs` viewport), not aspirational. Update this file only by changing
> the code first. Product truth lives in `PRODUCT.md`.

## World

Warm friendly light, one committed world (no dark-mode toggle). The app reads
as paper, not chrome: cream ground, white cards with sand borders, a single
warm-amber accent that does real jobs (primary action, selection, hover).
Recognizable with all text removed: cream cards on sand, one amber button.

## Palette (tokens in `src/app.rs`, applied by `apply_theme` from `main.rs`)

| Token | Value | Used for |
| --- | --- | --- |
| `CREAM` | `#FAF4EA` | app ground (panel fill) |
| `CARD` | `#FFFFFF` | card + inactive widget fill |
| `CARD_HOVER` | `#FBF3E4` | hovered widgets; panel fill while a file is dragged over the window |
| `AMBER` | `#B45309` | primary action fill (with white text), hover/open strokes |
| `AMBER_DARK` | `#92400E` | active stroke, mock-mode warning text |
| `AMBER_TINT` | `#F3D9B8` | active widget fill, text selection |
| `INK` | `#292018` | body text |
| `MUTED` | `#6F5F4C` | secondary text (hints, costs, subtitles) |
| `BORDER` | `#E3D5BE` | card + widget borders |
| `ERROR_TEXT` | `#B3261E` | error text (always paired with words, never colour-alone) |
| `OK_TEXT` | `#27632A` | success/notice text (likewise worded) |

Contrast floor: body and primary-button text pairs ≥ 4.5:1, accent visible
≥ 3:1 on cream — enforced by unit tests (`contrast_ratio` in `src/app.rs`).

## Shape, spacing, type

- Radii: window 12, cards 12, widgets 10, menus 10.
- Spacing: item gaps 10/10, button padding 16×9, window margin 18, card
  inner margin 10, minimum control height 30. Between-group gaps stay ≥ the
  within-group gaps (10 vs 8 around steps).
- Type: egui bundled proportional font (no new dependency). Heading 22,
  body/button 15, small 12.5. Hierarchy by size + colour (bundled face has
  no bold).

## Layout (guided 3-step, Operate mode)

1. **Choose** — hero card: drag-anywhere prompt + "Choose file…", chosen file
   shown selected with a change button, path field with an example hint.
2. **Settings** — labelled rows (Model / Language / Transcript style) with
   fixed-width labels, word-timestamps checkbox, muted cost line
   (download size + approx. RAM) next to it.
3. **Transcribe** — the one primary action: full-width amber button.
   Readiness, repair/download, running stage, and banners live in/above
   this card so the next step is always next to the button.
- Result card (copy + Save .txt/.srt/.vtt) appears only when there is a
  completed job, and the page auto-scrolls to it once.
- "Details and activity log" is a collapsed-by-default disclosure; the log
  sticks to the bottom when open.
- Whole page scrolls as one (`ScrollArea` id "main"); window 780×700
  default, 520×420 minimum — CTA visible in the first viewport at default.

## Voice and interaction rules

- Sentence case, verb-first buttons ("Choose file…", "Copy text",
  "Save .txt"). No emoji or unicode glyphs as icons.
- Errors state the problem **and** the fix, next to where it broke; no
  blame, no "oops". Empty states point at the one next action.
- Status is never colour-alone: banners are worded; disabled primary action
  explains itself on hover (`disabled_reason`).
- Motion budget (emil): nothing animates on keyboard paths; only busy-state
  feedback moves (spinner) plus the drag-hover panel tint. No entrance
  animations.
- Focus indicators are egui defaults, never styled away; Tab order follows
  the visual 3-step order.

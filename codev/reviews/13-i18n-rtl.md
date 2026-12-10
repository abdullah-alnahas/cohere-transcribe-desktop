# Review 13 — UI Internationalization (EN/AR/TR) and RTL

## What was built
- New `src/i18n.rs` (bin module): `Strings` (72 fields) with complete EN/AR/TR authored tables, `UiLang::{En,Ar,Tr}`, `from_env()` reading `COHERE_TRANSCRIBE_UI_LANG` (case-insensitive), pure `parse_lang`, `is_rtl()` (ar only), `label()`. A documented single-pass `fill()` substitutes `{model}/{path}/{error}/...` templates. No runtime case mapping anywhere (Turkish İ trap avoided by authored literals).
- `src/app.rs`: every render literal, notice, error, dialog filter, placeholder and disabled-reason now comes from the table; first Options row is the interface-language selector (English/العربية/Türkçe popup, busy-disabled like other rows, in-memory only). Elapsed/remaining/stage labels localized in the view (`progress.rs` lib untouched, EN output byte-identical).
- `src/main.rs`: titlebar title + path placeholder from startup strings. `src/text_input.rs`: `set_placeholder()` so the placeholder follows a runtime switch.

## RTL approach
Arabic mirrors via `flex_row_reverse()` (verified in vendored gpui 0.3 `styled.rs`) + `text_right()`: titlebar (title right, window buttons left), header, step titles, file row, accordion headers (chevron ◂), dropdown rows/popups (checkmark mirrors right), progress row + bar fill grows from the right, result button row. Transcript body stays logical (cosmic-text shapes/bidi natively); only block alignment follows direction. Scrollbars stay right per spec.

## Deliberately untranslated
Brand "Cohere Transcribe"; Nano/Full + sizes + model dir names; ASR language codes (only the "Auto-detect" label translates, AC4); extensions txt/srt/vtt; GB/RAM figures; `ffmpeg` + env-var name in the mock banner; lib error text and all user content.

## Evidence
- Gate re-run by main agent: fmt/clippy/shear exit 0, `cargo test` 101 passed (95 + 6 new i18n tests: table completeness 72×3, placeholder parity, RTL mapping, env parsing, fill).
- Release rebuilt (41.5 MB).
- Xvfb click-through (mock mode, Arabic mock transcript), screenshots in `codev/resources/`: `i18n-ar-initial.png` (mirrored chrome, banner with embedded LTR env var correct), `i18n-ar-running.png` (progress grows from right, "جارٍ التفريغ النصي... (3 ثانية مضت)", Cancel mirrored left), `i18n-ar-result.png` (joined RTL transcript, mirrored save/copy row), `i18n-ar-langpopup.png` (selected العربية with right-side ✓). Runtime switch to Türkçe verified live: `i18n-tr-options.png` (dönüştürün, hiçbir şey, Arayüz dili; İ/ş/ğ correct, LTR restored instantly).
- AC4: ASR dropdown untouched by UI language (labels only localized); mock run completed in ar.

## Deviations / notes
- Choice is in-memory only (spec decision); persistence is future work.
- Arabic `transcribed_from` reads "نُسخ من" (copied from) rather than "تم التفريغ من" — understandable, could be polished later.
- The spec's "live panel" AC3 wording is moot: the live panel was removed in the Spec 12 fix batch per user request.

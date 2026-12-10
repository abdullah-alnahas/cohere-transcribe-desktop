# Embedded fonts (Spec 16)

These fonts are embedded in the binary via `include_bytes!` for the UI
(Latin + Arabic). Inter and Noto Sans Arabic are licensed under the SIL
Open Font License 1.1; the full license texts accompany them in this
directory, as the OFL requires.

| File | Family | Use | License |
| --- | --- | --- | --- |
| `Inter-Regular.ttf` | Inter | UI body text | `OFL-Inter.txt` |
| `Inter-Medium.ttf` | Inter | Buttons and labels | `OFL-Inter.txt` |
| `Inter-SemiBold.ttf` | Inter | Small headings (e.g. the settings popover title) | `OFL-Inter.txt` |
| `Inter-Bold.ttf` | Inter | Headings | `OFL-Inter.txt` |
| `NotoSansArabic-Regular.ttf` | Noto Sans Arabic | Arabic fallback, body text | `OFL-NotoSansArabic.txt` |
| `NotoSansArabic-Medium.ttf` | Noto Sans Arabic | Arabic fallback, buttons and labels | `OFL-NotoSansArabic.txt` |
| `NotoSansArabic-Bold.ttf` | Noto Sans Arabic | Arabic fallback, headings | `OFL-NotoSansArabic.txt` |
| `IBMPlexSansArabic-Regular.ttf` | IBM Plex Sans Arabic | Kept for the lib `textshape` module (`src/textshape.rs`), which embeds it for its shaping face; not part of the UI font set (`FONT_FILES` in `src/app.rs`) | `OFL-IBMPlexSansArabic.txt` |

Sources: https://github.com/google/fonts (ofl/inter, ofl/notosansarabic,
ofl/ibmplexsansarabic).

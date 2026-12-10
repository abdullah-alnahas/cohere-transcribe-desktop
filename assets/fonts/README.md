# Embedded fonts (Spec 10)

These fonts are embedded in the binary via `include_bytes!` for the UI
(Latin + Arabic). Both are licensed under the SIL Open Font License 1.1;
the full license texts accompany them in this directory, as the OFL requires.

| File | Family | Use | License |
| --- | --- | --- | --- |
| `ReadexPro-Regular.ttf` | Readex Pro | UI body (Latin + basic Arabic glyphs) | `OFL-ReadexPro.txt` |
| `ReadexPro-Medium.ttf` | Readex Pro | Buttons | `OFL-ReadexPro.txt` |
| `ReadexPro-Bold.ttf` | Readex Pro | Headings | `OFL-ReadexPro.txt` |
| `IBMPlexSansArabic-Regular.ttf` | IBM Plex Sans Arabic | Arabic fallback + the shaping face used by `src/textshape.rs` (full presentation-form coverage) | `OFL-IBMPlexSansArabic.txt` |

Sources: https://github.com/google/fonts (ofl/readexpro, ofl/ibmplexsansarabic).

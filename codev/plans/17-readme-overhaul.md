# Plan 17

1. Spec + plan committed (this step).
2. Wait for Spec 16 verification; capture fresh screenshots on Xvfb:
   EN initial (hero), AR result (RTL), EN running (progress+ETA).
   Downscale/compress <300 KB → assets/screenshots/hero-en.png,
   arabic-rtl.png, running.png. Logo: assets/icon/icon.png.
3. Verify facts: cargo test count; grep workflow apt line; store.rs
   cache paths; download.rs model sizes; domain.rs language list +
   MEDIA_EXTENSIONS; env vars in code.
4. Write README.md (~250-400 lines) + CONTRIBUTING.md.
5. Link-check script (relative paths exist), markdown sanity.
6. Review 17, tick ACs, commit (docs-only, --no-verify ok except
   screenshots are binary assets — still docs commit).

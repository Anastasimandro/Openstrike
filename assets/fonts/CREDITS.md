# Fonts

## Rajdhani-Regular.ttf

- Family: **Rajdhani** (Regular), by Indian Type Foundry.
- Licence: **SIL Open Font License 1.1** (`OFL.txt`, full text next to the font).
  The OFL allows bundling and redistribution inside a GPLv3 program (the font is
  not linked into the code and keeps its own licence file).
- Chosen by `sistemas/07_HUD_MENUS_AJUSTES.md` §1: a condensed, warm-palette
  interface face that stays readable at 1280×720 and lower.
- Source (fixed URL, downloaded once and committed; CI never downloads it):
  `https://github.com/google/fonts/raw/main/ofl/rajdhani/Rajdhani-Regular.ttf`
- SHA-256 of the committed file:
  `6e1fc228a8318251a6e569502ec57bac1e4656c582f92f59ccecc4688e039b98`
- Read by `crates/openstrike/src/renderer/text.rs` (`FONT_PATH`,
  `FONT_POINT_SIZE`). A missing or renamed file is not fatal: the renderer
  warns and text becomes a no-op (task `7a-1`).

## Rajdhani-Bold.ttf

- Family: **Rajdhani** (Bold), by Indian Type Foundry; same licence as the
  Regular (`OFL.txt`, SIL Open Font License 1.1).
- Used for the large HUD figures (health, armour, magazine).
- Source: the Rajdhani family download of Google Fonts
  (`https://fonts.google.com/specimen/Rajdhani`), committed once; CI never
  downloads it.
- SHA-256 of the committed file:
  `0e2754864bf70da4f279189b713026551927c0c10258ff6dd431ff71fd6c8dd0`
- Read by `crates/openstrike/src/renderer/text.rs` (`FONT_BOLD_PATH`,
  `FONT_LARGE_POINT_SIZE`). A missing file is not fatal: the large figures
  become a no-op and the rest of the HUD still draws.

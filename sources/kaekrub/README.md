# แก้ครับ · KaeKrub

<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/ai.storyteller.pdfcraft.png" width="128" height="128" alt="ไอคอนแก้ครับ: ตัว ก แก้วสีทองบนพื้นสีแดง">
</p>

**แก้ครับ (KaeKrub)** คือโปรแกรมอ่านและแก้ไข PDF ภาษาไทยและภาษาอังกฤษ ใช้งานฟรีทั้งบนเว็บและบนเครื่อง (Windows, macOS, Linux)
เป็นส่วนหนึ่งของ [KrubOffice](https://kruboffice.app/) ร่วมกับเขียนครับ (KhianKrub), คิดครับ (KhitKrub) และพูดครับ (PhutKrub)

KaeKrub is a free PDF reader and editor for Thai and English, on the web and on Windows, macOS and Linux. It is part of
[KrubOffice](https://github.com/chanonss/kruboffice-desktop), beside KhianKrub, KhitKrub and PhutKrub.

This is Chanon Sarasuk's fork of [PdfCraft](https://github.com/storytold/pdfcraft) by the ArtCraft team (MIT OR
Apache-2.0), kept for a Thai-speaking audience. KaeKrub is not an ArtCraft product and is not affiliated with Adobe.
What differs from PdfCraft is in [FORK-CHANGES.md](FORK-CHANGES.md); the files in `docs/` are PdfCraft's own notes.

## Build

```bash
cargo run --release -p pdfcraft
```

The Thai fonts and the Thai interface come from two folders made by `packaging/kaekrub/inputs.sh`, given to the build as
`CRAFT_FONTS_DIR` and `CRAFT_I18N_DIR`. Text recognition (Scan & OCR) needs its models: `cargo xtask models`.

## Licence

MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). Fonts, icons and models are credited in
[ATTRIBUTION.md](ATTRIBUTION.md) and [NOTICE](NOTICE).

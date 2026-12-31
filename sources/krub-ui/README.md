# krub-ui

The user interface code that KhianKrub, KhitKrub, PhutKrub and KaeKrub share. The program folders beside this one use it by path.

| Crate | What |
|---|---|
| `krub-icons` | Icons, the shared File menu and floating panels, side panel parts (tabs, headings, pills, fields) and theme kit |
| `krub-glass` | Floating glass windows, frosted chrome, transparency settings and animations |
| `krub-mac-menu` | Native macOS menu bar in the app's interface language |
| `krub-open-files` | One-window-per-file coordination across running copies of an app |
| `krub-chart-format` | How a chart's parts look; no user interface |
| `krub-qr` | QR code pictures; no user interface |

The apps differ only in settings: KhianKrub turns on the `krub-icons` feature `egui-036` (it runs egui 0.36, the others
0.37), and KhitKrub uses `drawingml-khit` with the default features off (its own revision of the standard shapes).
`./check.sh` runs the checks for all of them.

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`); the icons and fonts it draws from are in `ATTRIBUTION.md`.

# Floating glass side panels: plan (KhianKrub first)

The owner approved the draft on 2026-12-23 ("เริ่มที่เขียนครับ"): KhianKrub first, to try, on its own
branch. PhutKrub and KhitKrub follow only after the owner approves this one.

## Branch
- `ui/floating-panels` from the latest KhianKrub main, and the same branch name in `krub-ui` for the
  shared parts. Both pushed to the private repositories.
- Merged into the main lines and put on beta on 2026-12-23 (owner). Still no tag, release or production deploy.

## Look
- Both side panels float over the canvas: 8 pt to the window's outer edge, 8 below the ribbon, 8 above
  the status bar. The 8 is the same constant as the first ribbon capsule's x, so they stay equal.
  Radius 16, width 280, 1 pt hairline, soft shadow, thin top highlight. Swapping sides and the startup
  settings keep working.
- The status bar becomes full width, below the panels.
- Glass: one shared recipe for the ribbon and the panels: blurred content underneath and a tint, driven
  by the existing transparency setting (one slider for both, renamed to cover toolbar and side panels,
  Thai and English; the saved value and the 50% default stay). In the draft: tint opacity 0.30 + 0.70 x
  value, blur about 24 pt, saturation about 1.7; at 100% solid, no blur. Light tint about (246,248,251),
  dark (32,35,42). Panel controls (fields, pills, lists) keep their solid surfaces; muted text on glass
  uses the normal text colour. Text stays readable at the clearest setting over dark, bright and busy
  content: check contrast and raise the minimum tint if needed.
- Clipboard, header/footer and every other pane that uses these panel slots floats the same way. The
  ribbon's own layout doesn't change.

## Behaviour
- The canvas runs under the panels and gets left/right insets, as it gets a top inset today. At normal
  zoom the page is centred in the clear middle and not covered; content goes under a panel only when it
  is wider than the clear middle. Fit-to-width uses the clear middle.
- Zoomed in, extra sideways scroll lets every page edge be brought out from under a panel.
  Scroll-to-caret, find results, comments and object selection stop inside the clear area. Rulers and
  scroll bars stay in the clear area. Content shows sharp in the 8 pt gaps.
- A panel takes clicks, wheel and drags; nothing passes through. The gap belongs to the canvas.
- Small windows: where both panels leave too little room, keep today's rule for under 900 wide and
  propose the rest.
- Slide: showing or hiding slides the panel past its edge in about 0.28 s with ease-out while the page
  re-centres smoothly, with no re-layout per frame that makes it stutter. It follows the Animation
  effects setting (system/on/off); off means instant.

## Blur
- Works at every zoom up to 500%: only the visible area is blurred, so it no longer drops out on large
  pages, and it is a recognisable blur at 400%, not a flat wash. Pictures, tables, highlights and page
  edges show in it. The approach must be able to serve PhutKrub and KhitKrub later.
- Measure frame time before and after in a release build: scrolling and zooming at 100% and 400%, a long
  document with pictures, at 2x. Target 60 fps with no visible stutter. Automatic tint-only fallback
  when the blur can't be made or is too slow.
- The wasm target still compiles (`cargo check` only).

## Checks
- Tests first for insets, centring, scroll limits, scroll-to-caret, hit-testing in panel and gap, slide
  states, animation off, and the setting at 0/50/100. The UI and engine suites once at the end, compared
  with main (3608 passed, 3 failed). No test is weakened; only those that assert the old docked position
  change.
- Thai screenshots in `ui-experiments/floating-panels-shots/`: 100% and 400%, light and dark, at
  0/50/100, one panel, no panel, both, small window; each compared by eye with this plan.
- Built into `~/Applications/KrubOffice-floating/KhianKrub.app`, leaving open apps alone.
- Commit and push after each working step.

# Round 2: narrow windows, PhutKrub and KhitKrub

The owner tried KhianKrub on 2026-12-23: "Agree with the left panel … Proceed to the other two apps."
Branch `ui/floating-panels` in every repository, pushed; merged into the main lines on 2026-12-23.

## KhianKrub, narrow windows
- When the window is too narrow for both panels beside a page at 100% (from 900 up to that width), the
  left panel closes by itself with the slide. It comes back when the window is wide enough again, but
  only if it was closed automatically. Opened by hand in a narrow window, it stays open until it is
  closed or the window goes wide and narrow again. Real panel and page widths, with a little slack so it
  doesn't flicker at the edge. With swapped sides, Navigation is still the one that closes. The
  automatic state is never saved as the person's setting.

## PhutKrub
- Both panels float (left thumbnails stay resizable 150-420, default 236; also outline and masters).
  Real blur under the ribbon and the panels through the shared code, replacing the see-through-but-sharp
  ribbon. The slide is centred and fitted in the clear middle; at high zoom every slide edge can be
  scrolled out. Status bar full width; the notes pane keeps clear of the panels. Selection handles and
  guides stay usable near panels. Slide show is unaffected. The same narrow-window rule for the
  thumbnails panel. An animation setting if there is none, with KhianKrub's wording.

## KhitKrub
- Right panel only: 8 pt below the formula bar, 8 from the right edge, 8 above the sheet tabs. The grid
  runs under it at every zoom, blurred beneath, sharp in the gap. Ribbon and formula bar become the same
  glass, with cells blurred under them when scrolled; column headers stay below the formula bar,
  readable. The transparency slider goes into Options with the same name, range and default. The last
  columns, active cell, fill handle, find results, autofilter buttons and charts can always be scrolled
  or are scrolled clear of the panel. The vertical scroll bar stays reachable and row numbers are never
  covered, including right-to-left sheets. Frozen panes, split view, page break preview and page layout
  must work. Copying, printing and PDF are unaffected.

## All
- The slider covers ribbon and panels; same slide timing; tint-only fallback; hit-testing as in
  KhianKrub; behaviour at 0/50/100. Shared pieces go in krub-ui once.
- Tests first for changed behaviour; each app's suites once at the end against its main line (Khian
  3625/3 on this branch, Khit 4377/15, Phut 2516/1); re-run only failures. Release frame times at normal
  and high zoom (5,000-row coloured sheet, picture slides), target 60 fps; `cargo check` for wasm. Thai
  screenshots, light and dark, checked by eye, in `ui-experiments/floating-panels-shots/`.
- Apps into `~/Applications/KrubOffice-floating2/`, leaving open apps alone.

## Test copies: one folder, the newest only (owner, 2026-12-23)
"Can we not keep the previous app test? Keep the latest one only."
- The test apps live in `~/Applications/KrubOffice-test/`, always holding only the newest three.
- Build into `KrubOffice-test.new` beside it, check that each app is signed and opens, then replace the old
  folder. Never while one of the apps is running from it: say so and wait.

# winit 0.30.13 + KrubOffice DPIFLICK.1

This is winit 0.30.13 as published on crates.io, plus one fix of ours, used through
`[patch.crates-io]` in the workspace `Cargo.toml`. `DPIFLICK.patch` is the whole change.

DPIFLICK.1 (2026-12-16, user report on Windows): with two monitors at different Scale settings,
dragging the window across the seam made it flicker and bounce. winit's `WM_DPICHANGED` handler
moves the window by the cursor and then nudges it onto the monitor with the new DPI. On Windows 11
24H2 that nudge misfires and pushes the window back onto the old monitor, so the DPI changes again
and again (winit issue #4041; a fix is proposed upstream in #4119, not merged). Windows 11 already
keeps the window under the cursor, so on build 22000 and later the window now goes where Windows
suggests, at winit's computed size. Windows 10 keeps winit's corrections.

Changed files: `src/platform_impl/windows/event_loop.rs`, `src/platform_impl/windows/dark_mode.rs`
(the build number is shared). Drop this copy once a winit release has the fix.

# craft-print (craft-libs d27646a) + KhianKrub PRINTLAND.1

This is `crates/print` of storytold/craft-libs at d27646a5f7c8b4fc85d9dd3213b8c88b58e0088d (MIT OR
Apache-2.0), plus one fix of ours. `PRINTLAND.patch` is the whole change to `src/`; `Cargo.toml` only spells
out what it took from the craft-libs workspace.

PRINTLAND.1 (2026-12-23, user report on Windows): a landscape A4 document printed at about 69 % on A4
paper, off centre, while its exported PDF printed at full size. .NET's `PageSettings.PrintableArea` is
always given for upright paper, so the landscape sheet was shrunk to the width of a portrait page.

- `src/windows_print.ps1`: the printable area is turned to match the page, and a sheet of the paper's own
  size prints at 100 % (as in Word; it was also shrunk 3-4 % in portrait). Only sheets the paper can't
  hold are shrunk.
- `src/lib.rs` `windows_outcome`: a job the spooler took is reported as sent even if PowerShell ends with an
  error afterwards ("Print failed: spooled 1 sheet(s)").

Newer craft-libs replaced the script with a native XPS backend; drop this copy when we move to it.

#!/usr/bin/env bash
# Format, clippy and tests against every egui and shape library the apps use.
set -euo pipefail
cd "$(dirname "$0")"
cargo fmt --all --check
echo "== PhutKrub (egui 0.37)"
cargo clippy -q --workspace --all-targets -- -D warnings
cargo test -q --workspace
echo "== KhitKrub (egui 0.37, its own shapes)"
cargo clippy -q -p krub-icons --all-targets --no-default-features --features drawingml-khit -- -D warnings
cargo test -q -p krub-icons --no-default-features --features drawingml-khit
echo "== KhianKrub (egui 0.36)"
# The same crates in a workspace without the egui 0.37 patch, with its own lock file.
w=target/egui-036
mkdir -p "$w"
rsync -a --delete crates "$w/"
cp rustfmt.toml clippy.toml "$w/"
sed '/^# The egui KhitKrub/,$d' Cargo.toml | sed 's/">=0.36, <0.38"/"0.36"/' >"$w/Cargo.toml"
[ -f egui-036.lock ] && cp egui-036.lock "$w/Cargo.lock"
(cd "$w" && cargo clippy -q --workspace --all-targets --features krub-icons/egui-036 -- -D warnings \
  && cargo test -q --workspace --features krub-icons/egui-036)
cp "$w/Cargo.lock" egui-036.lock

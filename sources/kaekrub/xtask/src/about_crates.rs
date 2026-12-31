//! KaeKrub: the Rust libraries the About dialog lists (About ▸ Licences ▸ Program libraries).
//!
//! `cargo xtask about-crates` asks `cargo metadata` which packages the shipped programs link: the web app
//! (pdfcraft-web for wasm32) and the desktop app (pdfcraft for Windows, macOS and Linux), following normal
//! dependencies only (build scripts and dev-dependencies never reach the user). It writes
//!
//! - `crates/ui-egui/src/dialogs/about/crates.txt`: name, version, licence and repository of every third-party
//!   package they link, which the dialog includes;
//! - `crates/ui-egui/src/dialogs/about/crates-other.txt`: every other Cargo.lock package (workspace members, and
//!   packages only build scripts, tests or other platforms use), so a test can check the two files cover
//!   Cargo.lock exactly and a new or updated crate fails it until this is run again.
//!
//! `--check` fails instead of writing when a file is out of date.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The shipped programs: (package, target).
const PROGRAMS: &[(&str, &str)] = &[
    ("pdfcraft-web", "wasm32-unknown-unknown"),
    ("pdfcraft", "x86_64-pc-windows-msvc"),
    ("pdfcraft", "aarch64-pc-windows-msvc"),
    ("pdfcraft", "aarch64-apple-darwin"),
    ("pdfcraft", "x86_64-apple-darwin"),
    ("pdfcraft", "x86_64-unknown-linux-gnu"),
    ("pdfcraft", "aarch64-unknown-linux-gnu"),
];

const SHIPPED: &str = "crates/ui-egui/src/dialogs/about/crates.txt";
const OTHER: &str = "crates/ui-egui/src/dialogs/about/crates-other.txt";

#[derive(Clone)]
struct Package {
    name: String,
    version: String,
    licence: String,
    repository: String,
}

pub fn run(args: &[String]) -> Result<()> {
    let check = match args {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => bail!("usage: cargo xtask about-crates [--check]"),
    };
    let root = crate::gates::root();
    let mut shipped: BTreeMap<(String, String), Package> = BTreeMap::new();
    let mut workspace: BTreeSet<String> = BTreeSet::new();
    let mut all: BTreeSet<(String, String)> = BTreeSet::new();
    for (program, target) in PROGRAMS {
        let meta = metadata(&root, target)?;
        let packages: BTreeMap<&str, &Value> =
            meta["packages"].as_array().context("packages")?.iter().filter_map(|p| Some((p["id"].as_str()?, p))).collect();
        let members: BTreeSet<&str> = meta["workspace_members"].as_array().context("workspace_members")?.iter().filter_map(Value::as_str).collect();
        for id in &members {
            if let Some(p) = packages.get(id) {
                workspace.insert(text(p, "name"));
            }
        }
        let nodes: BTreeMap<&str, &Value> =
            meta["resolve"]["nodes"].as_array().context("resolve")?.iter().filter_map(|n| Some((n["id"].as_str()?, n))).collect();
        let start = members
            .iter()
            .find(|id| packages.get(**id).is_some_and(|p| p["name"] == *program))
            .with_context(|| format!("{program} not in the workspace"))?;
        let mut stack = vec![*start];
        let mut seen = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            if let Some(p) = packages.get(id)
                && !members.contains(id)
            {
                let licence = p["license"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| p["license_file"].as_str().map_or_else(|| "see the package".to_owned(), |f| format!("see {}", file_name(f))));
                let package = Package { name: text(p, "name"), version: text(p, "version"), licence, repository: text(p, "repository") };
                shipped.insert((package.name.clone(), package.version.clone()), package);
            }
            let Some(node) = nodes.get(id) else { continue };
            for dep in node["deps"].as_array().into_iter().flatten() {
                let normal = dep["dep_kinds"].as_array().into_iter().flatten().any(|k| k["kind"].is_null());
                if normal && let Some(pkg) = dep["pkg"].as_str() {
                    stack.push(pkg);
                }
            }
        }
    }
    // Every package Cargo.lock holds, whatever platform it is for.
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).context("reading Cargo.lock")?;
    let mut name = None;
    let mut package = false;
    for line in lock.lines() {
        // Only `[[package]]` tables: `[[patch.unused]]` names patches nothing uses.
        if line.starts_with('[') {
            package = line == "[[package]]";
            name = None;
        } else if !package {
            continue;
        } else if let Some(n) = line.strip_prefix("name = ") {
            name = Some(n.trim_matches('"').to_owned());
        } else if let Some(v) = line.strip_prefix("version = ")
            && let Some(n) = name.take()
        {
            all.insert((n, v.trim_matches('"').to_owned()));
        }
    }
    let mut out = String::from(
        "# Generated by `cargo xtask about-crates`; do not edit. The third-party packages the shipped programs link\n# (pdfcraft-web on wasm32, pdfcraft on Windows, macOS and Linux): name, version, licence, repository.\n",
    );
    for p in shipped.values() {
        out.push_str(&format!("{}\t{}\t{}\t{}\n", p.name, p.version, clean(&p.licence), clean(&p.repository)));
    }
    let mut other = String::from(
        "# Generated by `cargo xtask about-crates`; do not edit. The Cargo.lock packages the About dialog does not list:\n# workspace members, and packages only build scripts, tests or other platforms use. name, version, why.\n",
    );
    for (name, version) in &all {
        if shipped.contains_key(&(name.clone(), version.clone())) {
            continue;
        }
        let why = if workspace.contains(name) { "workspace" } else { "not shipped" };
        other.push_str(&format!("{name}\t{version}\t{why}\n"));
    }
    for (path, text) in [(SHIPPED, &out), (OTHER, &other)] {
        let path = root.join(path);
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        if old == *text {
            continue;
        }
        if check {
            bail!("{} is out of date: run `cargo xtask about-crates`", path.display());
        }
        std::fs::create_dir_all(path.parent().context("parent")?)?;
        std::fs::write(&path, text)?;
        println!("wrote {}", path.display());
    }
    println!("about-crates: {} shipped packages, {} others", shipped.len(), all.len() - shipped.len());
    Ok(())
}

fn metadata(root: &Path, target: &str) -> Result<Value> {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", target])
        .output()
        .context("running cargo metadata")?;
    if !out.status.success() {
        bail!("cargo metadata --filter-platform {target}: {}", String::from_utf8_lossy(&out.stderr));
    }
    serde_json::from_slice(&out.stdout).context("parsing cargo metadata")
}

fn text(p: &Value, key: &str) -> String {
    p[key].as_str().unwrap_or_default().to_owned()
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// One TSV cell: no tabs or line breaks.
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

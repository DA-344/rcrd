//! Updates the generated Python files (`_rcrd.pyi`, `enums.py`, ...) when the
//! Rust definitions they come from change.
//!
//! The generator in `src/python/stubs.rs` needs the compiled crate: the models
//! are registered by macros, and the docstrings are read from the real Python
//! classes. A build script runs before the crate is compiled, so this one
//! builds and runs the generator with a nested cargo, in `target/stubs`.
//!
//! The script runs after every change in `src`, but the generator only runs if
//! a file it depends on changed: anything in `src/python`, or a file that
//! declares models, enums or flags. It never fails the build.
//!
//! It is skipped outside of a git checkout of this repository, without the
//! `python` feature, if `CI`, `GITHUB_ACTIONS` or `RCRD_SKIP_STUBS` is set.

use std::collections::hash_map::DefaultHasher;
use std::env;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The files written by the generator, in `python/rcrd`.
const GENERATED: &[&str] = &["_rcrd.pyi", "enums.py", "_events.py", "_component_types.py"];

/// The macros that make a Rust definition available in Python.
const MACROS: &[&str] = &[
    "api_model",
    "attachable",
    "child_model",
    "component_model",
    "received_model",
    "int_enum!",
    "string_enum!",
    "flags!",
];

/// Updates the generated files if they are out of date.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-env-changed=RCRD_SKIP_STUBS");

    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    // Cargo checks out git dependencies in its home directory, which must not be modified.
    let is_dependency = env::var_os("CARGO_HOME").is_some_and(|home| root.starts_with(home));
    // maturin-action does not pass `CI` to its Docker containers, only `GITHUB_ACTIONS`.
    let skipped = [
        "RCRD_SKIP_STUBS",
        "RCRD_WRITE_STUBS",
        "CI",
        "GITHUB_ACTIONS",
    ]
    .iter()
    .any(|name| env::var_os(name).is_some());
    if skipped
        || is_dependency
        || env::var_os("CARGO_FEATURE_PYTHON").is_none()
        || !root.join(".git").exists()
    {
        return;
    }

    let target = root.join("target").join("stubs");
    let stamp = target.join("fingerprint");
    if fs::read_to_string(&stamp).is_ok_and(|previous| previous == fingerprint(&root)) {
        return;
    }
    match generate(&root, &target) {
        // The generated files are part of the fingerprint, so it is computed again.
        Ok(()) => drop(fs::write(&stamp, fingerprint(&root))),
        Err(message) => message
            .lines()
            .for_each(|line| println!("cargo::warning={line}")),
    }
}

/// Returns a hash of the files the generator depends on and of the files it writes.
fn fingerprint(root: &Path) -> String {
    let src = root.join("src");
    let mut sources = Vec::new();
    rust_files(&src, &mut sources);
    sources.sort();
    let mut hasher = DefaultHasher::new();
    for path in sources {
        let text = fs::read_to_string(&path).unwrap_or_default();
        if path.starts_with(src.join("python")) || MACROS.iter().any(|name| text.contains(name)) {
            path.strip_prefix(root).unwrap_or(&path).hash(&mut hasher);
            text.hash(&mut hasher);
        }
    }
    for name in GENERATED {
        fs::read(root.join("python").join("rcrd").join(name))
            .ok()
            .hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Adds the Rust files in a directory to the list.
fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Builds and runs the generator. Returns the warning to show if it fails.
fn generate(root: &Path, target: &Path) -> Result<(), String> {
    let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo
        .current_dir(root)
        .args(["test", "--lib", "python::tests::stubs", "--", "--exact"])
        // The outer cargo holds the lock of the normal target directory.
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .env("RCRD_WRITE_STUBS", "1");
    // Settings of the outer build that do not apply here, such as a cross-compilation target,
    // clippy's wrapper, or maturin's configuration for extension modules.
    for (name, _) in env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("PYO3_")
            || [
                "CARGO_BUILD_TARGET",
                "CARGO_ENCODED_RUSTFLAGS",
                "RUSTC_WORKSPACE_WRAPPER",
            ]
            .contains(&&*text)
        {
            cargo.env_remove(&name);
        }
    }

    let output = cargo
        .output()
        .map_err(|error| format!("could not run the stub generator: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        Ok(())
    } else if stdout.contains("test result:") {
        // The generator ran, but a check failed, for example because a method does not have a stub.
        let details = stdout
            .split("stdout ----")
            .nth(1)
            .and_then(|text| text.split("\nfailures:").next())
            .unwrap_or(&stdout);
        Err(format!(
            "the Python stubs have problems:\n{}",
            details.trim()
        ))
    } else {
        Err("the Python stubs were not updated, because the generator could not be built or started; \
             run `cargo test python::tests::stubs` for details"
            .into())
    }
}

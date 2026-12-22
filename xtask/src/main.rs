//! Repo automation: `cargo xtask contract`.

use std::{
    env,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};

fn main() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some("contract") => contract(),
        _ => bail!("usage: cargo xtask contract"),
    }
}

#[allow(
    clippy::expect_used,
    reason = "CARGO_MANIFEST_DIR is a crate inside the workspace"
)]
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

/// Build the OpenAPI spec (no DB, no network), write `openapi.json`, then
/// regenerate the TS client in `packages/contract`.
fn contract() -> Result<()> {
    let root = root();
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());

    let out = Command::new(&cargo)
        .args(["run", "--quiet", "--locked", "--bin", "emit-spec"])
        .current_dir(&root)
        .output()
        .context("run emit-spec")?;
    ensure!(
        out.status.success(),
        "emit-spec failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut spec = String::from_utf8(out.stdout).context("spec is not UTF-8")?;
    if !spec.ends_with('\n') {
        spec.push('\n');
    }
    fs::write(root.join("openapi.json"), spec).context("write openapi.json")?;

    // Rust finds only `.exe` from a bare name on Windows, and npm installs `pnpm.cmd`.
    let pnpm = if cfg!(windows) {
        env::var_os("PATH").and_then(|path| find_pnpm(&path))
    } else {
        Some("pnpm".into())
    };
    let status = Command::new(pnpm.context(NO_PNPM)?)
        .args(["--filter", "@shelf/contract", "run", "generate"])
        .current_dir(&root)
        .status()
        .context(NO_PNPM)?;
    ensure!(status.success(), "pnpm generate failed");
    Ok(())
}

const NO_PNPM: &str = "could not run pnpm: is it installed? try `npm install --global pnpm`";

/// The first pnpm on a Windows `PATH`, in any form it can be installed as.
fn find_pnpm(path: &OsStr) -> Option<PathBuf> {
    env::split_paths(path)
        .flat_map(|dir| ["pnpm.exe", "pnpm.cmd", "pnpm.bat"].map(|name| dir.join(name)))
        .find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process};

    use super::find_pnpm;

    /// A fresh folder holding empty files of these names.
    fn dir(label: &str, files: &[&str]) -> PathBuf {
        let dir = env::temp_dir().join(format!("shelf-xtask-{}-{label}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        for file in files {
            fs::write(dir.join(file), "").unwrap();
        }
        dir
    }

    #[test]
    fn finds_pnpm_however_it_is_installed() {
        for name in ["pnpm.exe", "pnpm.cmd", "pnpm.bat"] {
            // npm also puts a shell script named `pnpm` there, which Windows cannot run.
            let dir = dir(name, &["pnpm", name]);
            let path = env::join_paths([&dir]).unwrap();

            assert_eq!(find_pnpm(&path), Some(dir.join(name)));
        }
    }

    #[test]
    fn the_first_path_entry_wins() {
        let first = dir("first", &["pnpm.cmd"]);
        let second = dir("second", &["pnpm.exe"]);
        let path = env::join_paths([&first, &second]).unwrap();

        assert_eq!(find_pnpm(&path), Some(first.join("pnpm.cmd")));
    }

    #[test]
    fn finds_nothing_when_pnpm_is_not_installed() {
        let path = env::join_paths([dir("none", &["pnpm"])]).unwrap();

        assert_eq!(find_pnpm(&path), None);
    }
}

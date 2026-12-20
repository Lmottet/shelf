//! Repo automation: `cargo xtask contract`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("contract") => contract(),
        _ => bail!("usage: cargo xtask contract"),
    }
}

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
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());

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

    let pnpm = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
    let status = Command::new(pnpm)
        .args(["--filter", "@shelf/contract", "run", "generate"])
        .current_dir(&root)
        .status()
        .with_context(|| format!("run `{pnpm}` (is pnpm installed? try `corepack enable`)"))?;
    ensure!(status.success(), "pnpm generate failed");
    Ok(())
}

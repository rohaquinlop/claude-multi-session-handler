use anyhow::Context;

pub fn is_claude_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "claude"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn warn_if_claude_running() -> anyhow::Result<()> {
    if is_claude_running() {
        eprintln!("WARNING: Claude Code appears to be running.");
        eprintln!("Switching credentials while Claude is active may cause unexpected behavior.");
        eprintln!("Recommended: close Claude Code before switching profiles.");
        let confirmed = dialoguer::Confirm::new()
            .with_prompt("Continue anyway?")
            .default(false)
            .interact()
            .context("reading confirmation")?;
        if !confirmed {
            anyhow::bail!("Aborted.");
        }
    }
    Ok(())
}

/// Run `claude` and wait for it to exit (used during `add` flow).
pub fn run_claude_and_wait(args: &[String]) -> anyhow::Result<std::process::ExitStatus> {
    std::process::Command::new("claude")
        .args(args)
        .status()
        .context("failed to launch claude — is it installed and in PATH?")
}

/// Replace the current process with `claude [args...]` (used during `switch` flow).
/// Never returns on success.
pub fn exec_claude(args: &[String]) -> anyhow::Result<()> {
    use std::os::unix::process::CommandExt;
    let err = std::process::Command::new("claude").args(args).exec();
    Err(anyhow::anyhow!("failed to exec claude: {}", err))
}

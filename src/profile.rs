use anyhow::Context;

use crate::account::AccountMeta;
use crate::claude;
use crate::config::{now_epoch_secs, Config, ProfileEntry};
use crate::credentials::Credentials;

pub fn cmd_add(alias: &str) -> anyhow::Result<()> {
    let mut config = Config::load()?;

    if config.profiles.contains_key(alias) {
        anyhow::bail!("profile '{}' already exists. Use `cmshandler list` to see all profiles.", alias);
    }

    claude::warn_if_claude_running()?;

    // Backup current active state (may not exist on a fresh install)
    let current_creds = Credentials::read_active().ok();
    let current_account = AccountMeta::read_from_claude_json().ok();

    // Clear system credentials so claude prompts for login
    Credentials::delete_active()?;
    AccountMeta::clear_in_claude_json()?;

    eprintln!("Opening Claude Code — please log in as the account you want to save as '{alias}'.");
    eprintln!("Exit Claude after logging in.");

    let status = claude::run_claude_and_wait(&[])?;
    if !status.success() {
        // Non-zero exit from claude — restore and bail
        restore_credentials(current_creds, current_account);
        anyhow::bail!("claude exited with status {status}");
    }

    // Capture new credentials
    let new_creds = Credentials::read_active().context(
        "No credentials found after claude exited — did you log in before closing?",
    )?;
    let new_account = AccountMeta::read_from_claude_json()?;

    // Save to profile directory
    let profile_dir = Config::profile_dir(alias)?;
    std::fs::create_dir_all(&profile_dir)
        .with_context(|| format!("creating {}", profile_dir.display()))?;
    new_creds.save_to_profile(&profile_dir)?;
    new_account.save_to_profile(&profile_dir)?;

    // Optionally save current settings.json to profile
    copy_settings_to_profile(alias).ok();

    // Register in config
    let email = new_account
        .oauth_account
        .as_ref()
        .and_then(|a| a.email_address.clone())
        .unwrap_or_else(|| "unknown".to_string());
    let display_name = new_account
        .oauth_account
        .as_ref()
        .and_then(|a| a.display_name.clone());

    config.profiles.insert(
        alias.to_string(),
        ProfileEntry {
            alias: alias.to_string(),
            email,
            display_name,
            created_at: now_epoch_secs(),
            last_used_at: None,
        },
    );
    config.save()?;

    // Restore original credentials
    restore_credentials(current_creds, current_account);

    eprintln!("Profile '{alias}' saved. Use `cmshandler --alias {alias}` to switch.");
    Ok(())
}

pub fn cmd_remove(alias: &str) -> anyhow::Result<()> {
    let mut config = Config::load()?;

    if !config.profiles.contains_key(alias) {
        let available: Vec<_> = config.profiles.keys().cloned().collect();
        anyhow::bail!(
            "profile '{}' not found. Available: {}",
            alias,
            if available.is_empty() { "(none)".to_string() } else { available.join(", ") }
        );
    }

    let is_active = config.active_alias.as_deref() == Some(alias);
    if is_active {
        eprintln!("WARNING: '{}' is the currently active profile.", alias);
        eprintln!("Removing it will clear the active Claude credentials.");
    }

    let confirmed = dialoguer::Confirm::new()
        .with_prompt(format!("Remove profile '{alias}'?"))
        .default(false)
        .interact()
        .context("reading confirmation")?;
    if !confirmed {
        anyhow::bail!("Aborted.");
    }

    let profile_dir = Config::profile_dir(alias)?;
    if profile_dir.exists() {
        std::fs::remove_dir_all(&profile_dir)
            .with_context(|| format!("removing {}", profile_dir.display()))?;
    }

    if is_active {
        Credentials::delete_active()?;
        AccountMeta::clear_in_claude_json()?;
        config.active_alias = None;
    }

    config.profiles.remove(alias);
    config.save()?;

    eprintln!("Profile '{alias}' removed.");
    Ok(())
}

pub fn cmd_list() -> anyhow::Result<()> {
    let config = Config::load()?;

    if config.profiles.is_empty() {
        println!("No profiles configured. Add one with: cmshandler add --alias <name>");
        return Ok(());
    }

    let mut aliases: Vec<_> = config.profiles.keys().cloned().collect();
    aliases.sort();

    for alias in &aliases {
        let entry = &config.profiles[alias];
        let active = if config.active_alias.as_deref() == Some(alias.as_str()) {
            " (active)"
        } else {
            ""
        };
        let name = entry.display_name.as_deref().unwrap_or("");
        println!("  {alias}{active}  <{}>  {name}", entry.email);
    }

    Ok(())
}

pub fn cmd_switch(alias: &str, extra_args: &[String]) -> anyhow::Result<()> {
    let mut config = Config::load()?;

    if !config.profiles.contains_key(alias) {
        let available: Vec<_> = config.profiles.keys().cloned().collect();
        anyhow::bail!(
            "profile '{}' not found. Available: {}",
            alias,
            if available.is_empty() { "(none)".to_string() } else { available.join(", ") }
        );
    }

    claude::warn_if_claude_running()?;

    // Save current active credentials back (tokens may have refreshed since last switch)
    if let Some(ref current) = config.active_alias.clone() {
        if current != alias {
            if let (Ok(creds), Ok(account)) =
                (Credentials::read_active(), AccountMeta::read_from_claude_json())
            {
                let dir = Config::profile_dir(current)?;
                if dir.exists() {
                    creds.save_to_profile(&dir).ok();
                    account.save_to_profile(&dir).ok();
                }
            }
        }
    }

    // Load target profile
    let profile_dir = Config::profile_dir(alias)?;
    let target_creds = Credentials::load_from_profile(&profile_dir)
        .with_context(|| format!("loading credentials for profile '{alias}'"))?;
    let target_account = AccountMeta::load_from_profile(&profile_dir)
        .with_context(|| format!("loading account metadata for profile '{alias}'"))?;

    // Write to system
    target_creds.write_active()?;
    target_account.write_to_claude_json()?;

    // Optionally swap settings.json
    copy_settings_from_profile(alias).ok();

    // Update config
    config.active_alias = Some(alias.to_string());
    if let Some(entry) = config.profiles.get_mut(alias) {
        entry.last_used_at = Some(now_epoch_secs());
    }
    config.save()?;

    // Exec into claude — replaces this process
    claude::exec_claude(extra_args)
}

pub fn cmd_interactive(extra_args: &[String]) -> anyhow::Result<()> {
    let config = Config::load()?;

    if config.profiles.is_empty() {
        anyhow::bail!("No profiles configured. Add one with: cmshandler add --alias <name>");
    }

    let mut aliases: Vec<_> = config.profiles.keys().cloned().collect();
    aliases.sort();

    let items: Vec<String> = aliases
        .iter()
        .map(|a| {
            let entry = &config.profiles[a];
            let active = if config.active_alias.as_deref() == Some(a.as_str()) {
                " (active)"
            } else {
                ""
            };
            format!("{a}{active}  <{}>", entry.email)
        })
        .collect();

    let default_idx = config
        .active_alias
        .as_deref()
        .and_then(|active| aliases.iter().position(|a| a == active))
        .unwrap_or(0);

    let selected = dialoguer::Select::new()
        .with_prompt("Select profile")
        .items(&items)
        .default(default_idx)
        .interact()
        .context("interactive selection")?;

    cmd_switch(&aliases[selected], extra_args)
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn restore_credentials(creds: Option<Credentials>, account: Option<AccountMeta>) {
    if let Some(c) = creds {
        c.write_active().ok();
    }
    if let Some(a) = account {
        a.write_to_claude_json().ok();
    }
}

fn claude_settings_path() -> anyhow::Result<std::path::PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
    Ok(home.join(".claude").join("settings.json"))
}

fn copy_settings_to_profile(alias: &str) -> anyhow::Result<()> {
    let src = claude_settings_path()?;
    if !src.exists() {
        return Ok(());
    }
    let dst_dir = Config::profile_dir(alias)?;
    std::fs::create_dir_all(&dst_dir)?;
    let dst = dst_dir.join("settings.json");
    std::fs::copy(&src, &dst)?;
    Ok(())
}

fn copy_settings_from_profile(alias: &str) -> anyhow::Result<()> {
    let src = Config::profile_dir(alias)?.join("settings.json");
    if !src.exists() {
        return Ok(());
    }
    let dst = claude_settings_path()?;
    let content = std::fs::read_to_string(&src)?;
    let temp = dst.with_extension("json.tmp");
    std::fs::write(&temp, content)?;
    std::fs::rename(&temp, &dst)?;
    Ok(())
}

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::Path;
#[cfg(not(target_os = "macos"))]
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OauthTokens {
    #[serde(rename = "accessToken")]
    pub access_token: String,
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
    #[serde(rename = "expiresAt")]
    pub expires_at: u64,
    pub scopes: Vec<String>,
    #[serde(rename = "subscriptionType")]
    pub subscription_type: Option<String>,
    #[serde(rename = "rateLimitTier")]
    pub rate_limit_tier: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Credentials {
    #[serde(rename = "claudeAiOauth")]
    pub claude_ai_oauth: OauthTokens,
}

impl Credentials {
    pub fn read_active() -> anyhow::Result<Self> {
        #[cfg(target_os = "macos")]
        return keychain_read();
        #[cfg(not(target_os = "macos"))]
        return linux_read();
    }

    pub fn write_active(&self) -> anyhow::Result<()> {
        #[cfg(target_os = "macos")]
        return keychain_write(self);
        #[cfg(not(target_os = "macos"))]
        return linux_write(self);
    }

    pub fn delete_active() -> anyhow::Result<()> {
        #[cfg(target_os = "macos")]
        return keychain_delete();
        #[cfg(not(target_os = "macos"))]
        return linux_delete();
    }

    pub fn load_from_profile(profile_dir: &Path) -> anyhow::Result<Self> {
        let path = profile_dir.join("credentials.json");
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&content).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save_to_profile(&self, profile_dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(profile_dir)
            .with_context(|| format!("creating {}", profile_dir.display()))?;
        let path = profile_dir.join("credentials.json");
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", temp.display()))?;
        std::fs::rename(&temp, &path).with_context(|| format!("saving {}", path.display()))?;
        Ok(())
    }
}

// ── macOS keychain ──────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
fn keychain_read() -> anyhow::Result<Credentials> {
    let output = std::process::Command::new("security")
        .args(["find-generic-password", "-s", "Claude Code-credentials", "-w"])
        .output()
        .context("running `security` CLI - is it available?")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("keychain read failed: {}", stderr.trim());
    }
    let json_str = String::from_utf8(output.stdout)
        .context("keychain output is not valid UTF-8")?;
    serde_json::from_str(json_str.trim()).context("parsing credentials JSON from keychain")
}

#[cfg(target_os = "macos")]
fn keychain_write(creds: &Credentials) -> anyhow::Result<()> {
    let json_str = serde_json::to_string(creds)?;
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "claude".to_string());
    let output = std::process::Command::new("security")
        .args([
            "add-generic-password",
            "-U",
            "-a", &user,
            "-s", "Claude Code-credentials",
            "-w", &json_str,
        ])
        .output()
        .context("running `security` CLI")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("keychain write failed: {}", stderr.trim());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn keychain_delete() -> anyhow::Result<()> {
    let output = std::process::Command::new("security")
        .args(["delete-generic-password", "-s", "Claude Code-credentials"])
        .output()
        .context("running `security` CLI")?;
    if !output.status.success() {
        // exit code 44 = item not found — treat as success
        let code = output.status.code().unwrap_or(-1);
        if code != 44 {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("keychain delete failed (code {}): {}", code, stderr.trim());
        }
    }
    Ok(())
}

// ── Linux file-based credentials ────────────────────────────────────────────

#[cfg(not(target_os = "macos"))]
fn linux_creds_path() -> anyhow::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("cannot find home directory"))?;
    Ok(home.join(".claude").join(".credentials.json"))
}

#[cfg(not(target_os = "macos"))]
fn linux_read() -> anyhow::Result<Credentials> {
    let path = linux_creds_path()?;
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&content).with_context(|| format!("parsing {}", path.display()))
}

#[cfg(not(target_os = "macos"))]
fn linux_write(creds: &Credentials) -> anyhow::Result<()> {
    let path = linux_creds_path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(creds)?)?;
    std::fs::rename(&temp, &path)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn linux_delete() -> anyhow::Result<()> {
    let path = linux_creds_path()?;
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

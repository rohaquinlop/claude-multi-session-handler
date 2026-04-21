use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OauthAccount {
    #[serde(rename = "accountUuid", skip_serializing_if = "Option::is_none")]
    pub account_uuid: Option<String>,
    #[serde(rename = "emailAddress", skip_serializing_if = "Option::is_none")]
    pub email_address: Option<String>,
    #[serde(rename = "organizationUuid", skip_serializing_if = "Option::is_none")]
    pub organization_uuid: Option<String>,
    #[serde(rename = "displayName", skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct AccountMeta {
    #[serde(rename = "oauthAccount", skip_serializing_if = "Option::is_none")]
    pub oauth_account: Option<OauthAccount>,
    #[serde(rename = "userID", skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(rename = "anonymousId", skip_serializing_if = "Option::is_none")]
    pub anonymous_id: Option<String>,
}

impl AccountMeta {
    pub fn read_from_claude_json() -> anyhow::Result<Self> {
        let path = claude_json_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let root: Value = serde_json::from_str(&content)
            .with_context(|| format!("parsing {}", path.display()))?;
        let obj = root.as_object().ok_or_else(|| anyhow::anyhow!("~/.claude.json is not a JSON object"))?;

        let oauth_account: Option<OauthAccount> = obj
            .get("oauthAccount")
            .and_then(|v| if v.is_null() { None } else { Some(v) })
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .context("parsing oauthAccount")?;

        Ok(Self {
            oauth_account,
            user_id: obj.get("userID").and_then(|v| v.as_str()).map(String::from),
            anonymous_id: obj.get("anonymousId").and_then(|v| v.as_str()).map(String::from),
        })
    }

    pub fn write_to_claude_json(&self) -> anyhow::Result<()> {
        let meta = self.clone();
        patch_claude_json(move |obj| {
            if let Some(ref account) = meta.oauth_account {
                obj.insert(
                    "oauthAccount".to_string(),
                    serde_json::to_value(account).unwrap_or(Value::Null),
                );
            }
            if let Some(ref uid) = meta.user_id {
                obj.insert("userID".to_string(), Value::String(uid.clone()));
            }
            if let Some(ref anon) = meta.anonymous_id {
                obj.insert("anonymousId".to_string(), Value::String(anon.clone()));
            }
        })
    }

    pub fn clear_in_claude_json() -> anyhow::Result<()> {
        patch_claude_json(|obj| {
            obj.insert("oauthAccount".to_string(), Value::Null);
            obj.remove("userID");
            obj.remove("anonymousId");
        })
    }

    pub fn load_from_profile(profile_dir: &Path) -> anyhow::Result<Self> {
        let path = profile_dir.join("account.json");
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&content).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save_to_profile(&self, profile_dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(profile_dir)
            .with_context(|| format!("creating {}", profile_dir.display()))?;
        let path = profile_dir.join("account.json");
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", temp.display()))?;
        std::fs::rename(&temp, &path).with_context(|| format!("saving {}", path.display()))?;
        Ok(())
    }
}

pub fn claude_json_path() -> anyhow::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("cannot determine home directory"))?;
    Ok(home.join(".claude.json"))
}

fn patch_claude_json<F>(patcher: F) -> anyhow::Result<()>
where
    F: FnOnce(&mut serde_json::Map<String, Value>),
{
    let path = claude_json_path()?;
    let mut root: Value = if path.exists() {
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&content)
            .with_context(|| format!("parsing {}", path.display()))?
    } else {
        Value::Object(serde_json::Map::new())
    };

    let obj = root.as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("~/.claude.json root is not a JSON object"))?;
    patcher(obj);

    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(&root)?)
        .with_context(|| format!("writing {}", temp.display()))?;
    std::fs::rename(&temp, &path)
        .with_context(|| format!("saving {}", path.display()))?;
    Ok(())
}

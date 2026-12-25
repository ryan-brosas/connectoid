use crate::transport::Remote;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::env;

pub(crate) enum Antigravity {
    Off,
    Any,
    Selected(String),
}

impl Antigravity {
    pub fn from_env() -> Result<Self> {
        if env::var_os("CONNECTOID_REQUIRE_AGY").is_none() {
            return Ok(Self::Off);
        }
        match env::var("CONNECTOID_AGY_MODEL") {
            Ok(id) => {
                ensure!(
                    !id.is_empty() && id != "*" && !id.chars().any(char::is_control),
                    "invalid Antigravity model"
                );
                Ok(Self::Selected(id))
            }
            Err(env::VarError::NotPresent) => Ok(Self::Any),
            Err(_) => anyhow::bail!("invalid Antigravity model"),
        }
    }

    pub fn required(&self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn probe_model(&self) -> &str {
        match self {
            Self::Off => "",
            Self::Any => "*",
            Self::Selected(id) => id,
        }
    }

    pub fn check_cli(&self, host: &Remote<'_>) -> Result<()> {
        if !self.required() {
            return Ok(());
        }
        let reply = host.exec(
            r#"export PATH="$HOME/.local/bin:$PATH"
agy=${AGY_BIN:-agy}
status=$(timeout -k 1s 6s "$agy" login --status </dev/null)
printf '%s\n' "$status" | grep -Eiq '^Signed in as [^[:space:]]+' || exit 1
exec timeout -k 1s 8s "$agy" acp --stdio"#,
            &[],
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":1,\"clientCapabilities\":{\"fs\":{\"readTextFile\":false,\"writeTextFile\":false},\"terminal\":false}}}\n",
        ).context("check Antigravity sign-in and ACP on the destination")?;
        let response: Value =
            serde_json::from_str(&reply).context("invalid Antigravity ACP reply")?;
        ensure!(
            response["jsonrpc"] == "2.0"
                && response["id"] == 1
                && response.get("error").is_none()
                && response["result"]["protocolVersion"] == 1
                && response["result"]["agentInfo"]["name"] == "Antigravity ACP Server",
            "destination did not initialize Antigravity ACP"
        );
        Ok(())
    }

    pub fn check_bridge(&self, receipt: &Value) -> Result<()> {
        ensure!(
            !self.required()
                || (receipt["agyModel"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty())
                    && self.accepts_resume(receipt)),
            "destination Pi lacks the requested Antigravity bridge model"
        );
        Ok(())
    }

    pub fn accepts_resume(&self, receipt: &Value) -> bool {
        match self {
            Self::Selected(id) => receipt["agyModel"].as_str() == Some(id),
            _ => true,
        }
    }
}

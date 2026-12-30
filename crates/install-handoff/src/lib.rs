//! Installation choices written to removable media. Keep credentials out of every field.

mod choices;
mod legacy;
mod target;

pub use choices::*;
pub use target::*;

use serde::{Deserialize, Serialize, de::Error as _};
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 2;
pub const FILE_NAME: &str = "oobe.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oobe {
    pub schema_version: u32,
    pub host_os: String,
    pub platform: String,
    pub release_version: String,
    pub generated_by: String,
    pub generated_at_unix: u64,
    pub install: Install,
    pub target: Target,
    pub staging: Staging,
    pub user: Option<UserAccount>,
    pub locale: Locale,
}

pub fn valid_partuuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| !id.is_nil() && id.to_string() == value)
}

impl Oobe {
    pub fn is_supported(&self) -> bool {
        matches!(self.schema_version, 1 | SCHEMA_VERSION)
    }

    pub fn to_json(&self) -> serde_json::Result<String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(serde_json::Error::custom("only v2 handoffs can be written"));
        }
        self.validate()?;
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        #[derive(Deserialize)]
        struct Header {
            schema_version: u32,
        }
        let handoff: Self = match serde_json::from_str::<Header>(json)?.schema_version {
            1 => legacy::decode(json)?,
            SCHEMA_VERSION => serde_json::from_str(json)?,
            _ => return Err(serde_json::Error::custom("unsupported handoff version")),
        };
        handoff.validate()?;
        Ok(handoff)
    }

    fn validate(&self) -> serde_json::Result<()> {
        let host = &self.target.windows_partuuid;
        let esp = &self.target.esp_partuuid;
        let stage = &self.staging.partuuid;
        if self.schema_version == SCHEMA_VERSION
            && (!matches!(self.host_os.as_str(), "windows" | "linux")
                || !matches!(self.platform.as_str(), "x86_64" | "arm64" | "snapdragon")
                || self.release_version.is_empty()
                || !self
                    .release_version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)))
        {
            return Err(serde_json::Error::custom(
                "invalid host, platform or release",
            ));
        }
        if !self.locale.valid() {
            return Err(serde_json::Error::custom(
                "invalid locale, keymap or time zone",
            ));
        }
        if !self.install.keep_windows || self.install.auto_install {
            return Err(serde_json::Error::custom(
                "the host must be preserved and the installation confirmed",
            ));
        }
        if ![host, esp, stage].into_iter().all(|id| valid_partuuid(id))
            || self
                .target
                .disk_guid
                .as_ref()
                .is_some_and(|guid| !valid_partuuid(guid))
            || host == esp
            || host == stage
            || (stage == esp) != (self.staging.kind == StagingKind::Esp)
            || (stage == esp && self.staging.reclaim_after_install)
            || self.staging.base_dir != "EFI/ArchStage"
            || !matches!(self.target.logical_sector_size, 512 | 4096)
            || self.target.expected_free_bytes == 0
            || self
                .target
                .expected_free_start_bytes
                .checked_add(self.target.expected_free_bytes)
                .is_none()
        {
            return Err(serde_json::Error::custom(
                "invalid disk or staging identity",
            ));
        }
        Ok(())
    }
}

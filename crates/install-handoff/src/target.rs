use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub esp_partuuid: String,
    pub esp_size_bytes: u64,
    #[serde(rename = "host_partuuid")]
    pub windows_partuuid: String,
    pub disk_guid: Option<String>,
    #[serde(rename = "host_disk_number")]
    pub windows_disk_number: u32,
    pub expected_free_start_bytes: u64,
    pub expected_free_bytes: u64,
    pub logical_sector_size: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Staging {
    pub kind: StagingKind,
    pub partuuid: String,
    pub base_dir: String,
    pub reclaim_after_install: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StagingKind {
    Esp,
    Partition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserAccount {
    pub username: String,
    pub full_name: Option<String>,
    pub hostname: String,
    pub autologin: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locale {
    pub locale: String,
    pub keymap: String,
    pub timezone: String,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            locale: "en_US.UTF-8".to_owned(),
            keymap: "us".to_owned(),
            timezone: "UTC".to_owned(),
        }
    }
}

impl Locale {
    pub(crate) fn valid(&self) -> bool {
        let valid_segment = |segment: &str| {
            !matches!(segment, "" | "." | "..")
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"@_+-.".contains(&byte))
        };
        valid_segment(&self.locale)
            && valid_segment(&self.keymap)
            && self.timezone.split('/').all(valid_segment)
    }
}

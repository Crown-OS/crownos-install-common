use crate::{CatalogError, FileDigest, payload};
use install_platform::{Architecture, Host, Platform};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Stable,
    Preview,
    Development,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub url: String,
    pub mirrors: Vec<String>,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub host: Host,
    pub architecture: Architecture,
    pub platform: Platform,
    pub models: Vec<String>,
    pub status: Status,
    pub version: String,
    pub minimum_assistant: String,
    pub handoff_version: u32,
    pub limitations: Vec<String>,
    pub guide: String,
    pub assistant: Option<Artifact>,
    pub image: Option<Artifact>,
    pub payload: Vec<FileDigest>,
}

fn https(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
    })
}

impl Artifact {
    fn validate(&self) -> Result<(), CatalogError> {
        if self.size == 0
            || !payload::valid_hash(&self.sha256)
            || !https(&self.url)
            || !https(&self.signature)
            || self.mirrors.iter().any(|url| !https(url))
        {
            return Err(CatalogError::Invalid("invalid download information"));
        }
        Ok(())
    }
}

impl Entry {
    pub(crate) fn validate(&self) -> Result<(), CatalogError> {
        if !self.platform.supports(self.host, self.architecture) {
            return Err(CatalogError::Invalid("incompatible platform and host"));
        }
        if self.status == Status::Development {
            if self.assistant.is_some() || self.image.is_some() || !self.payload.is_empty() {
                return Err(CatalogError::Invalid("unqualified downloads"));
            }
            return Ok(());
        }
        if self.platform != Platform::X86_64 && self.models.is_empty()
            || self.models.iter().any(|model| {
                model.trim().is_empty()
                    || model.contains('*')
                    || model.starts_with("qcom,")
                    || model.starts_with("apple,t")
            })
        {
            return Err(CatalogError::Invalid("exact model required"));
        }
        semver::Version::parse(&self.version)
            .map_err(|_| CatalogError::Invalid("release version"))?;
        if !https(&self.guide) {
            return Err(CatalogError::Invalid("release guide"));
        }
        self.assistant
            .as_ref()
            .ok_or(CatalogError::Invalid("missing assistant"))?
            .validate()?;
        self.image
            .as_ref()
            .ok_or(CatalogError::Invalid("missing image"))?
            .validate()?;
        payload::validate(self.platform, &self.payload)
    }
}

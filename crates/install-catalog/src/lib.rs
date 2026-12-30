//! Authenticate the complete release inventory before selecting a download.
mod entry;
mod payload;

pub use entry::{Artifact, Entry, Status};
pub use payload::FileDigest;

use install_platform::{Machine, Platform, PlatformError};
use ring::signature::{ED25519, UnparsedPublicKey};
use semver::Version;
use serde::Deserialize;
use thiserror::Error;

pub const MAX_CATALOG_BYTES: usize = 1024 * 1024;
pub const HANDOFF_VERSION: u32 = 2;

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("The CrownOS release signature or public key is invalid")]
    Signature,
    #[error("Invalid CrownOS release catalog: {0}")]
    Invalid(&'static str),
    #[error("Cannot read the CrownOS release catalog: {0}")]
    Decode(#[from] serde_json::Error),
    #[error(transparent)]
    Machine(#[from] PlatformError),
    #[error("No qualified installation image matches this computer")]
    Unsupported,
    #[error("More than one installation image matches. No image was selected")]
    Ambiguous,
    #[error("Install the current Migration Assistant from crownos.org/download")]
    UpdateAssistant,
    #[error("This release catalog is older than the last verified copy")]
    Stale,
    #[error("This model has a preview build only. Review the limitations before continuing")]
    Preview,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    schema_version: u32,
    sequence: u64,
    entries: Vec<Entry>,
}

pub struct Catalog(Inventory);

impl Catalog {
    pub fn verify(
        bytes: &[u8],
        signature: &str,
        public_key: &str,
        minimum_sequence: u64,
    ) -> Result<Self, CatalogError> {
        if bytes.len() > MAX_CATALOG_BYTES {
            return Err(CatalogError::Invalid("catalog too large"));
        }
        let mut key = [0; 32];
        let mut detached = [0; 64];
        hex::decode_to_slice(public_key.trim(), &mut key).map_err(|_| CatalogError::Signature)?;
        hex::decode_to_slice(signature.trim(), &mut detached)
            .map_err(|_| CatalogError::Signature)?;
        UnparsedPublicKey::new(&ED25519, key)
            .verify(bytes, &detached)
            .map_err(|_| CatalogError::Signature)?;
        let inventory: Inventory = serde_json::from_slice(bytes)?;
        if inventory.schema_version != 1 || inventory.sequence == 0 || inventory.entries.is_empty()
        {
            return Err(CatalogError::Invalid("unsupported or empty catalog"));
        }
        if inventory.sequence < minimum_sequence {
            return Err(CatalogError::Stale);
        }
        for entry in &inventory.entries {
            entry.validate()?;
        }
        Ok(Self(inventory))
    }

    pub fn sequence(&self) -> u64 {
        self.0.sequence
    }

    pub fn select(
        &self,
        machine: &Machine,
        assistant_version: &str,
        allow_preview: bool,
    ) -> Result<&Entry, CatalogError> {
        machine.validate()?;
        let mut matches = self.0.entries.iter().filter(|entry| {
            entry.host == machine.host
                && entry.architecture == machine.architecture
                && entry.platform.supports(machine.host, machine.architecture)
                && ((entry.platform == Platform::X86_64 && entry.models.is_empty())
                    || machine
                        .models
                        .iter()
                        .any(|model| entry.models.contains(model)))
        });
        let entry = matches.next().ok_or(CatalogError::Unsupported)?;
        if matches.next().is_some() {
            return Err(CatalogError::Ambiguous);
        }
        match entry.status {
            Status::Development => return Err(CatalogError::Unsupported),
            Status::Preview if !allow_preview => return Err(CatalogError::Preview),
            _ => {}
        }
        let installed =
            Version::parse(assistant_version).map_err(|_| CatalogError::UpdateAssistant)?;
        let minimum = Version::parse(&entry.minimum_assistant)
            .map_err(|_| CatalogError::Invalid("minimum assistant version"))?;
        if installed < minimum || entry.handoff_version != HANDOFF_VERSION {
            return Err(CatalogError::UpdateAssistant);
        }
        Ok(entry)
    }
}

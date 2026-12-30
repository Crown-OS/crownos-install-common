use crate::CatalogError;
use install_platform::Platform;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileDigest {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

pub(super) fn valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub(super) fn validate(platform: Platform, files: &[FileDigest]) -> Result<(), CatalogError> {
    let error = || CatalogError::Invalid("unexpected staged files");
    let expected = match platform {
        Platform::X86_64 => {
            let kernel = files
                .iter()
                .find_map(|file| file.path.strip_prefix("crownos/boot/x86_64/vmlinuz-"))
                .filter(|name| {
                    !name.is_empty()
                        && name.bytes().all(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'+')
                        })
                })
                .ok_or_else(error)?;
            vec![
                format!("crownos/boot/x86_64/vmlinuz-{kernel}"),
                format!("crownos/boot/x86_64/initramfs-{kernel}.img"),
                "crownos/x86_64/airootfs.sfs".to_owned(),
            ]
        }
        Platform::Arm64 | Platform::Snapdragon => vec![
            "crownos/boot/aarch64/crownos.efi".to_owned(),
            "crownos/aarch64/airootfs.sfs".to_owned(),
        ],
        Platform::MacIntel | Platform::AppleSilicon => Vec::new(),
    };
    if files.len() != expected.len()
        || expected
            .iter()
            .any(|path| !files.iter().any(|file| &file.path == path))
        || files.iter().any(|file| {
            file.size == 0 || file.size > u64::from(u32::MAX) || !valid_hash(&file.sha256)
        })
    {
        return Err(error());
    }
    Ok(())
}

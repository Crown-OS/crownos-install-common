//! Limits shared by the Windows and Linux live installer paths.
use thiserror::Error;

const GIB: u64 = 1024 * 1024 * 1024;
pub const MIN_RAM_BYTES: u64 = 4 * GIB;
pub const FAT32_MAX_FILE_BYTES: u64 = 4 * GIB - 1;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Refusal {
    #[error(
        "A required installer file is missing or too large for FAT32. Use USB installation media."
    )]
    FileSize,
    #[error(
        "The live installer requires at least {required} bytes of memory. Available memory could not be verified or was insufficient."
    )]
    Memory { required: u64 },
    #[error("The signed installation image is for another architecture or hardware family.")]
    WrongImage,
}

pub fn check_platform(platform: &str, native_architecture: &str) -> Result<(), Refusal> {
    match (platform, native_architecture) {
        ("x86_64", "x86_64") | ("arm64" | "snapdragon", "aarch64") => Ok(()),
        _ => Err(Refusal::WrongImage),
    }
}

pub fn check_payload(files: impl IntoIterator<Item = u64>, total_ram: u64) -> Result<(), Refusal> {
    let mut bytes: u64 = 0;
    for size in files {
        if !(1..=FAT32_MAX_FILE_BYTES).contains(&size) {
            return Err(Refusal::FileSize);
        }
        bytes = bytes.checked_add(size).ok_or(Refusal::FileSize)?;
    }
    if bytes == 0 {
        return Err(Refusal::FileSize);
    }
    // copytoram must leave space for the writable overlay.
    let required = MIN_RAM_BYTES.max(bytes.saturating_add(2 * GIB));
    if total_ram < required {
        return Err(Refusal::Memory { required });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unrecognized_or_translated_target() {
        assert!(check_platform("arm64", "aarch64").is_ok());
        assert!(check_platform("snapdragon", "aarch64").is_ok());
        assert!(check_platform("x86_64", "x86_64").is_ok());
        assert!(check_platform("apple-silicon", "aarch64").is_err());
        assert!(check_platform("x86_64", "aarch64").is_err());
        assert!(check_platform("arm64", "x86_64").is_err());
    }

    #[test]
    fn staging_uses_actual_file_sizes_and_ram() {
        assert!(check_payload([100, GIB], 4 * GIB).is_ok());
        for files in [vec![], vec![1, 0], vec![4 * GIB], vec![u64::MAX]] {
            assert_eq!(check_payload(files, 8 * GIB), Err(Refusal::FileSize));
        }
        assert!(check_payload([100, GIB], 0).is_err());
        assert!(check_payload([100, 3 * GIB], 4 * GIB).is_err());
        assert!(check_payload([100, 3 * GIB], 6 * GIB).is_ok());
    }
}

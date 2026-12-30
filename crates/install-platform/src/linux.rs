use super::{Architecture, PlatformError};

pub(super) fn machine_architecture() -> Result<Architecture, PlatformError> {
    let name = rustix::system::uname();
    match name.machine().to_bytes() {
        b"x86_64" => Ok(Architecture::X86_64),
        b"aarch64" => Ok(Architecture::Aarch64),
        _ => Err(PlatformError::Unsupported),
    }
}

pub fn native_models() -> Result<Vec<String>, PlatformError> {
    let mut models = Vec::new();
    for file in [
        "/sys/class/dmi/id/product_name",
        "/sys/firmware/devicetree/base/compatible",
    ] {
        if let Ok(data) = std::fs::read_to_string(file)
            && let Some(first) = board_identity(&data)
            && !models.iter().any(|model| model == first)
        {
            models.push(first.to_owned());
        }
    }
    if models.is_empty() {
        Err(PlatformError::UnknownModel)
    } else {
        Ok(models)
    }
}

fn board_identity(data: &str) -> Option<&str> {
    // Later compatible strings can identify the SoC shared by different boards.
    match data.split('\0').next()?.trim() {
        "" => None,
        "qcom,x1e001de-devkit" => Some("Snapdragon-Devkit"),
        identity if identity.starts_with("qcom,") => None,
        identity => Some(identity),
    }
}

#[cfg(test)]
mod tests {
    use super::board_identity;

    #[test]
    fn only_the_exact_dev_kit_maps_to_its_catalog_product() {
        assert_eq!(
            board_identity("qcom,x1e001de-devkit\0qcom,x1e80100\0"),
            Some("Snapdragon-Devkit")
        );
        assert_eq!(board_identity("qcom,x1e80100\0qcom,x1e001de-devkit"), None);
        assert_eq!(board_identity("qcom,x1e001de-devkit-2"), None);
        assert_eq!(
            board_identity("lenovo,thinkpad-t14s-lcd\0qcom,x1e80100"),
            Some("lenovo,thinkpad-t14s-lcd")
        );
        assert_eq!(board_identity("83ED\n"), Some("83ED"));
        assert_eq!(board_identity(" \0unknown"), None);
    }
}

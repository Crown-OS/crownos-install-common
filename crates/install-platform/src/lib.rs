//! Hardware observations have no effect on the disk or the boot configuration.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SNAPDRAGON_KERNEL_ARGUMENTS: [&str; 2] = ["clk_ignore_unused", "pd_ignore_unused"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    Windows,
    Linux,
    MacOS,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Architecture {
    #[serde(rename = "x86_64")]
    X86_64,
    Aarch64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    #[serde(rename = "x86_64")]
    X86_64,
    Arm64,
    Snapdragon,
    AppleSilicon,
    MacIntel,
}

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("CrownOS needs a native 64-bit Windows, Linux or macOS system")]
    Unsupported,
    #[error("Could not determine this computer's hardware model")]
    UnknownModel,
    #[error("Apple hardware requires the matching macOS installation assistant")]
    UseMacInstaller,
    #[error("This assistant does not match the computer's native architecture")]
    Emulated,
}

impl Platform {
    pub fn id(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64 => "arm64",
            Self::Snapdragon => "snapdragon",
            Self::AppleSilicon => "apple-silicon",
            Self::MacIntel => "mac-intel",
        }
    }

    pub fn supports(self, host: Host, architecture: Architecture) -> bool {
        match self {
            Self::X86_64 => host != Host::MacOS && architecture == Architecture::X86_64,
            Self::Arm64 | Self::Snapdragon => {
                host != Host::MacOS && architecture == Architecture::Aarch64
            }
            Self::AppleSilicon => host == Host::MacOS && architecture == Architecture::Aarch64,
            Self::MacIntel => host == Host::MacOS && architecture == Architecture::X86_64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Machine {
    pub host: Host,
    pub architecture: Architecture,
    pub models: Vec<String>,
}

impl Machine {
    pub fn detect() -> Result<Self, PlatformError> {
        let host = match std::env::consts::OS {
            "linux" => Host::Linux,
            "windows" => Host::Windows,
            "macos" => Host::MacOS,
            _ => return Err(PlatformError::Unsupported),
        };
        let architecture = match std::env::consts::ARCH {
            "aarch64" => Architecture::Aarch64,
            "x86_64" => Architecture::X86_64,
            _ => return Err(PlatformError::Unsupported),
        };
        #[cfg(windows)]
        if windows::native_architecture()? != architecture {
            return Err(PlatformError::Emulated);
        }
        #[cfg(target_os = "linux")]
        if linux::machine_architecture()? != architecture {
            return Err(PlatformError::Emulated);
        }
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        if std::process::Command::new("/usr/sbin/sysctl")
            .args(["-in", "sysctl.proc_translated"])
            .output()
            .is_ok_and(|result| result.stdout.starts_with(b"1"))
        {
            return Err(PlatformError::Emulated);
        }
        let models = match native_models() {
            Ok(models) => models,
            Err(PlatformError::UnknownModel) if architecture == Architecture::X86_64 => Vec::new(),
            Err(error) => return Err(error),
        };
        let machine = Self {
            host,
            architecture,
            models,
        };
        machine.validate()?;
        Ok(machine)
    }

    pub fn validate(&self) -> Result<(), PlatformError> {
        if self.host != Host::MacOS
            && self.models.iter().any(|model| {
                [
                    "MacBook",
                    "MacPro",
                    "iMac",
                    "Macmini",
                    "MacStudio",
                    "Mac1",
                    "Mac2",
                    "apple,",
                ]
                .iter()
                .any(|prefix| model.starts_with(prefix))
            })
        {
            return Err(PlatformError::UseMacInstaller);
        }
        if self.models.is_empty()
            && (self.host == Host::MacOS || self.architecture == Architecture::Aarch64)
        {
            return Err(PlatformError::UnknownModel);
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub use linux::native_models;

#[cfg(windows)]
pub use windows::native_models;

#[cfg(target_os = "macos")]
pub fn native_models() -> Result<Vec<String>, PlatformError> {
    let output = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.model"])
        .output()
        .map_err(|_| PlatformError::UnknownModel)?;
    let model = String::from_utf8(output.stdout).map_err(|_| PlatformError::UnknownModel)?;
    if !output.status.success() || model.trim().is_empty() {
        return Err(PlatformError::UnknownModel);
    }
    Ok(vec![model.trim().to_owned()])
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn native_models() -> Result<Vec<String>, PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn native_model() -> Result<String, PlatformError> {
    native_models()?
        .into_iter()
        .next()
        .ok_or(PlatformError::UnknownModel)
}

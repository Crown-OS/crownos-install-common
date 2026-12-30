use serde::{Deserialize, Serialize};

/// What the user asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Install {
    /// Retained for v1. New handoffs require confirmation on the live system.
    pub auto_install: bool,
    /// How much room CrownOS gets, in bytes.
    ///
    /// This is what the user chose, and it is the authoritative number. It is
    /// *not* necessarily the size of the free region: shrinking is quantized by
    /// Windows and by the partition alignment, so the region actually freed is
    /// recorded separately in [`crate::Target::expected_free_bytes`].
    pub allocated_bytes: u64,
    /// How to provide swap.
    pub swap: SwapPlan,
    /// Preserve the existing host system.
    ///
    /// Always `true` in the dual-boot flow this schema exists for. It is written
    /// out explicitly rather than assumed so that a payload which somehow lost
    /// its meaning cannot be read as "wipe the disk" by default.
    #[serde(rename = "keep_host")]
    pub keep_windows: bool,
    /// Whether to set up on-device AI acceleration. Absent in payloads written
    /// before the option existed, which means it was never offered.
    #[serde(default, skip_serializing_if = "AiFeatures::is_disabled")]
    pub ai_features: AiFeatures,
    /// How much AI the user chose. Absent in payloads written before the
    /// level existed: then [`ai_features`](Self::ai_features) decides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_level: Option<AiLevel>,
    /// Whether Wine is set up on the new system's first boot that is online.
    /// Absent in payloads written before the option existed.
    #[serde(default, skip_serializing_if = "WindowsApps::is_disabled")]
    pub windows_apps: WindowsApps,
    /// Whether the new system installs Steam and the gaming tools. Absent in
    /// payloads written before the option existed.
    #[serde(default, skip_serializing_if = "Gaming::is_disabled")]
    pub gaming: Gaming,
    /// The web browser to install and make the default. Absent in payloads
    /// written before the choice existed, which means Chromium.
    #[serde(default, skip_serializing_if = "Browser::is_default")]
    pub browser: Browser,
    /// The developer tools to install after the first boot. Absent when none
    /// were chosen.
    #[serde(default, skip_serializing_if = "DeveloperTools::is_none")]
    pub developer_tools: DeveloperTools,
    /// Whether to set up Android apps. Absent in payloads written before the
    /// option existed, which means it was never offered.
    #[serde(default, skip_serializing_if = "AndroidApps::is_disabled")]
    pub android_apps: AndroidApps,
}

/// Whether the hardware-accelerated AI stack is installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiFeatures {
    #[default]
    Disabled,
    Enabled,
}

impl AiFeatures {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// How much AI the installed system gets, least first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiLevel {
    /// Written as `off`.
    #[default]
    Off,
    /// Written as `minimal`.
    Minimal,
    /// Written as `advanced`.
    Advanced,
}

/// Whether Windows programs run on the installed system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowsApps {
    #[default]
    Disabled,
    Enabled,
}

impl WindowsApps {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// Whether Steam, Lutris, gamescope, MangoHud and GameMode are installed on
/// the first boot that is online.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gaming {
    #[default]
    Disabled,
    Enabled,
}

impl Gaming {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// Whether Android apps run on the installed system, and from which image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AndroidApps {
    #[default]
    Disabled,
    /// `google_play` picks the image that ships Google Play.
    Enabled { google_play: bool },
}

impl AndroidApps {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// The web browser the installed system uses. Only Chromium is on the live
/// image; the others download after the first boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Browser {
    /// Written as `brave`.
    Brave,
    /// Written as `chrome`.
    Chrome,
    /// Written as `chromium`.
    #[default]
    Chromium,
    /// Written as `firefox`.
    Firefox,
}

impl Browser {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The developer tools the installed system downloads after the first boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[serde(deny_unknown_fields)]
pub struct DeveloperTools {
    pub claude_code: bool,
    pub codex: bool,
    pub cursor: bool,
}

impl DeveloperTools {
    fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// How swap is provided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub enum SwapPlan {
    /// No swap at all.
    None,
    /// A swapfile inside the root filesystem, `size_bytes` large. Preferred over
    /// a partition: it can be resized later without touching the partition
    /// table, which on a disk shared with Windows is worth a lot.
    File { size_bytes: u64 },
    /// A dedicated swap partition carved out of the allocated region.
    Partition { size_bytes: u64 },
}

impl AiLevel {
    pub const ALL: [Self; 3] = [Self::Off, Self::Minimal, Self::Advanced];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Minimal => "Minimal",
            Self::Advanced => "Advanced",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::Off => "No downloads. Nothing reads your screen.",
            Self::Minimal => "Voice tools that run when you ask.",
            Self::Advanced => "Help that knows what you are working on.",
        }
    }

    /// Whether the install sets up AI acceleration at all.
    pub const fn features(self) -> AiFeatures {
        match self {
            Self::Off => AiFeatures::Disabled,
            Self::Minimal | Self::Advanced => AiFeatures::Enabled,
        }
    }
}

/// A payload answers only "AI or not". "AI" means the minimal level, because
/// nobody chose the features that read the screen.
impl From<AiFeatures> for AiLevel {
    fn from(features: AiFeatures) -> Self {
        match features {
            AiFeatures::Disabled => Self::Off,
            AiFeatures::Enabled => Self::Minimal,
        }
    }
}

/// The level a payload chose, or the one its older yes or no answer means.
impl From<&Install> for AiLevel {
    fn from(install: &Install) -> Self {
        install
            .ai_level
            .unwrap_or_else(|| install.ai_features.into())
    }
}

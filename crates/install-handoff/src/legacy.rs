use serde::de::Error as _;
use serde_json::Value;

use crate::Oobe;

/// Version 1 used the same Windows fields for Linux and Windows. It recorded no host OS.
pub(super) fn decode(json: &str) -> serde_json::Result<Oobe> {
    let mut value: Value = serde_json::from_str(json)?;
    if ["host_os", "platform", "release_version"]
        .iter()
        .any(|key| value.get(key).is_some())
    {
        return Err(serde_json::Error::custom("mixed handoff versions"));
    }
    for (section, old, new) in [
        ("install", "keep_windows", "keep_host"),
        ("target", "windows_partuuid", "host_partuuid"),
        ("target", "windows_disk_number", "host_disk_number"),
    ] {
        let fields = value
            .get_mut(section)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| serde_json::Error::custom("missing legacy section"))?;
        let field = fields
            .remove(old)
            .ok_or_else(|| serde_json::Error::custom("missing legacy host field"))?;
        if fields.insert(new.into(), field).is_some() {
            return Err(serde_json::Error::custom("ambiguous host field"));
        }
    }
    if let Some(install) = value.get_mut("install").and_then(Value::as_object_mut) {
        install.remove("root_filesystem");
        install.remove("distro");
    }
    value["host_os"] = "unknown".into();
    value["platform"] = "x86_64".into();
    value["release_version"] = "".into();
    let mut handoff: Oobe = serde_json::from_value(value)?;
    handoff.install.auto_install = false;
    let target = &mut handoff.target;
    for identifier in [
        &mut target.esp_partuuid,
        &mut target.windows_partuuid,
        &mut handoff.staging.partuuid,
    ]
    .into_iter()
    .chain(target.disk_guid.iter_mut())
    {
        *identifier = uuid::Uuid::parse_str(identifier)
            .map_err(serde_json::Error::custom)?
            .to_string();
    }
    Ok(handoff)
}

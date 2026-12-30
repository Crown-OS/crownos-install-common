use install_handoff::{AiLevel, AndroidApps, Browser, Gaming, Oobe, WindowsApps};
use serde_json::{Result, Value, json};

const LEGACY: &str = r#"{
      "schema_version": 1,
      "generated_by": "windows-migration-assistant 0.1.0",
      "generated_at_unix": 1756000000,
      "install": {
        "auto_install": false,
        "allocated_bytes": 137438953472,
        "swap": { "kind": "file", "size_bytes": 8589934592 },
        "keep_windows": true
      },
      "target": {
        "esp_partuuid": "0fc63daf-8483-4772-8e79-3d69d8477de4",
        "esp_size_bytes": 272629760,
        "windows_partuuid": "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
        "disk_guid": "01234567-89ab-cdef-0123-456789abcdef",
        "windows_disk_number": 0,
        "expected_free_start_bytes": 429496729600,
        "expected_free_bytes": 137438953472,
        "logical_sector_size": 512
      },
      "staging": {
        "kind": "partition",
        "partuuid": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "base_dir": "EFI/ArchStage",
        "reclaim_after_install": true
      },
      "user": {
        "username": "crown",
        "full_name": "Crown User",
        "hostname": "crownos",
        "autologin": false
      },
      "locale": {
        "locale": "en_US.UTF-8",
        "keymap": "us",
        "timezone": "Europe/Berlin"
      }
    }"#;

fn current() -> Result<Oobe> {
    let mut payload = Oobe::from_json(LEGACY)?;
    payload.schema_version = 2;
    payload.host_os = "linux".to_owned();
    payload.platform = "arm64".to_owned();
    payload.release_version = "0.6.0".to_owned();
    Ok(payload)
}

#[test]
fn legacy_files_are_read_only_and_always_require_confirmation() -> Result<()> {
    let legacy =
        Oobe::from_json(&LEGACY.replace("\"auto_install\": false", "\"auto_install\": true"))?;
    let upper_case = LEGACY.replace(
        "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}",
    );
    assert_eq!(Oobe::from_json(&upper_case)?, legacy);
    assert_eq!(legacy.schema_version, 1);
    assert_eq!(legacy.platform, "x86_64");
    assert!(!legacy.install.auto_install);
    assert!(legacy.to_json().is_err());
    assert_eq!(legacy.install.browser, Browser::Chromium);
    assert_eq!(legacy.install.gaming, Gaming::Disabled);
    Ok(())
}

#[test]
fn both_hosts_use_the_same_platform_neutral_contract() -> Result<()> {
    for host in ["linux", "windows"] {
        for platform in ["x86_64", "arm64", "snapdragon"] {
            let mut payload = current()?;
            payload.host_os = host.to_owned();
            payload.platform = platform.to_owned();
            let text = payload.to_json()?;
            let json: Value = serde_json::from_str(&text)?;
            assert_eq!(json["install"]["keep_host"], true);
            assert_eq!(
                json["target"]["host_partuuid"],
                payload.target.windows_partuuid
            );
            assert_eq!(json["target"]["host_disk_number"], 0);
            for forbidden in [
                "keep_windows",
                "windows_partuuid",
                "windows_disk_number",
                "password",
                "secret",
                "hash",
            ] {
                assert!(!text.contains(forbidden));
            }
            assert_eq!(Oobe::from_json(&text)?, payload);
        }
    }
    Ok(())
}

#[test]
fn app_selections_survive_a_round_trip() -> Result<()> {
    let mut payload = current()?;
    payload.platform = "x86_64".to_owned();
    payload.install.ai_level = Some(AiLevel::Advanced);
    payload.install.windows_apps = WindowsApps::Enabled;
    payload.install.android_apps = AndroidApps::Enabled { google_play: true };
    payload.install.browser = Browser::Firefox;
    payload.install.gaming = Gaming::Enabled;
    payload.install.developer_tools.codex = true;
    assert_eq!(Oobe::from_json(&payload.to_json()?)?, payload);
    Ok(())
}

#[test]
fn invalid_or_ambiguous_handoffs_are_rejected() -> Result<()> {
    let payload = current()?;
    let original: Value = serde_json::from_str(&payload.to_json()?)?;
    for (section, key, value) in [
        ("user", "password", json!("forbidden")),
        ("locale", "keymap", json!("us\nother")),
        ("locale", "timezone", json!("../etc")),
        ("install", "keep_host", json!(false)),
        ("install", "auto_install", json!(true)),
        ("install", "keep_windows", json!(true)),
        ("target", "windows_partuuid", json!("duplicate")),
        ("target", "logical_sector_size", json!(0)),
        ("target", "host_partuuid", json!(payload.staging.partuuid)),
        (
            "target",
            "esp_partuuid",
            json!("00000000-0000-0000-0000-000000000000"),
        ),
        ("target", "expected_free_bytes", json!(u64::MAX)),
        ("staging", "partuuid", json!("../sda1")),
        ("staging", "base_dir", json!("../EFI")),
        ("staging", "kind", json!("esp")),
    ] {
        let mut data = original.clone();
        data[section][key] = value;
        assert!(
            Oobe::from_json(&data.to_string()).is_err(),
            "{section}.{key}"
        );
    }
    for (key, value) in [
        ("schema_version", json!(0)),
        ("schema_version", json!(1)),
        ("schema_version", json!(3)),
        ("host_os", json!("unknown")),
        ("platform", json!("apple-silicon")),
        ("release_version", json!("../other")),
    ] {
        let mut data = original.clone();
        data[key] = value;
        assert!(Oobe::from_json(&data.to_string()).is_err(), "{key}");
    }
    Ok(())
}

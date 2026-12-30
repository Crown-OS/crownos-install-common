use install_catalog::{Catalog, CatalogError};
use install_platform::{Architecture, Host, Machine, Platform};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};

fn release(host: &str, arch: &str, platform: &str, models: &[&str]) -> Value {
    let artifact = json!({"url":"https://download.crownos.org/test.bin","mirrors":[],
        "size":10,"sha256":"ab".repeat(32),"signature":"https://download.crownos.org/test.sig"});
    let paths = match platform {
        "apple-silicon" | "mac-intel" => vec![],
        "x86_64" => vec![
            "crownos/boot/x86_64/vmlinuz-linux",
            "crownos/boot/x86_64/initramfs-linux.img",
            "crownos/x86_64/airootfs.sfs",
        ],
        _ => vec![
            "crownos/boot/aarch64/crownos.efi",
            "crownos/aarch64/airootfs.sfs",
        ],
    };
    let payload: Vec<_> = paths
        .iter()
        .map(|path| json!({"path":path,"size":1,"sha256":"bc".repeat(32)}))
        .collect();
    json!({"host":host,"architecture":arch,"platform":platform,"models":models,"status":"stable",
        "version":"1.2.3","minimum_assistant":"0.1.0","handoff_version":2,"limitations":[],
        "guide":"https://crownos.org/download","assistant":artifact,"image":artifact,"payload":payload})
}

fn catalog(entries: &[Value], floor: u64) -> Result<Catalog, CatalogError> {
    let key =
        Ed25519KeyPair::from_seed_unchecked(&[18; 32]).map_err(|_| CatalogError::Signature)?;
    let data = serde_json::to_vec(&json!({"schema_version":1,"sequence":10,"entries":entries}))?;
    let signature = hex::encode(key.sign(&data));
    let public = hex::encode(key.public_key());
    assert!(matches!(
        Catalog::verify(&data[1..], &signature, &public, 0),
        Err(CatalogError::Signature)
    ));
    Catalog::verify(&data, &signature, &public, floor)
}

#[test]
fn selects_the_native_assistant_and_only_the_qualified_image() -> Result<(), CatalogError> {
    use Architecture::{Aarch64, X86_64};
    use Host::{Linux, MacOS, Windows};
    let matrix = [
        (Windows, X86_64, Platform::X86_64, ""),
        (Linux, X86_64, Platform::X86_64, ""),
        (Windows, Aarch64, Platform::Arm64, "ACPI-01"),
        (Linux, Aarch64, Platform::Arm64, "ACPI-01"),
        (Windows, Aarch64, Platform::Snapdragon, "Laptop-X"),
        (Linux, Aarch64, Platform::Snapdragon, "Laptop-X"),
        (MacOS, Aarch64, Platform::AppleSilicon, "Mac14,2"),
        (MacOS, X86_64, Platform::MacIntel, "iMac19,1"),
    ];
    let mut entries = Vec::new();
    for (host, arch, platform, model) in matrix {
        let host = match host {
            Windows => "windows",
            Linux => "linux",
            MacOS => "macos",
        };
        let models = if model.is_empty() {
            vec![]
        } else {
            vec![model]
        };
        entries.push(release(
            host,
            if arch == X86_64 { "x86_64" } else { "aarch64" },
            platform.id(),
            &models,
        ));
    }
    let catalog = catalog(&entries, 10)?;
    for (host, architecture, platform, model) in matrix {
        let machine = Machine {
            host,
            architecture,
            models: vec![model.to_owned()],
        };
        assert_eq!(catalog.select(&machine, "0.1.0", false)?.platform, platform);
        assert!(matches!(
            catalog.select(&machine, "0.0.9", true),
            Err(CatalogError::UpdateAssistant)
        ));
    }
    Ok(())
}

#[test]
fn rejects_stale_ambiguous_or_unsafe_entries() -> Result<(), CatalogError> {
    let entry = release("linux", "aarch64", "snapdragon", &["fixture"]);
    let machine = Machine {
        host: Host::Linux,
        architecture: Architecture::Aarch64,
        models: vec!["fixture".to_owned()],
    };
    assert!(matches!(
        catalog(std::slice::from_ref(&entry), 11),
        Err(CatalogError::Stale)
    ));
    let ambiguous = catalog(&[entry.clone(), entry.clone()], 0)?;
    assert!(matches!(
        ambiguous.select(&machine, "1.0.0", true),
        Err(CatalogError::Ambiguous)
    ));
    for (field, invalid) in [
        ("/payload/0/path", json!("../../firmware")),
        ("/payload/1/size", json!(4294967296u64)),
        ("/models", json!(["qcom,x1e80100"])),
        ("/models", json!([])),
        ("/image/url", json!("http://example.invalid/file")),
        ("/host", json!("macos")),
    ] {
        let mut candidate = entry.clone();
        *candidate
            .pointer_mut(field)
            .ok_or(CatalogError::Invalid("test pointer"))? = invalid;
        assert!(catalog(&[candidate], 0).is_err(), "{field}");
    }
    let mut preview = entry;
    preview["status"] = json!("preview");
    let catalog = catalog(&[preview], 0)?;
    assert!(matches!(
        catalog.select(&machine, "1.0.0", false),
        Err(CatalogError::Preview)
    ));
    assert!(catalog.select(&machine, "1.0.0", true).is_ok());
    let unknown = Machine {
        models: vec!["unknown".to_owned()],
        ..machine
    };
    assert!(matches!(
        catalog.select(&unknown, "1.0.0", true),
        Err(CatalogError::Unsupported)
    ));
    Ok(())
}

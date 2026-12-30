//! C interface for the native macOS installer.
use std::ffi::{CStr, c_char, c_int};

use install_catalog::Catalog;
use install_platform::{Architecture, Host, Machine};

fn select(fields: [&str; 6]) -> Result<Vec<u8>, c_int> {
    let [bytes, signature, key, host, architecture, model] = fields;
    let host = match host {
        "windows" => Host::Windows,
        "linux" => Host::Linux,
        "macos" => Host::MacOS,
        _ => return Err(1),
    };
    let architecture = match architecture {
        "x86_64" => Architecture::X86_64,
        "aarch64" => Architecture::Aarch64,
        _ => return Err(1),
    };
    let machine = Machine {
        host,
        architecture,
        models: if model.is_empty() {
            vec![]
        } else {
            vec![model.to_owned()]
        },
    };
    let catalog = Catalog::verify(bytes.as_bytes(), signature, key, 0).map_err(|_| 2)?;
    let entry = catalog
        .select(&machine, env!("CARGO_PKG_VERSION"), false)
        .map_err(|_| 2)?;
    serde_json::to_vec(entry).map_err(|_| 2)
}

/// Select a stable release and write a NUL-terminated UTF-8 JSON entry.
///
/// # Safety
/// Non-null inputs must point to readable NUL-terminated strings. The caller
/// must own a distinct output buffer with at least `capacity` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crownos_catalog_select(
    catalog_json: *const c_char,
    signature: *const c_char,
    key: *const c_char,
    host: *const c_char,
    architecture: *const c_char,
    model: *const c_char,
    output: *mut c_char,
    capacity: usize,
) -> c_int {
    if output.is_null() || capacity == 0 {
        return 1;
    }
    // SAFETY: the caller gives exclusive access to this buffer.
    let buffer = unsafe { std::slice::from_raw_parts_mut(output.cast::<u8>(), capacity) };
    buffer[0] = 0;
    let mut fields = [""; 6];
    for (field, ptr) in
        fields
            .iter_mut()
            .zip([catalog_json, signature, key, host, architecture, model])
    {
        if ptr.is_null() {
            return 1;
        }
        // SAFETY: all non-null inputs must be valid C strings.
        let Ok(text) = unsafe { CStr::from_ptr(ptr) }.to_str() else {
            return 1;
        };
        *field = text;
    }
    let result = match select(fields) {
        Ok(bytes) => bytes,
        Err(status) => return status,
    };
    if result.len() >= capacity {
        return 3;
    }
    buffer[..result.len()].copy_from_slice(&result);
    buffer[result.len()] = 0;
    0
}

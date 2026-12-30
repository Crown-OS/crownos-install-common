use crate::{Architecture, PlatformError};
use windows_sys::Win32::System::{
    Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
    SystemInformation::{IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64},
    Threading::{GetCurrentProcess, IsWow64Process2},
};
use windows_sys::core::w;

pub(super) fn native_architecture() -> Result<Architecture, PlatformError> {
    let mut process = 0;
    let mut native = 0;
    // The process handle is borrowed. Both output fields live for the call.
    if unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) } == 0 {
        return Err(PlatformError::Unsupported);
    }
    match native {
        IMAGE_FILE_MACHINE_AMD64 => Ok(Architecture::X86_64),
        IMAGE_FILE_MACHINE_ARM64 => Ok(Architecture::Aarch64),
        _ => Err(PlatformError::Unsupported),
    }
}

pub fn native_models() -> Result<Vec<String>, PlatformError> {
    let mut buffer = [0_u16; 512];
    let mut size = size_of_val(&buffer) as u32;
    // RegGetValueW takes the size of the writable buffer in bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\BIOS"),
            w!("SystemProductName"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return Err(PlatformError::UnknownModel);
    }
    let end = buffer
        .iter()
        .position(|&unit| unit == 0)
        .ok_or(PlatformError::UnknownModel)?;
    let model = String::from_utf16(&buffer[..end]).map_err(|_| PlatformError::UnknownModel)?;
    if model.trim().is_empty() {
        return Err(PlatformError::UnknownModel);
    }
    Ok(vec![model.trim().to_owned()])
}

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use crate::{DownloadError, Fetch};
use install_catalog::FileDigest;
use sha2::{Digest, Sha256};
use url::Url;

pub fn verify(path: &Path, file: &FileDigest) -> Result<(), DownloadError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() != file.size {
        return Err(DownloadError::Integrity);
    }
    let mut digest = Sha256::new();
    let mut input = File::open(path)?.take(file.size);
    let read = std::io::copy(&mut input, &mut digest)?;
    if read != file.size || hex::encode(digest.finalize()) != file.sha256 {
        return Err(DownloadError::Integrity);
    }
    Ok(())
}

/// Recheck the exact bytes that cross from the desktop user to the private working directory.
pub fn copy_verified(source: &Path, to: &Path, file: &FileDigest) -> Result<(), DownloadError> {
    if !fs::symlink_metadata(source)?.is_file() {
        return Err(DownloadError::Integrity);
    }
    let mut input = File::open(source)?.take(file.size.saturating_add(1));
    let mut output = File::create_new(to)?;
    std::io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    verify(to, file)
}

pub fn download(
    fetch: &impl Fetch,
    urls: &[Url],
    file: &FileDigest,
    to: &Path,
    mut progress: impl FnMut(u64) -> bool,
) -> Result<(), DownloadError> {
    if verify(to, file).is_ok() {
        return if progress(file.size) {
            Ok(())
        } else {
            Err(DownloadError::Canceled)
        };
    }
    let partial = to.with_added_extension("part");
    if fs::symlink_metadata(&partial).is_ok_and(|meta| !meta.is_file()) {
        return Err(DownloadError::Integrity);
    }
    // Windows denies reads through a second file handle while the writer holds a lock.
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(to.with_added_extension("lock"))?;
    lock.try_lock().map_err(std::io::Error::from)?;
    let mut output = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&partial)?;
    let mut error = DownloadError::Address;
    for url in urls {
        let mut start = output.metadata()?.len();
        if start >= file.size {
            if verify(&partial, file).is_ok() {
                drop(output);
                fs::rename(&partial, to)?;
                return Ok(());
            }
            output.set_len(0)?;
            start = 0;
        }
        if !progress(start) {
            return Err(DownloadError::Canceled);
        }
        let result = (|| {
            let response = fetch.get(url, start, file.size)?;
            if response.start != 0 && response.start != start {
                return Err(DownloadError::Range);
            }
            output.set_len(response.start)?;
            output.seek(SeekFrom::Start(response.start))?;
            let mut position = response.start;
            let mut buffer = vec![0u8; 256 * 1024];
            let mut input = response.body;
            loop {
                let read = input.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                position += read as u64;
                if position > file.size {
                    output.set_len(0)?;
                    return Err(DownloadError::Limit);
                }
                output.write_all(&buffer[..read])?;
                if !progress(position) {
                    return Err(DownloadError::Canceled);
                }
            }
            output.sync_data()?;
            if position != file.size {
                return Err(DownloadError::Integrity);
            }
            verify(&partial, file)
        })();
        match result {
            Ok(()) => {
                drop(output);
                fs::rename(&partial, to)?;
                return Ok(());
            }
            Err(DownloadError::Canceled) => return Err(DownloadError::Canceled),
            Err(failure) => error = failure,
        }
    }
    Err(error)
}

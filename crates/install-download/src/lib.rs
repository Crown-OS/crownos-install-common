//! Resumable, bounded transfers to an unprivileged cache. Only verified files become visible.
mod http;
mod transfer;

pub use http::{Client, SignedCatalog};
pub use transfer::{copy_verified, download, verify};

use std::{io::Read, path::Path};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("Cannot read or write the installation files: {0}")]
    Io(#[from] std::io::Error),
    #[error("Cannot download the installation files: {0}")]
    Request(#[source] Box<ureq::Error>),
    #[error("Invalid download address")]
    Address,
    #[error("The server returned the wrong byte range")]
    Range,
    #[error("The file size or SHA-256 checksum did not match the signed catalog")]
    Integrity,
    #[error("The file exceeds the size limit")]
    Limit,
    #[error("The download was canceled")]
    Canceled,
}

pub struct Response {
    pub start: u64,
    pub body: Box<dyn Read>,
}

pub trait Fetch {
    fn get(&self, url: &Url, start: u64, size: u64) -> Result<Response, DownloadError>;
}

pub fn payload_urls(
    image: &install_catalog::Artifact,
    path: &str,
) -> Result<Vec<Url>, DownloadError> {
    if Path::new(path)
        .components()
        .any(|component| !matches!(component, std::path::Component::Normal(_)))
        || !path.starts_with("crownos/")
        || path.contains(['%', '?', '#', '\\'])
    {
        return Err(DownloadError::Address);
    }
    std::iter::once(&image.url)
        .chain(&image.mirrors)
        .map(|url| {
            Url::parse(url)
                .and_then(|base| base.join(&format!("payload/{path}")))
                .map_err(|_| DownloadError::Address)
        })
        .collect()
}

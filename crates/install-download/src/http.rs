use std::{io::Read, time::Duration};

use crate::{DownloadError, Fetch, Response};
use install_catalog::{Catalog, MAX_CATALOG_BYTES};
use url::Url;

const PUBLIC_ORIGIN: &str = "https://download.crownos.org";

pub struct SignedCatalog {
    pub bytes: Vec<u8>,
    pub signature: String,
}

impl SignedCatalog {
    pub fn verify(
        &self,
        key: &str,
        minimum: u64,
    ) -> Result<Catalog, install_catalog::CatalogError> {
        Catalog::verify(&self.bytes, &self.signature, key, minimum)
    }
}

pub struct Client(ureq::Agent);

impl Default for Client {
    fn default() -> Self {
        Self(
            ureq::AgentBuilder::new()
                .https_only(true)
                .timeout_connect(Duration::from_secs(15))
                .timeout_read(Duration::from_secs(45))
                .redirects(5)
                .build(),
        )
    }
}

impl Client {
    pub fn catalog(&self) -> Result<SignedCatalog, DownloadError> {
        let response = self
            .0
            .get(&format!("{PUBLIC_ORIGIN}/catalog.json"))
            .set("Cache-Control", "no-cache")
            .call()
            .map_err(request_error)?;
        let signature = match response.header("X-CrownOS-Signature") {
            Some(value) => value.to_owned(),
            None => {
                let detached = self
                    .0
                    .get(&format!("{PUBLIC_ORIGIN}/catalog.sig"))
                    .call()
                    .map_err(request_error)?;
                let mut signature = String::new();
                detached
                    .into_reader()
                    .take(131)
                    .read_to_string(&mut signature)?;
                if signature.len() > 130 {
                    return Err(DownloadError::Limit);
                }
                signature
            }
        };
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MAX_CATALOG_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_CATALOG_BYTES {
            return Err(DownloadError::Limit);
        }
        Ok(SignedCatalog { bytes, signature })
    }
}

fn request_error(error: ureq::Error) -> DownloadError {
    DownloadError::Request(Box::new(error))
}

impl Fetch for Client {
    fn get(&self, url: &Url, start: u64, size: u64) -> Result<Response, DownloadError> {
        let mut request = self.0.get(url.as_str()).set("Accept-Encoding", "identity");
        if start != 0 {
            request = request.set("Range", &format!("bytes={start}-"));
        }
        let response = request.call().map_err(request_error)?;
        let position = match response.status() {
            200 => 0,
            206 if size > start
                && response.header("Content-Range")
                    == Some(format!("bytes {start}-{}/{size}", size - 1).as_str()) =>
            {
                start
            }
            _ => return Err(DownloadError::Range),
        };
        if let Some(length) = response.header("Content-Length")
            && length.parse::<u64>().ok() != Some(size - position)
        {
            return Err(DownloadError::Range);
        }
        Ok(Response {
            start: position,
            body: response.into_reader(),
        })
    }
}

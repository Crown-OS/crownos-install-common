use install_catalog::FileDigest;
use install_download::{DownloadError, Fetch, Response, copy_verified, download};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, fs, io::Cursor};
use url::Url;

#[derive(Default)]
struct Mirror(RefCell<Vec<u64>>);
impl Fetch for Mirror {
    fn get(&self, url: &Url, start: u64, _: u64) -> Result<Response, DownloadError> {
        self.0.borrow_mut().push(start);
        let (start, body) = match url.path() {
            "/lost" => (0, b"abc".to_vec()),
            "/bad" => (0, b"abcdef!".to_vec()),
            "/tamper" => (0, b"abcdeg".to_vec()),
            "/range" => (start, b"abcdef"[start as usize..].to_vec()),
            "/wrong" => (start + 2, b"cdef".to_vec()),
            _ => (0, b"abcdef".to_vec()),
        };
        Ok(Response {
            start,
            body: Box::new(Cursor::new(body)),
        })
    }
}
fn file() -> FileDigest {
    FileDigest {
        path: "fixture".to_owned(),
        sha256: hex::encode(Sha256::digest(b"abcdef")),
        size: 6,
    }
}
#[test]
fn interrupted_download_resumes_across_mirrors() -> Result<(), Box<dyn std::error::Error>> {
    for mode in ["range", "full"] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test");
        let mirror = Mirror::default();
        let first = Url::parse("https://fixture.invalid/lost")?;
        download(
            &mirror,
            &[first.clone(), first.join(mode)?],
            &file(),
            &path,
            |_| true,
        )?;
        assert_eq!(fs::read(&path)?, b"abcdef");
        assert_eq!(*mirror.0.borrow(), [0, 3]);
        download(&mirror, &[], &file(), &path, |_| true)?;
        copy_verified(&path, &dir.path().join("private"), &file())?;
    }
    Ok(())
}
#[test]
fn no_corrupt_or_canceled_file_is_published() -> Result<(), Box<dyn std::error::Error>> {
    for mode in ["lost", "bad", "tamper", "wrong", "cancel"] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test");
        let url = Url::parse(&format!("https://fixture.invalid/{mode}"))?;
        assert!(
            download(&Mirror::default(), &[url], &file(), &path, |n| mode
                != "cancel"
                || n < 2)
            .is_err()
        );
        assert!(!path.exists());
    }
    Ok(())
}

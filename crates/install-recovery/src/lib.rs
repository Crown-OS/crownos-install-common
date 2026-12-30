//! A write-ahead record for one installation. Never replay a disk or firmware change.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Checkpoint {
    Reviewed {
        disk: Uuid,
        host: Uuid,
        esp: Uuid,
        original_bytes: u64,
        planned_bytes: u64,
        start: u64,
        allocation: u64,
        platform: String,
        release: String,
    },
    ResizeStarted,
    SpaceVerified,
    CreateStarted {
        offset: u64,
        size: u64,
    },
    CopyStarted {
        partition: Uuid,
    },
    PayloadVerified,
    BootWriteStarted {
        entry: u16,
    },
    BootScheduled {
        entry: u16,
    },
    CleanupStarted {
        partition: Uuid,
    },
    TemporaryPartitionRemoved,
}

#[derive(Debug, Error)]
pub enum JournalError {
    #[error(
        "A previous installation has a recovery record at {0}. Check the disk layout and pending boot entry before any further changes."
    )]
    Pending(String),
    #[error("Could not persist the installation record: {0}")]
    Io(#[from] io::Error),
    #[error("Invalid installation record: {0}")]
    Json(#[from] serde_json::Error),
    #[error("A journal must start with the reviewed disk layout.")]
    MissingLayout,
}

pub struct Journal(File);

impl Journal {
    pub fn check_available(path: &Path) -> Result<(), JournalError> {
        match fs::symlink_metadata(path) {
            Ok(_) => Err(JournalError::Pending(path.display().to_string())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn begin(path: &Path, reviewed: &Checkpoint) -> Result<Self, JournalError> {
        if !matches!(reviewed, Checkpoint::Reviewed { .. }) {
            return Err(JournalError::MissingLayout);
        }
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        fs::create_dir_all(directory)?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut journal = match options.open(path) {
            Ok(file) => Self(file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(JournalError::Pending(path.display().to_string()));
            }
            Err(error) => return Err(error.into()),
        };
        journal.record(reviewed)?;
        #[cfg(unix)]
        for parent in directory
            .ancestors()
            .take_while(|value| !value.as_os_str().is_empty())
        {
            File::open(parent)?.sync_all()?;
        }
        Ok(journal)
    }

    pub fn record(&mut self, checkpoint: &Checkpoint) -> Result<(), JournalError> {
        let mut line = serde_json::to_vec(checkpoint)?;
        line.push(b'\n');
        self.0.write_all(&line)?;
        self.0.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interruption_and_concurrent_execution_never_overwrite_evidence()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("migration/pending.jsonl");
        let reviewed = Checkpoint::Reviewed {
            disk: Uuid::new_v4(),
            host: Uuid::new_v4(),
            esp: Uuid::new_v4(),
            original_bytes: 20,
            planned_bytes: 15,
            start: 15,
            allocation: 5,
            platform: "arm64".into(),
            release: "1.0.0".into(),
        };
        Journal::check_available(&path)?;
        let mut journal = Journal::begin(&path, &reviewed)?;
        assert!(matches!(
            Journal::begin(&path, &reviewed),
            Err(JournalError::Pending(_))
        ));
        journal.record(&Checkpoint::ResizeStarted)?;
        drop(journal);
        assert!(Journal::check_available(&path).is_err());
        let entries = fs::read_to_string(&path)?
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<Vec<Checkpoint>, _>>()?;
        assert_eq!(entries, [reviewed, Checkpoint::ResizeStarted]);
        fs::write(&path, b"{")?;
        assert!(Journal::check_available(&path).is_err());
        Ok(())
    }
}

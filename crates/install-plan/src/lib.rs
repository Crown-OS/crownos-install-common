//! Unallocated space on a GPT disk. All units are bytes.
use thiserror::Error;

const ALIGNMENT: u64 = 1024 * 1024;
const MIN_GPT_ARRAY_BYTES: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Region {
    pub start: u64,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum LayoutError {
    #[error("The disk size or sector size is invalid.")]
    BadDisk,
    #[error("A partition is missing, overlaps another partition, or extends past the disk.")]
    BadPartition,
}

impl Region {
    /// The first and last MiB stay clear of the GPT and its backup.
    pub fn largest_gap(
        disk_size: u64,
        logical_sector_size: u32,
        partitions: impl IntoIterator<Item = Self>,
    ) -> Result<Option<Self>, LayoutError> {
        let sector = u64::from(logical_sector_size);
        if !matches!(sector, 512 | 4096)
            || disk_size <= 2 * ALIGNMENT
            || !disk_size.is_multiple_of(sector)
        {
            return Err(LayoutError::BadDisk);
        }
        let mut cursor = 0;
        let mut largest = None;
        let mut gap_before = |end: u64, start: u64| {
            let aligned =
                start.max(ALIGNMENT).saturating_add(ALIGNMENT - 1) / ALIGNMENT * ALIGNMENT;
            let limit = end.min(disk_size - ALIGNMENT) / ALIGNMENT * ALIGNMENT;
            let size = limit.saturating_sub(aligned);
            if size > largest.map_or(0, |gap: Self| gap.size) {
                largest = Some(Self {
                    start: aligned,
                    size,
                });
            }
        };
        for partition in partitions {
            if partition.start < cursor
                || partition.size == 0
                || partition.start < 2 * sector + MIN_GPT_ARRAY_BYTES
                || !partition.start.is_multiple_of(sector)
                || !partition.size.is_multiple_of(sector)
                || partition.size
                    > (disk_size - sector - MIN_GPT_ARRAY_BYTES).saturating_sub(partition.start)
            {
                return Err(LayoutError::BadPartition);
            }
            gap_before(partition.start, cursor);
            cursor = partition.start + partition.size;
        }
        if cursor == 0 {
            return Err(LayoutError::BadPartition);
        }
        gap_before(disk_size, cursor);
        Ok(largest)
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.start.saturating_add(other.size)
            && other.start < self.start.saturating_add(self.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(start: u64, size: u64) -> Region {
        Region {
            start: start * ALIGNMENT,
            size: size * ALIGNMENT,
        }
    }

    #[test]
    fn prefers_largest_internal_or_trailing_extent_with_room_for_gpt() -> Result<(), LayoutError> {
        let partitions = [region(1, 8), region(19, 1)];
        assert_eq!(
            Region::largest_gap(26 * ALIGNMENT, 512, partitions)?,
            Some(region(9, 10))
        );
        assert_eq!(
            Region::largest_gap(48 * ALIGNMENT, 4096, partitions)?,
            Some(region(20, 27))
        );
        assert_eq!(
            Region::largest_gap(10 * ALIGNMENT, 512, [region(1, 8)])?,
            None
        );
        assert!(!region(9, 10).overlaps(region(19, 1)));
        assert!(region(9, 11).overlaps(region(19, 1)));
        Ok(())
    }

    #[test]
    fn invalid_or_incomplete_layout_is_never_free_space() {
        for partitions in [
            vec![],
            vec![region(1, 8), region(7, 2)],
            vec![region(3, 9)],
            vec![region(1, 9)],
            vec![Region {
                start: 512,
                size: ALIGNMENT,
            }],
            vec![Region {
                start: u64::MAX,
                size: 512,
            }],
        ] {
            assert!(Region::largest_gap(10 * ALIGNMENT, 512, partitions).is_err());
        }
        assert!(Region::largest_gap(10 * ALIGNMENT, 0, [region(1, 8)]).is_err());
    }
}

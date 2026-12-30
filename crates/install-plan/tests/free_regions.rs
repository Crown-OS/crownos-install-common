use install_plan::{LayoutError, Region};

const MIB: u64 = 1_048_576;

#[test]
fn the_largest_gap_excludes_partial_alignment_units_at_both_ends() -> Result<(), LayoutError> {
    for sector_size in [512, 4096] {
        let sector = u64::from(sector_size);
        let partitions = [
            Region {
                start: MIB,
                size: MIB + sector,
            },
            Region {
                start: 10 * MIB - sector,
                size: MIB + sector,
            },
        ];
        let free = Region::largest_gap(13 * MIB, sector_size, partitions)?;
        assert_eq!(
            free,
            Some(Region {
                start: 3 * MIB,
                size: 6 * MIB,
            })
        );
        assert!(free.is_some_and(|gap| partitions.iter().all(|part| !gap.overlaps(*part))));
    }
    Ok(())
}

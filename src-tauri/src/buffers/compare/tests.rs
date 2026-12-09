use super::*;
use crate::buffers::{BufferKind, BufferMetadata, Origin};
use crate::image_format::ImageFormat;
use crate::jobs::MemoryRegion;

fn origin(dump: bool) -> Origin {
    Origin {
        source: if dump { "dump" } else { "image.bin" }.into(),
        chip_name: dump.then(|| "SST39SF040".into()),
        region: MemoryRegion::Code,
        format: (!dump).then_some(ImageFormat::Bin),
        layout: None,
        stable_passes: None,
    }
}

fn publish(store: &BufferStore, dump: bool, bytes: Vec<u8>) -> BufferMetadata {
    let kind = if dump {
        BufferKind::Dump
    } else {
        BufferKind::Image
    };
    store.publish(kind, origin(dump), bytes).unwrap()
}

fn chip() -> Device {
    crate::support::find("SST39SF040", minipro_core::device::ProgrammerModel::T48).unwrap()
}

/// Publishes both buffers and compares them with the given run limit.
fn compare(
    image: Vec<u8>,
    dump: Vec<u8>,
    chip: Option<&Device>,
    limit: usize,
) -> (BufferStore, ComparisonSummary) {
    let store = BufferStore::default();
    let image = publish(&store, false, image);
    let dump = publish(&store, true, dump);
    let summary = store
        .compare_with_limit(&image.reference, &dump.reference, chip, limit)
        .unwrap();
    (store, summary)
}

fn jump(
    store: &BufferStore,
    summary: &ComparisonSummary,
    from: Option<usize>,
    forward: bool,
) -> Option<(usize, usize, bool)> {
    store
        .jump_to_difference(summary.token, from, forward)
        .unwrap()
        .map(|jump| (jump.run.start, jump.run.length, jump.wrapped))
}

#[test]
fn identical_buffers_have_no_differences() {
    let bytes: Vec<u8> = (0..1000).map(|i| i as u8).collect();
    let (store, summary) = compare(bytes.clone(), bytes, None, RUN_LIMIT);
    assert!(summary.identical);
    assert_eq!(summary.differing_bytes, 0);
    assert_eq!(summary.runs, 0);
    assert_eq!(summary.first, None);
    assert_eq!(summary.shorter, None);
    assert_eq!(summary.compared_bytes, 1000);
    assert_eq!(jump(&store, &summary, None, true), None);
    assert_eq!(jump(&store, &summary, Some(10), false), None);
}

#[test]
fn a_single_difference_is_one_run() {
    let image = vec![0x11; 300];
    let mut dump = image.clone();
    dump[130] = 0x22;
    let (store, summary) = compare(image, dump, None, RUN_LIMIT);
    assert!(!summary.identical);
    assert_eq!((summary.differing_bytes, summary.runs), (1, 1));
    assert_eq!((summary.first, summary.last), (Some(130), Some(130)));
    assert_eq!(jump(&store, &summary, None, true), Some((130, 1, false)));
    assert_eq!(
        store
            .comparison_window(summary.token, Side::Image, 128, 4)
            .unwrap(),
        [0x11, 0x11, 0x22, 0x11]
    );
    assert_eq!(
        store
            .comparison_window(summary.token, Side::Dump, 128, 4)
            .unwrap(),
        [0x11; 4]
    );
}

#[test]
fn runs_at_the_start_and_end_are_found_across_chunk_boundaries() {
    let image = vec![0u8; 200];
    let mut dump = image.clone();
    dump[..3].fill(1);
    dump[63..66].fill(1);
    dump[197..].fill(1);
    let (store, summary) = compare(image, dump, None, RUN_LIMIT);
    assert_eq!((summary.differing_bytes, summary.runs), (9, 3));
    assert_eq!((summary.first, summary.last), (Some(0), Some(199)));
    assert_eq!(jump(&store, &summary, None, true), Some((0, 3, false)));
    assert_eq!(jump(&store, &summary, Some(0), true), Some((63, 3, false)));
    assert_eq!(
        jump(&store, &summary, Some(64), true),
        Some((197, 3, false))
    );
    assert_eq!(jump(&store, &summary, None, false), Some((197, 3, false)));
}

#[test]
fn navigation_wraps_at_both_ends() {
    let image = vec![0u8; 100];
    let mut dump = image.clone();
    dump[10] = 1;
    dump[50..52].fill(1);
    let (store, summary) = compare(image, dump, None, RUN_LIMIT);
    assert_eq!(jump(&store, &summary, Some(9), true), Some((10, 1, false)));
    assert_eq!(jump(&store, &summary, Some(10), true), Some((50, 2, false)));
    assert_eq!(jump(&store, &summary, Some(51), true), Some((10, 1, true)));
    assert_eq!(jump(&store, &summary, Some(99), true), Some((10, 1, true)));
    assert_eq!(
        jump(&store, &summary, Some(51), false),
        Some((50, 2, false))
    );
    assert_eq!(
        jump(&store, &summary, Some(50), false),
        Some((10, 1, false))
    );
    assert_eq!(jump(&store, &summary, Some(10), false), Some((50, 2, true)));
    assert_eq!(jump(&store, &summary, Some(0), false), Some((50, 2, true)));
}

#[test]
fn without_a_chip_a_shorter_buffer_is_reported_and_its_tail_is_not_compared() {
    let mut dump = vec![0xAA; 150];
    dump[120..].fill(0xFF);
    let (store, summary) = compare(vec![0xAA; 100], dump, None, RUN_LIMIT);
    assert_eq!(summary.padded_to, None);
    assert_eq!(summary.compared_bytes, 100);
    assert_eq!(summary.differing_bytes, 0);
    assert!(!summary.identical);
    assert_eq!(
        summary.shorter,
        Some(Shorter {
            buffer: Side::Image,
            uncompared_bytes: 50
        })
    );
    assert_eq!(
        store
            .comparison_window(summary.token, Side::Dump, 96, 8)
            .unwrap(),
        [0xAA; 4]
    );
    let (_, summary) = compare(vec![0xAA; 150], vec![0xAA; 100], None, RUN_LIMIT);
    assert_eq!(summary.shorter.unwrap().buffer, Side::Dump);
}

#[test]
fn with_a_chip_a_short_image_is_padded_like_verify_does() {
    let chip = chip();
    let size = chip.code_memory_bytes();
    let mut dump = vec![0xFF; size];
    dump[..4].copy_from_slice(&[1, 2, 3, 4]);
    dump[size - 1] = 0;
    let (store, summary) = compare(vec![1, 2, 3, 9], dump, Some(&chip), RUN_LIMIT);
    assert_eq!(summary.chip_name.as_deref(), Some("SST39SF040"));
    assert_eq!(summary.padded_to, Some(size));
    assert_eq!(summary.shorter, None);
    assert_eq!(summary.compared_bytes, size);
    assert_eq!((summary.differing_bytes, summary.runs), (2, 2));
    assert_eq!((summary.first, summary.last), (Some(3), Some(size - 1)));
    assert_eq!(
        jump(&store, &summary, Some(3), true),
        Some((size - 1, 1, false))
    );
    assert_eq!(
        store
            .comparison_window(summary.token, Side::Dump, 2, 4)
            .unwrap(),
        [3, 9, 0xFF, 0xFF]
    );

    let (_, oversized) = compare(
        vec![0xFF; size + 1],
        vec![0xFF; size],
        Some(&chip),
        RUN_LIMIT,
    );
    assert!(oversized.image_exceeds_region);
    assert_eq!(oversized.padded_to, None);
    assert_eq!(oversized.shorter.unwrap().buffer, Side::Dump);
}

#[test]
fn the_run_index_is_capped_but_totals_and_navigation_stay_exact() {
    // Every other byte differs: 500 runs, only 8 indexed.
    let image = vec![0u8; 1000];
    let dump: Vec<u8> = (0..1000).map(|i| (i % 2) as u8).collect();
    let (store, summary) = compare(image, dump, None, 8);
    assert_eq!((summary.differing_bytes, summary.runs), (500, 500));
    assert_eq!((summary.indexed_runs, summary.run_limit), (8, 8));
    assert_eq!(summary.unindexed_from, Some(17));
    assert_eq!(summary.last, Some(999));
    assert_eq!(jump(&store, &summary, Some(13), true), Some((15, 1, false)));
    assert_eq!(jump(&store, &summary, Some(15), true), Some((17, 1, false)));
    assert_eq!(
        jump(&store, &summary, Some(600), true),
        Some((601, 1, false))
    );
    assert_eq!(jump(&store, &summary, Some(999), true), Some((1, 1, true)));
    assert_eq!(
        jump(&store, &summary, Some(601), false),
        Some((599, 1, false))
    );
    assert_eq!(
        jump(&store, &summary, Some(17), false),
        Some((15, 1, false))
    );
    assert_eq!(jump(&store, &summary, None, false), Some((999, 1, false)));
    assert_eq!(jump(&store, &summary, Some(1), false), Some((999, 1, true)));
}

#[test]
fn unindexed_long_runs_are_navigated_by_their_start() {
    let image = vec![0u8; 100];
    let mut dump = image.clone();
    dump[2] = 1;
    dump[10..20].fill(1);
    dump[30..40].fill(1);
    let (store, summary) = compare(image, dump, None, 1);
    assert_eq!(summary.unindexed_from, Some(10));
    assert_eq!(jump(&store, &summary, Some(2), true), Some((10, 10, false)));
    assert_eq!(
        jump(&store, &summary, Some(12), true),
        Some((30, 10, false))
    );
    assert_eq!(
        jump(&store, &summary, Some(35), false),
        Some((30, 10, false))
    );
    assert_eq!(
        jump(&store, &summary, Some(30), false),
        Some((10, 10, false))
    );
    assert_eq!(jump(&store, &summary, Some(10), false), Some((2, 1, false)));
}

#[test]
fn replacing_either_buffer_invalidates_the_comparison() {
    let store = BufferStore::default();
    let image = publish(&store, false, vec![0; 16]);
    let dump = publish(&store, true, vec![1; 16]);
    let summary = store
        .compare(&image.reference, &dump.reference, None)
        .unwrap();
    assert!(store.jump_to_difference(summary.token, None, true).is_ok());

    publish(&store, false, vec![0; 16]);
    assert!(store.jump_to_difference(summary.token, None, true).is_err());
    assert!(
        store
            .comparison_window(summary.token, Side::Image, 0, 4)
            .is_err()
    );
    assert!(
        store
            .compare(&image.reference, &dump.reference, None)
            .is_err()
    );

    let image = publish(&store, false, vec![0; 16]);
    let summary = store
        .compare(&image.reference, &dump.reference, None)
        .unwrap();
    publish(&store, true, vec![0; 16]);
    assert!(store.jump_to_difference(summary.token, None, true).is_err());
}

#[test]
fn comparing_needs_matching_regions_and_the_right_buffers() {
    let store = BufferStore::default();
    let image = publish(&store, false, vec![0; 16]);
    let dump = publish(&store, true, vec![0; 16]);
    assert!(
        store
            .compare(&dump.reference, &image.reference, None)
            .is_err()
    );
    assert!(store.comparison_window(0, Side::Image, 0, 4).is_err());
    let summary = store
        .compare(&image.reference, &dump.reference, None)
        .unwrap();
    assert!(
        store
            .comparison_window(summary.token, Side::Image, 0, 0)
            .is_err()
    );
    assert!(
        store
            .comparison_window(summary.token, Side::Image, 0, 4097)
            .is_err()
    );
    assert!(
        store
            .comparison_window(summary.token, Side::Image, 64, 4)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn unrelated_buffers_overflow_the_index_without_losing_totals() {
    let size = 2 * 1024 * 1024;
    let image = vec![0u8; size];
    let dump: Vec<u8> = (0..size)
        .map(|i| ((i.wrapping_mul(2_654_435_761) >> 13) & 1) as u8)
        .collect();
    let expected = dump.iter().filter(|byte| **byte != 0).count() as u64;
    let (store, summary) = compare(image, dump, None, RUN_LIMIT);
    assert_eq!(summary.differing_bytes, expected);
    assert_eq!(summary.indexed_runs, RUN_LIMIT);
    assert!(summary.unindexed_from.is_some());
    assert!(summary.runs > RUN_LIMIT as u64);
    let middle = jump(&store, &summary, Some(size / 2), true).unwrap();
    assert!(middle.0 > size / 2 && !middle.2);
}

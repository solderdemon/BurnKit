import { invoke } from "@tauri-apps/api/core";
import type { BufferMetadata, ChipDetail } from "../../../shared/contracts";
import { demoCompare, demoJump, demoWindow } from "./demoComparison";

export type BufferSide = "image" | "dump";

/** The result of comparing the image with the chip dump; see `buffers/compare` in Rust. */
export interface ComparisonSummary {
    token: number;
    image: { id: string; revision: number };
    dump: { id: string; revision: number };
    /** The chip whose code region decided the size rule. */
    chipName: string | null;
    /** The region size the image was padded to with 0xFF, when padding applied. */
    paddedTo: number | null;
    imageExceedsRegion: boolean;
    comparedBytes: number;
    identical: boolean;
    differingBytes: number;
    runs: number;
    first: number | null;
    last: number | null;
    shorter: { buffer: BufferSide; uncomparedBytes: number } | null;
    indexedRuns: number;
    runLimit: number;
    /** Runs from here on are found by scanning instead of the index. */
    unindexedFrom: number | null;
}

export interface DifferenceJump {
    start: number;
    length: number;
    wrapped: boolean;
}

export function compareBuffers(
    demo: boolean,
    image: BufferMetadata,
    dump: BufferMetadata,
    chip: ChipDetail | null,
) {
    if (demo) return Promise.resolve(demoCompare(image, dump, chip));
    return invoke<ComparisonSummary>("compare_buffers", {
        image: { id: image.id, revision: image.revision },
        dump: { id: dump.id, revision: dump.revision },
        chipName: chip?.name ?? null,
    });
}

/** The neighbouring run after (or before) `from`, wrapping at the ends. */
export function jumpToDifference(
    demo: boolean,
    summary: ComparisonSummary,
    from: number | null,
    forward: boolean,
) {
    if (demo) return Promise.resolve(demoJump(summary, from, forward));
    return invoke<DifferenceJump | null>("jump_to_difference", {
        token: summary.token,
        from,
        forward,
    });
}

/**
 * The other buffer's values for a window of the buffer on screen, at most
 * 4096 bytes. The result is shorter where the other buffer ends.
 */
export async function comparisonWindow(
    demo: boolean,
    summary: ComparisonSummary,
    viewed: BufferSide,
    offset: number,
    length: number,
) {
    if (demo) return demoWindow(summary, viewed, offset, length);
    return new Uint8Array(
        await invoke<ArrayBuffer>("comparison_window", {
            token: summary.token,
            viewed,
            offset,
            length,
        }),
    );
}

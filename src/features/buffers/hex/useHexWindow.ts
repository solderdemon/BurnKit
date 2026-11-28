import { useEffect, useState } from "react";
import type { BufferMetadata } from "../../../shared/contracts";
import { bufferRange } from "../bufferClient";
import {
    type ComparisonSummary,
    comparisonWindow,
} from "../compare/compareClient";

export interface HexWindow {
    offset: number;
    bytes: Uint8Array;
    /** The other buffer's values while a comparison is shown; shorter where it ends. */
    other: Uint8Array | null;
}

/**
 * Fetches the bytes on screen, and the other buffer's values when comparing.
 * With `fill`, nothing is fetched: every byte has that value.
 */
export function useHexWindow(
    buffer: BufferMetadata,
    demo: boolean,
    comparison: ComparisonSummary | null,
    offset: number,
    length: number,
    fill?: number,
) {
    const [range, setRange] = useState<HexWindow>();
    const [error, setError] = useState("");
    const { id, revision, crc32 } = buffer;

    useEffect(() => {
        let current = true;
        setError("");
        async function load() {
            try {
                const [bytes, other] = await Promise.all([
                    fill === undefined
                        ? bufferRange(
                              demo,
                              { id, revision, crc32 },
                              offset,
                              length,
                          )
                        : new Uint8Array(length).fill(fill),
                    comparison
                        ? comparisonWindow(demo, comparison, id, offset, length)
                        : null,
                ]);
                if (current) setRange({ offset, bytes, other });
            } catch (reason) {
                if (current) setError(String(reason));
            }
        }
        void load();
        return () => {
            current = false;
        };
    }, [demo, id, revision, crc32, comparison, offset, length, fill]);

    return { range, error };
}

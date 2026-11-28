import { useEffect, useState } from "react";
import type { BufferList, ChipDetail } from "../../../shared/contracts";
import {
    type ComparisonSummary,
    compareBuffers,
    type DifferenceJump,
    jumpToDifference,
} from "./compareClient";

/** Why Compare is unavailable, as a translation key, or null. */
function blockedReason({ image, dump }: BufferList) {
    if (!image && !dump) return "buffers.compareNeedsBoth";
    if (!image) return "buffers.compareNeedsImage";
    if (!dump) return "buffers.compareNeedsDump";
    if (image.region !== dump.region) return "buffers.compareRegions";
    return null;
}

/**
 * The latest comparison of the image with the chip dump. It stops applying
 * as soon as either buffer's revision or the selected chip changes.
 */
export function useComparison(
    demo: boolean,
    buffers: BufferList,
    chip: ChipDetail | null,
) {
    const [summary, setSummary] = useState<ComparisonSummary | null>(null);
    const [running, setRunning] = useState(false);
    const [error, setError] = useState("");
    const [notice, setNotice] = useState<string | null>(null);
    const { image, dump } = buffers;
    const current =
        summary &&
        summary.image.revision === image?.revision &&
        summary.dump.revision === dump?.revision &&
        summary.chipName === (chip?.name ?? null)
            ? summary
            : null;

    useEffect(() => {
        if (!current) setNotice(null);
    }, [current]);

    async function compare() {
        if (!image || !dump || blockedReason(buffers)) return;
        setRunning(true);
        setError("");
        setNotice(null);
        try {
            setSummary(await compareBuffers(demo, image, dump, chip));
        } catch (reason) {
            setSummary(null);
            setError(String(reason));
        } finally {
            setRunning(false);
        }
    }

    /** Finds the neighbouring run from `from`; reports wrapping in `notice`. */
    async function jump(
        from: number | null,
        forward: boolean,
    ): Promise<DifferenceJump | null> {
        if (!current) return null;
        try {
            const result = await jumpToDifference(demo, current, from, forward);
            setNotice(
                result?.wrapped
                    ? forward
                        ? "buffers.wrappedToFirst"
                        : "buffers.wrappedToLast"
                    : null,
            );
            return result;
        } catch (reason) {
            setError(String(reason));
            return null;
        }
    }

    return {
        comparison: current,
        stale: summary !== null && current === null,
        running,
        error,
        notice,
        blockedReason: blockedReason(buffers),
        compare,
        jump,
    };
}

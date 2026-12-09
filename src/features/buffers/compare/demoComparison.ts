// Demo-mode stand-in for the Rust comparison, over the generated demo bytes.
// It follows the same size rule; the real index and its cap live in Rust.
import type { BufferMetadata, ChipDetail } from "../../../shared/contracts";
import { regionBytes } from "../../chip-jobs/chipJobs";
import { demoByte } from "../demoBytes";
import type {
    BufferSide,
    ComparisonSummary,
    DifferenceJump,
} from "./compareClient";

const runLimit = 65536;

interface DemoComparison {
    summary: ComparisonSummary;
    image: BufferMetadata;
    dump: BufferMetadata;
    imageLength: number;
    runs: { start: number; length: number }[];
}

let current: DemoComparison | null = null;
let nextToken = 1;

function imageAt(state: DemoComparison, address: number) {
    if (address >= state.imageLength) return null;
    return address < state.image.size ? demoByte(state.image, address) : 255;
}

function dumpAt(state: DemoComparison, address: number) {
    return address < state.dump.size ? demoByte(state.dump, address) : null;
}

export function demoCompare(
    image: BufferMetadata,
    dump: BufferMetadata,
    chip: ChipDetail | null,
): ComparisonSummary {
    const region =
        chip && chip.fuseCount === null && image.region !== "fuses"
            ? regionBytes(chip, image.region) || null
            : null;
    const imageLength =
        region !== null && region >= image.size ? region : image.size;
    const compared = Math.min(imageLength, dump.size);
    const state: DemoComparison = {
        summary: {} as ComparisonSummary,
        image,
        dump,
        imageLength,
        runs: [],
    };
    let bytes = 0;
    let open: { start: number; length: number } | null = null;
    for (let address = 0; address < compared; address++) {
        if (imageAt(state, address) === dumpAt(state, address)) continue;
        bytes++;
        if (open && open.start + open.length === address) open.length++;
        else {
            open = { start: address, length: 1 };
            state.runs.push(open);
        }
    }
    const last = state.runs[state.runs.length - 1];
    const shorter =
        imageLength === dump.size
            ? null
            : {
                  buffer: (imageLength < dump.size
                      ? "image"
                      : "dump") as BufferSide,
                  uncomparedBytes: Math.abs(imageLength - dump.size),
              };
    state.summary = {
        token: nextToken++,
        image: { id: image.id, revision: image.revision },
        dump: { id: dump.id, revision: dump.revision },
        chipName: chip?.name ?? null,
        paddedTo:
            region !== null && region > image.size && imageLength === region
                ? region
                : null,
        imageExceedsRegion: region !== null && image.size > region,
        comparedBytes: compared,
        identical: bytes === 0 && shorter === null,
        differingBytes: bytes,
        runs: state.runs.length,
        first: state.runs[0]?.start ?? null,
        last: last ? last.start + last.length - 1 : null,
        shorter,
        indexedRuns: Math.min(state.runs.length, runLimit),
        runLimit,
        unindexedFrom: null,
    };
    current = state;
    return state.summary;
}

function stateFor(summary: ComparisonSummary) {
    if (current?.summary.token !== summary.token)
        throw "This comparison is no longer current.";
    return current;
}

export function demoJump(
    summary: ComparisonSummary,
    from: number | null,
    forward: boolean,
): DifferenceJump | null {
    const { runs } = stateFor(summary);
    if (!runs.length) return null;
    const found = forward
        ? runs.find((run) => from === null || run.start > from)
        : [...runs].reverse().find((run) => from === null || run.start < from);
    if (found) return { ...found, wrapped: false };
    return { ...(forward ? runs[0] : runs[runs.length - 1]), wrapped: true };
}

export function demoWindow(
    summary: ComparisonSummary,
    viewed: BufferSide,
    offset: number,
    length: number,
) {
    const state = stateFor(summary);
    const otherLength =
        viewed === "image" ? state.dump.size : state.imageLength;
    const end = Math.min(offset + length, otherLength);
    return Uint8Array.from(
        { length: Math.max(0, end - offset) },
        (_, index) =>
            (viewed === "image"
                ? dumpAt(state, offset + index)
                : imageAt(state, offset + index)) ?? 0,
    );
}

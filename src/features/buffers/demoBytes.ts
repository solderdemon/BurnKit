import type { BufferMetadata } from "../../shared/contracts";

export const demoBlankCrc32 = "504BF849";

/** Runs where the demo chip dump differs from the demo image: [start, length]. */
const dumpDifferences: [number, number][] = [
    [0x00000, 2],
    [0x001a0, 8],
    [0x02000, 1],
    [0x4f3c0, 32],
    [0x7fff8, 8],
];

/**
 * The demo image counts up from 0 in every 256 bytes. The demo dump is that
 * image with a few changed runs, as if the chip held an older build; a blank
 * dump is all 0xFF.
 */
export function demoByte(
    buffer: Pick<BufferMetadata, "id" | "crc32">,
    address: number,
) {
    const image = address & 255;
    if (buffer.id === "image") return image;
    if (buffer.crc32 === demoBlankCrc32) return 255;
    return dumpDifferences.some(
        ([start, length]) => address >= start && address < start + length,
    )
        ? image ^ 0xa5
        : image;
}

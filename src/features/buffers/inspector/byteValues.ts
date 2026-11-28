export interface WordValue {
    /** Translation key under `buffers.` */
    label: "u16le" | "u16be" | "u32le" | "u32be";
    /** Null when fewer bytes remain than the width needs. */
    value: number | null;
    digits: number;
}

/** Reads `width` bytes from the start of `bytes` as an unsigned integer. */
function word(bytes: Uint8Array, width: number, littleEndian: boolean) {
    if (bytes.length < width) return null;
    const view = new DataView(bytes.buffer, bytes.byteOffset, width);
    return width === 2
        ? view.getUint16(0, littleEndian)
        : view.getUint32(0, littleEndian);
}

/** The first byte in several notations and the words that start at it. */
export function interpret(bytes: Uint8Array) {
    const byte = bytes[0];
    const binary = byte.toString(2).padStart(8, "0");
    const words: WordValue[] = [
        { label: "u16le", value: word(bytes, 2, true), digits: 4 },
        { label: "u16be", value: word(bytes, 2, false), digits: 4 },
        { label: "u32le", value: word(bytes, 4, true), digits: 8 },
        { label: "u32be", value: word(bytes, 4, false), digits: 8 },
    ];
    return {
        byte,
        binary: `${binary.slice(0, 4)} ${binary.slice(4)}`,
        ascii: byte >= 32 && byte <= 126 ? String.fromCharCode(byte) : null,
        words,
    };
}

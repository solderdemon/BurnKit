import type {
    BufferMetadata,
    ImageFormat,
    ImageLayout,
} from "../../shared/contracts";
import { hex, size } from "../../shared/format";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** Matches the backend's in-memory image limit. */
export const maxImageBytes = 128 * 1024 * 1024;

export type SaveFormat = Exclude<ImageFormat, "jedec">;
export const saveFormats: SaveFormat[] = ["bin", "intelHex", "sRecord"];

const formatKeys: Record<ImageFormat, string> = {
    bin: "buffers.formatBin",
    intelHex: "buffers.formatIntelHex",
    sRecord: "buffers.formatSRecord",
    jedec: "buffers.formatJedec",
};

export function formatName(format: ImageFormat, t: Translate) {
    return t(formatKeys[format]);
}

/** Pads every address in a file to the width of its highest address. */
export function addressFormatter(highest: number) {
    const digits = Math.max(4, highest.toString(16).length);
    return (value: number) => hex(value, digits);
}

/** Accepts `F0000`, `0xF0000`, or `0XF0000`; returns null for anything else. */
export function parseAddress(text: string) {
    const digits = text.trim().replace(/^0x/i, "");
    if (!/^[0-9a-f]{1,8}$/i.test(digits)) return null;
    return Number.parseInt(digits, 16);
}

/** Bytes as KiB or MiB when exact, otherwise as a byte count. */
export function byteSize(bytes: number, t: Translate) {
    return bytes >= 1024 && bytes % 1024 === 0
        ? size(bytes, t("buffers.bytes"))
        : `${bytes.toLocaleString()} ${t("buffers.bytes")}`;
}

/** Mirrors the backend check in `ImageLayout::with_base`. */
export function rebase(layout: ImageLayout, base: number) {
    const leadingFill = layout.lowestAddress - base;
    const imageSize = layout.highestAddress + 1 - base;
    return {
        leadingFill,
        size: imageSize,
        error:
            base > layout.lowestAddress
                ? ("belowBase" as const)
                : imageSize > maxImageBytes
                  ? ("tooLarge" as const)
                  : null,
    };
}

/** The address facts a user must see before trusting the buffer. */
export function layoutNotices(layout: ImageLayout, t: Translate) {
    const address = addressFormatter(layout.highestAddress);
    const fill = hex(layout.fill, 2);
    const notices: string[] = [];
    if (layout.baseAddress !== 0) {
        notices.push(
            t("buffers.headerBased", {
                base: address(layout.baseAddress),
                start: address(layout.lowestAddress),
                end: address(layout.highestAddress),
            }),
        );
    }
    if (layout.leadingFill > 0) {
        notices.push(
            t("buffers.noticeLeadingFill", {
                size: byteSize(layout.leadingFill, t),
                fill,
            }),
        );
    }
    if (layout.gapCount > 0) {
        notices.push(
            t("buffers.noticeGaps", {
                size: byteSize(layout.gapBytes, t),
                fill,
            }),
        );
    }
    if (!layout.endRecord) notices.push(t("buffers.noticeNoEnd"));
    return notices;
}

/** Describes what Save writes for this buffer in each format. */
export function saveDetail(
    format: SaveFormat,
    buffer: BufferMetadata,
    t: Translate,
) {
    if (format === "bin") return t("buffers.saveBinDetail");
    const base = buffer.layout?.baseAddress ?? 0;
    const start = buffer.layout?.startAddress ?? 0;
    const highest = Math.max(base + buffer.size - 1, start);
    if (format === "intelHex") {
        return t(
            base + buffer.size > 0x10000
                ? "buffers.saveHex32Detail"
                : "buffers.saveHex16Detail",
        );
    }
    const [data, end] =
        highest <= 0xffff
            ? ["S1", "S9"]
            : highest <= 0xffffff
              ? ["S2", "S8"]
              : ["S3", "S7"];
    return t("buffers.saveSrecDetail", { data, end });
}

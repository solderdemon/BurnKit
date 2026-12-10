import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    ImageFormat,
    ImportPreview,
    MemoryRegion,
    OpenOutcome,
} from "../../shared/contracts";
import { demoByte } from "./demoBytes";
import { rebase } from "./imageLayout";

export { demoBlankCrc32 } from "./demoBytes";

export type DemoImage = "bin" | "basedHex";

const demoImage: BufferMetadata = {
    id: "image",
    revision: 1,
    source: "sample.bin",
    size: 8 * 1024 * 1024,
    crc32: "B1C3DC4A",
    chipName: null,
    region: "code",
    format: "bin",
    layout: null,
};

/** A 27C512-style image based at 0xF0000 with one gap and a start address. */
const demoPreview: ImportPreview = {
    token: 1,
    source: "eprom.hex",
    format: "intelHex",
    layout: {
        lowestAddress: 0xf0000,
        highestAddress: 0xfffff,
        baseAddress: 0xf0000,
        dataBytes: 0xc000,
        rangeCount: 2,
        ranges: [
            { start: 0xf0000, end: 0xf3fff },
            { start: 0xf8000, end: 0xfffff },
        ],
        gapCount: 1,
        gapBytes: 0x4000,
        leadingFill: 0,
        fill: 0xff,
        startAddress: 0xffff0,
        endRecord: true,
        duplicateBytes: 0,
    },
};

export function listBuffers() {
    return invoke<BufferList>("list_buffers");
}

export function listenFileActions(handler: (action: string) => void) {
    return listen<string>("file-action", ({ payload }) => handler(payload));
}

/** Shows the last image opened for `region`, if another region's is shown. */
export function showRegionImage(region: MemoryRegion) {
    return invoke<BufferMetadata | null>("show_region_image", { region });
}

/** The number of files dropped on the window, after each drop. */
export function listenImageDrops(handler: (count: number) => void) {
    return listen<number>("image-dropped", ({ payload }) => handler(payload));
}

/** Opens the file last dropped on the window, if it was not opened yet. */
export function openDroppedImage(region: MemoryRegion) {
    return invoke<OpenOutcome | null>("open_dropped_image", { region });
}

/** Opens an image file for the code or data region. */
export async function openImage(
    demo: DemoImage | null,
    chip: ChipDetail | null,
    region: MemoryRegion,
    title: string,
    filter: string,
): Promise<OpenOutcome | null> {
    if (demo === "basedHex") return { kind: "preview", preview: demoPreview };
    if (demo && region === "data")
        return {
            kind: "loaded",
            buffer: {
                ...demoImage,
                source: "settings.eep",
                size: 512,
                crc32: "6C2F8E10",
                region,
            },
        };
    if (demo) {
        return {
            kind: "loaded",
            buffer:
                chip?.name === "SST39SF040"
                    ? { ...demoImage, size: 524288, crc32: "D743A794" }
                    : demoImage,
        };
    }
    return invoke<OpenOutcome | null>("open_image", { title, filter, region });
}

export async function confirmImport(
    demo: boolean,
    preview: ImportPreview,
    baseAddress: number,
    region: MemoryRegion,
): Promise<BufferMetadata> {
    if (demo) {
        const result = rebase(preview.layout, baseAddress);
        return {
            ...demoImage,
            region,
            revision: Date.now(),
            source: preview.source,
            size: result.size,
            crc32: "5E1A0C3D",
            format: preview.format,
            layout: {
                ...preview.layout,
                baseAddress,
                leadingFill: result.leadingFill,
            },
        };
    }
    return invoke<BufferMetadata>("confirm_import", {
        token: preview.token,
        baseAddress,
    });
}

export async function cancelImport(demo: boolean, preview: ImportPreview) {
    if (!demo) await invoke("cancel_import", { token: preview.token });
}

export function saveBuffer(
    buffer: BufferMetadata,
    format: Exclude<ImageFormat, "jedec">,
    title: string,
    filter: string,
) {
    const { id, revision } = buffer;
    return invoke<string | null>("save_image", {
        reference: { id, revision },
        format,
        title,
        filter,
    });
}

export async function bufferRange(
    demo: boolean,
    buffer: Pick<BufferMetadata, "id" | "revision" | "crc32">,
    offset: number,
    length: number,
) {
    const { id, revision } = buffer;
    if (demo) {
        return Uint8Array.from({ length }, (_, index) =>
            demoByte(buffer, offset + index),
        );
    }
    return new Uint8Array(
        await invoke<ArrayBuffer>("buffer_range", {
            reference: { id, revision },
            offset,
            length,
        }),
    );
}

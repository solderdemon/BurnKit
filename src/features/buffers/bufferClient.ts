import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
} from "../../shared/contracts";

export const demoBlankCrc32 = "504BF849";

const demoImage: BufferMetadata = {
    id: "image",
    revision: 1,
    source: "sample.bin",
    size: 8 * 1024 * 1024,
    crc32: "B1C3DC4A",
    chipName: null,
    region: "code",
};

export function listBuffers() {
    return invoke<BufferList>("list_buffers");
}

export function listenFileActions(handler: (action: string) => void) {
    return listen<string>("file-action", ({ payload }) => handler(payload));
}

export async function openImage(
    demo: boolean,
    chip: ChipDetail | null,
    title: string,
    filter: string,
) {
    if (demo) {
        return chip?.name === "SST39SF040"
            ? { ...demoImage, size: 524288, crc32: "D743A794" }
            : demoImage;
    }
    return invoke<BufferMetadata | null>("open_bin", { title, filter });
}

export function saveBuffer(
    buffer: BufferMetadata,
    title: string,
    filter: string,
) {
    const { id, revision } = buffer;
    return invoke<string | null>("save_bin", {
        reference: { id, revision },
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
    const { id, revision, crc32 } = buffer;
    if (demo) {
        return Uint8Array.from({ length }, (_, index) =>
            id === "image"
                ? (offset + index) & 255
                : crc32 === demoBlankCrc32
                  ? 255
                  : 255 - ((offset + index) & 255),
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

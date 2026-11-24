import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import type { BufferList, BufferMetadata, ChipDetail } from "./contracts";

const bytesPerRow = 16;
const rowHeight = 22;
// Bound the layout height as well as the number of rendered rows.
const rowsPerPage = (8 * 1024 * 1024) / bytesPerRow;
const rowsPerBlock = 32;
const maxRangeRows = 256;
const overscan = 6;

const demoImage: BufferMetadata = {
    id: "image",
    revision: 1,
    source: "sample.bin",
    size: 8 * 1024 * 1024,
    crc32: "B1C3DC4A",
    chipName: null,
    region: "code",
};
const demoDump: BufferMetadata = {
    id: "dump",
    revision: 2,
    source: "SST39SF040 dump",
    size: 512 * 1024,
    crc32: "F26E5571",
    chipName: "SST39SF040 (DIP32)",
    region: "code",
};

function hex(value: number, width = 2) {
    return value.toString(16).toUpperCase().padStart(width, "0");
}

function HexPage({
    buffer,
    demo,
    page,
}: {
    buffer: BufferMetadata;
    demo: boolean;
    page: number;
}) {
    const scroller = useRef<HTMLElement>(null);
    const [scrollTop, setScrollTop] = useState(0);
    const [height, setHeight] = useState(0);
    const [range, setRange] = useState<{ offset: number; bytes: Uint8Array }>();
    const [error, setError] = useState("");
    const pageRow = page * rowsPerPage;
    const rowCount = Math.min(
        rowsPerPage,
        Math.ceil(buffer.size / bytesPerRow) - pageRow,
    );
    const firstRow = Math.min(
        rowCount - 1,
        Math.max(0, Math.floor(scrollTop / rowHeight) - overscan),
    );
    const visibleRows = Math.min(
        Math.ceil(height / rowHeight) + 2 * overscan,
        maxRangeRows - rowsPerBlock,
    );
    const lastRow = Math.min(rowCount, firstRow + visibleRows);
    const firstBlock = Math.floor(firstRow / rowsPerBlock) * rowsPerBlock;
    const fetchedRows =
        (Math.ceil(visibleRows / rowsPerBlock) + 1) * rowsPerBlock;
    const offset = (pageRow + firstBlock) * bytesPerRow;
    const end =
        (pageRow + Math.min(rowCount, firstBlock + fetchedRows)) * bytesPerRow;
    const length = Math.min(end, buffer.size) - offset;

    useEffect(() => {
        const node = scroller.current;
        if (!node) return;
        const observer = new ResizeObserver(() => setHeight(node.clientHeight));
        observer.observe(node);
        setHeight(node.clientHeight);
        return () => observer.disconnect();
    }, []);

    const { id, revision } = buffer;
    useEffect(() => {
        let current = true;
        setError("");
        async function getRange() {
            try {
                const bytes = demo
                    ? Uint8Array.from({ length }, (_, index) =>
                          id === "image"
                              ? (offset + index) & 255
                              : 255 - ((offset + index) & 255),
                      )
                    : new Uint8Array(
                          await invoke<ArrayBuffer>("buffer_range", {
                              reference: { id, revision },
                              offset,
                              length,
                          }),
                      );
                if (current) setRange({ offset, bytes });
            } catch (reason) {
                if (current) setError(String(reason));
            }
        }
        void getRange();
        return () => {
            current = false;
        };
    }, [demo, id, revision, offset, length]);

    return (
        <>
            {error && (
                <p className="buffer-warning" role="alert">
                    {error}
                </p>
            )}
            <section
                ref={scroller}
                className="hex-scroll"
                aria-label="Hex view"
                // biome-ignore lint/a11y/noNoninteractiveTabindex: The scroll area needs keyboard focus.
                tabIndex={0}
                onScroll={(event) =>
                    setScrollTop(event.currentTarget.scrollTop)
                }
            >
                <table className="hex-table">
                    <thead>
                        <tr>
                            <th scope="col">Address</th>
                            <th scope="col" aria-label="Bytes">
                                00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F
                            </th>
                            <th scope="col">ASCII</th>
                        </tr>
                    </thead>
                    <tbody>
                        {firstRow > 0 && (
                            // biome-ignore lint/a11y/noAriaHiddenOnFocusable: This empty spacer row has no focusable cells.
                            <tr className="hex-spacer" aria-hidden="true">
                                <td
                                    colSpan={3}
                                    style={{ height: firstRow * rowHeight }}
                                />
                            </tr>
                        )}
                        {Array.from(
                            { length: lastRow - firstRow },
                            (_, index) => {
                                const address =
                                    (pageRow + firstRow + index) * bytesPerRow;
                                const start = address - (range?.offset ?? 0);
                                const count = Math.min(
                                    bytesPerRow,
                                    buffer.size - address,
                                );
                                const bytes =
                                    range &&
                                    start >= 0 &&
                                    start + count <= range.bytes.length
                                        ? range.bytes.subarray(
                                              start,
                                              start + count,
                                          )
                                        : null;
                                return (
                                    <tr
                                        key={address}
                                        style={{ height: rowHeight }}
                                    >
                                        <th scope="row">{hex(address, 8)}</th>
                                        <td>
                                            {bytes
                                                ? Array.from(bytes, (byte) =>
                                                      hex(byte),
                                                  ).join(" ")
                                                : "…"}
                                        </td>
                                        <td>
                                            {bytes &&
                                                Array.from(bytes, (byte) =>
                                                    byte >= 32 && byte <= 126
                                                        ? String.fromCharCode(
                                                              byte,
                                                          )
                                                        : ".",
                                                ).join("")}
                                        </td>
                                    </tr>
                                );
                            },
                        )}
                        {rowCount > lastRow && (
                            // biome-ignore lint/a11y/noAriaHiddenOnFocusable: This empty spacer row has no focusable cells.
                            <tr className="hex-spacer" aria-hidden="true">
                                <td
                                    colSpan={3}
                                    style={{
                                        height:
                                            (rowCount - lastRow) * rowHeight,
                                    }}
                                />
                            </tr>
                        )}
                    </tbody>
                </table>
            </section>
        </>
    );
}

function HexView({ buffer, demo }: { buffer: BufferMetadata; demo: boolean }) {
    const [page, setPage] = useState(0);
    const pageBytes = rowsPerPage * bytesPerRow;
    const pageCount = Math.ceil(buffer.size / pageBytes);
    return (
        <>
            <HexPage key={page} buffer={buffer} demo={demo} page={page} />
            {pageCount > 1 && (
                <nav className="hex-pages" aria-label="Hex view address ranges">
                    <button
                        type="button"
                        className="secondary"
                        onClick={() => setPage(page - 1)}
                        disabled={page === 0}
                    >
                        Previous
                    </button>
                    <span aria-live="polite">
                        {hex(page * pageBytes, 8)}–
                        {hex(
                            Math.min((page + 1) * pageBytes, buffer.size) - 1,
                            8,
                        )}
                    </span>
                    <button
                        type="button"
                        className="secondary"
                        onClick={() => setPage(page + 1)}
                        disabled={page + 1 === pageCount}
                    >
                        Next
                    </button>
                </nav>
            )}
        </>
    );
}

export default function BufferWorkspace({
    chip,
    demo,
    modalOpen,
}: {
    chip: ChipDetail | null;
    demo: boolean;
    modalOpen: boolean;
}) {
    const [buffers, setBuffers] = useState<BufferList>({
        image: null,
        dump: null,
    });
    const [active, setActive] = useState<keyof BufferList>("image");
    const [ready, setReady] = useState(demo);
    const [pending, setPending] = useState(false);
    const [status, setStatus] = useState<{ error: boolean; message: string }>();
    const fileAction = useRef(false);
    const openButton = useRef<HTMLButtonElement>(null);
    const saveButton = useRef<HTMLButtonElement>(null);
    const buffer = buffers[active] ?? buffers.image ?? buffers.dump;

    useEffect(() => {
        if (demo) return;
        let current = true;
        invoke<BufferList>("list_buffers")
            .then((list) => {
                if (current) setBuffers(list);
            })
            .catch((reason) => {
                if (current)
                    setStatus({ error: true, message: String(reason) });
            })
            .finally(() => {
                if (current) setReady(true);
            });

        const unlisten = listen<string>("file-action", ({ payload }) => {
            if (payload === "open-bin") openButton.current?.click();
            if (payload === "save-bin") saveButton.current?.click();
        });
        unlisten.catch((reason) => {
            if (current) setStatus({ error: true, message: String(reason) });
        });
        return () => {
            current = false;
            void unlisten.then(
                (dispose) => dispose(),
                () => {},
            );
        };
    }, [demo]);

    async function runFileAction(action: () => Promise<void>) {
        if (fileAction.current) return;
        fileAction.current = true;
        setPending(true);
        setStatus(undefined);
        try {
            await action();
        } catch (reason) {
            setStatus({ error: true, message: String(reason) });
        } finally {
            fileAction.current = false;
            setPending(false);
        }
    }

    function openImage() {
        void runFileAction(async () => {
            const image = demo
                ? demoImage
                : await invoke<BufferMetadata | null>("open_bin");
            if (!image) return;
            setBuffers((current) => ({ ...current, image }));
            setActive("image");
        });
    }

    function saveBuffer() {
        if (!buffer) return;
        void runFileAction(async () => {
            const { id, revision } = buffer;
            const name = await invoke<string | null>("save_bin", {
                reference: { id, revision },
            });
            if (name) setStatus({ error: false, message: `Saved ${name}.` });
        });
    }

    const blocked = !ready || pending || modalOpen;
    let compatibility = "";
    if (buffer && chip) {
        if (buffer.size !== chip.codeMemoryBytes) {
            compatibility = `Size mismatch. ${chip.name} requires ${chip.codeMemoryBytes.toLocaleString()} bytes.`;
        } else if (buffer.chipName && buffer.chipName !== chip.name) {
            compatibility = `This dump belongs to ${buffer.chipName}.`;
        }
    }

    return (
        <section className="buffer" aria-label="Memory buffer">
            <div className="buffer-toolbar">
                <fieldset className="buffer-switch" aria-label="Buffer">
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "image"}
                        disabled={!buffers.image}
                        onClick={() => setActive("image")}
                    >
                        Image
                    </button>
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "dump"}
                        disabled={!buffers.dump}
                        onClick={() => setActive("dump")}
                    >
                        Chip dump
                    </button>
                </fieldset>
                <div className="file-actions">
                    <button
                        type="button"
                        className="secondary"
                        ref={openButton}
                        disabled={blocked}
                        onClick={openImage}
                    >
                        Open BIN…
                    </button>
                    <button
                        type="button"
                        className="secondary"
                        ref={saveButton}
                        disabled={blocked || demo || !buffer}
                        title={
                            demo
                                ? "Save is available in the desktop app."
                                : !buffer
                                  ? "Open an image first."
                                  : undefined
                        }
                        onClick={saveBuffer}
                    >
                        Save As…
                    </button>
                </div>
            </div>
            {demo && (
                <div className="buffer-demo">
                    <button
                        type="button"
                        className="text-button"
                        onClick={() => {
                            setBuffers((current) => ({
                                ...current,
                                dump: demoDump,
                            }));
                            setActive("dump");
                        }}
                    >
                        Simulate completed read
                    </button>
                </div>
            )}
            {status && (
                <p
                    className={
                        status.error ? "buffer-warning" : "buffer-message"
                    }
                    role={status.error ? "alert" : "status"}
                >
                    {status.message}
                </p>
            )}
            {buffer ? (
                <>
                    <div className="buffer-meta">
                        <strong title={buffer.source}>{buffer.source}</strong>
                        <span>{buffer.size.toLocaleString()} bytes</span>
                        <span>
                            {buffer.region === "code" ? "Code" : buffer.region}
                        </span>
                        <span>
                            CRC-32 <code>{buffer.crc32}</code>
                        </span>
                    </div>
                    {compatibility && (
                        <p className="buffer-warning" role="status">
                            {compatibility}
                        </p>
                    )}
                    <HexView
                        key={`${buffer.id}-${buffer.revision}`}
                        buffer={buffer}
                        demo={demo}
                    />
                </>
            ) : (
                <div className="empty-state">
                    <p>
                        {ready
                            ? "Open a BIN to view its contents."
                            : "Loading buffers…"}
                    </p>
                </div>
            )}
        </section>
    );
}

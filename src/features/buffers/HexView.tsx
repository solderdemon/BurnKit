import { useTranslation } from "../../shared/i18n";
import { useEffect, useRef, useState } from "react";
import type { BufferMetadata } from "../../shared/contracts";
import { bufferRange } from "./bufferClient";

const bytesPerRow = 16;
const rowHeight = 22;
// Bound the layout height as well as the number of rendered rows.
const rowsPerPage = (8 * 1024 * 1024) / bytesPerRow;
const rowsPerBlock = 32;
const maxRangeRows = 256;
const overscan = 6;

function hex(value: number, width = 2) {
    return value.toString(16).toUpperCase().padStart(width, "0");
}

// Two columns of eight bytes, like a conventional hex dump.
function hexRow(bytes: ArrayLike<number>) {
    const cells = Array.from(bytes, (byte) => hex(byte));
    return `${cells.slice(0, 8).join(" ")}  ${cells.slice(8).join(" ")}`;
}

const columnHeader = hexRow(Array.from({ length: bytesPerRow }, (_, i) => i));

function HexPage({
    buffer,
    demo,
    page,
}: {
    buffer: BufferMetadata;
    demo: boolean;
    page: number;
}) {
    const t = useTranslation();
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

    const { id, revision, crc32 } = buffer;
    useEffect(() => {
        let current = true;
        setError("");
        async function getRange() {
            try {
                const bytes = await bufferRange(
                    demo,
                    { id, revision, crc32 },
                    offset,
                    length,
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
    }, [demo, id, revision, crc32, offset, length]);

    return (
        <>
            {error && (
                <p className="buffer-warning" role="alert">
                    {t(error)}
                </p>
            )}
            <section
                ref={scroller}
                className="hex-scroll"
                aria-label={t("buffers.hexView")}
                // biome-ignore lint/a11y/noNoninteractiveTabindex: The scroll area needs keyboard focus.
                tabIndex={0}
                onScroll={(event) =>
                    setScrollTop(event.currentTarget.scrollTop)
                }
            >
                <table className="hex-table selectable">
                    <thead>
                        <tr>
                            <th scope="col">{t("buffers.address")}</th>
                            <th
                                scope="col"
                                aria-label={t("buffers.byteColumn")}
                            >
                                {columnHeader}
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
                                        <td>{bytes ? hexRow(bytes) : "…"}</td>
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

export default function HexView({
    buffer,
    demo,
}: {
    buffer: BufferMetadata;
    demo: boolean;
}) {
    const t = useTranslation();
    const [page, setPage] = useState(0);
    const pageBytes = rowsPerPage * bytesPerRow;
    const pageCount = Math.ceil(buffer.size / pageBytes);
    return (
        <>
            <HexPage key={page} buffer={buffer} demo={demo} page={page} />
            {pageCount > 1 && (
                <nav
                    className="hex-pages"
                    aria-label={t("buffers.hexViewAddressRanges")}
                >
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

import {
    type KeyboardEvent,
    useCallback,
    useEffect,
    useRef,
    useState,
} from "react";
import type { BufferMetadata } from "../../../shared/contracts";
import { useTranslation } from "../../../shared/i18n";
import type { ComparisonSummary } from "../compare/compareClient";
import { bytesPerRow, byteState, hex, HexRow, rowHeight } from "./HexRow";
import { useHexWindow } from "./useHexWindow";

// Bound the layout height as well as the number of rendered rows.
export const rowsPerPage = (8 * 1024 * 1024) / bytesPerRow;
const rowsPerBlock = 32;
const maxRangeRows = 256;
const overscan = 6;
const headerHeight = 26;

/** A request to bring an address into view. */
export interface Reveal {
    address: number;
    align: "top" | "center" | "nearest";
    nonce: number;
}

// Two columns of eight bytes, like a conventional hex dump.
const columnHeader = Array.from({ length: bytesPerRow }, (_, i) => hex(i))
    .map((cell, index) => (index === 8 ? ` ${cell}` : cell))
    .join(" ");

export default function HexPage({
    buffer,
    fill,
    demo,
    page,
    comparison,
    selection,
    reveal,
    onSelect,
    onKeyDown,
    onTopAddress,
}: {
    buffer: BufferMetadata;
    /** The value of every byte of a buffer that does not exist yet. */
    fill?: number;
    demo: boolean;
    page: number;
    comparison: ComparisonSummary | null;
    selection: number | null;
    reveal: Reveal | null;
    onSelect: (address: number) => void;
    onKeyDown: (event: KeyboardEvent, visibleRows: number) => void;
    onTopAddress: (address: number) => void;
}) {
    const t = useTranslation();
    const scroller = useRef<HTMLElement>(null);
    const [scrollTop, setScrollTop] = useState(0);
    const [height, setHeight] = useState(0);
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
    const { range, error } = useHexWindow(
        buffer,
        demo,
        comparison,
        offset,
        length,
        fill,
    );
    const otherName = t(
        buffer.id === "image" ? "buffers.chipDump" : "buffers.image",
    );
    const otherTitle = useCallback(
        (value: number | null) =>
            value === null
                ? t("buffers.otherMissing", { buffer: otherName })
                : t("buffers.otherValue", {
                      buffer: otherName,
                      value: `0x${hex(value)}`,
                  }),
        [t, otherName],
    );

    useEffect(() => {
        const node = scroller.current;
        if (!node) return;
        const observer = new ResizeObserver(() => setHeight(node.clientHeight));
        observer.observe(node);
        setHeight(node.clientHeight);
        return () => observer.disconnect();
    }, []);

    useEffect(() => {
        const node = scroller.current;
        if (!node || !reveal) return;
        // "top" keeps a fractional row so a flip restores the exact position.
        const exact = reveal.address / bytesPerRow - pageRow;
        const row = reveal.align === "top" ? exact : Math.floor(exact);
        if (row < 0 || row >= rowCount) return;
        const top = row * rowHeight;
        const view = node.clientHeight - headerHeight;
        if (reveal.align === "top") node.scrollTop = top;
        else if (reveal.align === "center")
            node.scrollTop = top - (view - rowHeight) / 2;
        else if (top < node.scrollTop) node.scrollTop = top;
        else if (top + rowHeight > node.scrollTop + view)
            node.scrollTop = top + rowHeight - view;
        setScrollTop(node.scrollTop);
    }, [reveal, pageRow, rowCount]);

    const selectedState =
        range && selection !== null && selection >= range.offset
            ? byteState(range, selection)
            : undefined;
    const selectedByte =
        range && selection !== null
            ? range.bytes[selection - range.offset]
            : undefined;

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
                aria-describedby="hex-selection"
                // biome-ignore lint/a11y/noNoninteractiveTabindex: The scroll area takes keyboard focus to move the selection.
                tabIndex={0}
                onKeyDown={(event) =>
                    onKeyDown(
                        event,
                        Math.max(1, lastRow - firstRow - 2 * overscan),
                    )
                }
                onScroll={(event) => {
                    const top = event.currentTarget.scrollTop;
                    setScrollTop(top);
                    onTopAddress((pageRow + top / rowHeight) * bytesPerRow);
                }}
            >
                <span
                    id="hex-selection"
                    className="visually-hidden"
                    aria-live="polite"
                >
                    {selection !== null &&
                        selectedByte !== undefined &&
                        t(
                            selectedState === "diff"
                                ? "buffers.selectionDiffers"
                                : "buffers.selectionAt",
                            {
                                address: `0x${hex(selection, 8)}`,
                                value: `0x${hex(selectedByte)}`,
                            },
                        )}
                </span>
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
                    <tbody
                        onMouseDown={(event) => {
                            const cell = (
                                event.target as HTMLElement
                            ).closest<HTMLElement>("[data-address]");
                            if (cell) onSelect(Number(cell.dataset.address));
                        }}
                    >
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
                                return (
                                    <HexRow
                                        key={address}
                                        address={address}
                                        window={range}
                                        count={Math.min(
                                            bytesPerRow,
                                            buffer.size - address,
                                        )}
                                        selected={
                                            selection !== null &&
                                            selection >= address &&
                                            selection < address + bytesPerRow
                                                ? selection
                                                : null
                                        }
                                        otherTitle={otherTitle}
                                    />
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

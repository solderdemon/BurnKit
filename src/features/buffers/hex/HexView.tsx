import { type KeyboardEvent, useEffect, useState } from "react";
import type { BufferMetadata } from "../../../shared/contracts";
import { useTranslation } from "../../../shared/i18n";
import type { ComparisonSummary } from "../compare/compareClient";
import HexPage, { type Reveal, rowsPerPage } from "./HexPage";
import { bytesPerRow, hex } from "./HexRow";

const pageBytes = rowsPerPage * bytesPerRow;

/** How far each selection key moves, in bytes; `rows` is a screenful. */
function keyStep(key: string, rows: number) {
    return (
        {
            ArrowLeft: -1,
            ArrowRight: 1,
            ArrowUp: -bytesPerRow,
            ArrowDown: bytesPerRow,
            PageUp: -rows * bytesPerRow,
            PageDown: rows * bytesPerRow,
        } as Record<string, number>
    )[key];
}

export default function HexView({
    buffer,
    fill,
    demo,
    comparison,
    selection,
    reveal,
    onSelect,
    onTopAddress,
}: {
    buffer: BufferMetadata;
    fill?: number;
    demo: boolean;
    comparison: ComparisonSummary | null;
    selection: number | null;
    reveal: Reveal | null;
    /** `reveal` asks for the address to be scrolled into view. */
    onSelect: (address: number, reveal?: Reveal["align"]) => void;
    onTopAddress: (address: number) => void;
}) {
    const t = useTranslation();
    const [page, setPage] = useState(() =>
        reveal
            ? Math.floor(Math.min(reveal.address, buffer.size - 1) / pageBytes)
            : 0,
    );
    const pageCount = Math.ceil(buffer.size / pageBytes);

    useEffect(() => {
        if (reveal && reveal.address < buffer.size)
            setPage(Math.floor(reveal.address / pageBytes));
    }, [reveal, buffer.size]);

    function moveSelection(event: KeyboardEvent, rows: number) {
        if (event.metaKey || event.ctrlKey || event.altKey) return;
        let next: number;
        if (event.key === "Home") next = 0;
        else if (event.key === "End") next = buffer.size - 1;
        else {
            const step = keyStep(event.key, rows);
            if (step === undefined) return;
            next =
                selection === null
                    ? page * pageBytes
                    : Math.min(buffer.size - 1, Math.max(0, selection + step));
        }
        event.preventDefault();
        onSelect(next, "nearest");
    }

    return (
        <>
            <HexPage
                key={page}
                buffer={buffer}
                fill={fill}
                demo={demo}
                page={page}
                comparison={comparison}
                selection={selection}
                reveal={reveal}
                onSelect={(address) => onSelect(address)}
                onKeyDown={moveSelection}
                onTopAddress={onTopAddress}
            />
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
                        {t("buffers.previousRange")}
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
                        {t("buffers.nextRange")}
                    </button>
                </nav>
            )}
        </>
    );
}

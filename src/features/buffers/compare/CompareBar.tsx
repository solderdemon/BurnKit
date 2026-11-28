import {
    CaretDown,
    CaretUp,
    GitDiff,
    Info,
    Warning,
} from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import type { BufferMetadata } from "../../../shared/contracts";
import { hex, size } from "../../../shared/format";
import { useTranslation } from "../../../shared/i18n";
import { bufferRange } from "../bufferClient";
import { type ComparisonSummary, comparisonWindow } from "./compareClient";

/** The Compare action; its tooltip gives the reason when it is unavailable. */
export function CompareButton({
    blockedReason,
    disabled,
    running,
    onCompare,
}: {
    blockedReason: string | null;
    disabled: boolean;
    running: boolean;
    onCompare: () => void;
}) {
    const t = useTranslation();
    return (
        <span data-tooltip={t(blockedReason ?? "buffers.compareTitle")}>
            <button
                type="button"
                className="secondary"
                disabled={disabled || running || blockedReason !== null}
                onClick={onCompare}
            >
                <GitDiff size={15} aria-hidden="true" />
                {running ? t("buffers.comparing") : t("buffers.compare")}
            </button>
        </span>
    );
}

function summaryText(
    summary: ComparisonSummary,
    t: ReturnType<typeof useTranslation>,
) {
    if (summary.identical)
        return t("buffers.compareIdentical", {
            count: summary.comparedBytes.toLocaleString(),
        });
    if (summary.runs === 0) return t("buffers.compareCommonIdentical");
    return t("buffers.compareDiffers", {
        bytes: summary.differingBytes.toLocaleString(),
        runs: summary.runs.toLocaleString(),
        first: hex(summary.first ?? 0, 8),
        last: hex(summary.last ?? 0, 8),
    });
}

/** Notes on the size rule and the run index for a summary. */
function summaryNotes(
    summary: ComparisonSummary,
    t: ReturnType<typeof useTranslation>,
) {
    const notes: string[] = [];
    if (summary.paddedTo !== null)
        notes.push(
            t("buffers.comparePadded", {
                size: size(summary.paddedTo, t("buffers.bytes")),
                chip: summary.chipName ?? "",
            }),
        );
    if (summary.imageExceedsRegion)
        notes.push(
            t("buffers.compareImageTooLarge", { chip: summary.chipName ?? "" }),
        );
    if (summary.shorter)
        notes.push(
            t(
                summary.shorter.buffer === "image"
                    ? "buffers.compareImageShorter"
                    : "buffers.compareDumpShorter",
                {
                    count: summary.shorter.uncomparedBytes.toLocaleString(),
                    address: hex(summary.comparedBytes, 8),
                },
            ),
        );
    if (summary.unindexedFrom !== null)
        notes.push(
            t("buffers.compareCapped", {
                limit: summary.runLimit.toLocaleString(),
                address: hex(summary.unindexedFrom, 8),
            }),
        );
    return notes;
}

/** The image and dump values at the selection while it is a difference. */
function useSelectedDifference(
    demo: boolean,
    buffer: BufferMetadata,
    summary: ComparisonSummary,
    selection: number | null,
) {
    const [values, setValues] = useState<{
        address: number;
        viewed: number;
        other: number | null;
    }>();
    useEffect(() => {
        setValues(undefined);
        if (selection === null || selection >= buffer.size) return;
        let current = true;
        Promise.all([
            bufferRange(demo, buffer, selection, 1),
            comparisonWindow(demo, summary, buffer.id, selection, 1),
        ]).then(
            ([viewed, other]) => {
                if (current)
                    setValues({
                        address: selection,
                        viewed: viewed[0],
                        other: other[0] ?? null,
                    });
            },
            () => {},
        );
        return () => {
            current = false;
        };
    }, [demo, buffer, summary, selection]);
    if (!values || values.other === values.viewed) return null;
    return values;
}

export default function CompareBar({
    demo,
    buffer,
    summary,
    selection,
    notice,
    onJump,
}: {
    demo: boolean;
    buffer: BufferMetadata;
    summary: ComparisonSummary;
    selection: number | null;
    notice: string | null;
    onJump: (forward: boolean) => void;
}) {
    const t = useTranslation();
    const selected = useSelectedDifference(demo, buffer, summary, selection);
    const notes = summaryNotes(summary, t);
    const image = buffer.id === "image" ? selected?.viewed : selected?.other;
    const dump = buffer.id === "dump" ? selected?.viewed : selected?.other;
    const value = (byte: number | null | undefined) =>
        byte === null || byte === undefined
            ? t("buffers.noByte")
            : hex(byte, 2);
    return (
        <section className="compare-bar" aria-label={t("buffers.comparison")}>
            <div className="compare-summary">
                {summary.identical ? (
                    <Info size={14} aria-hidden="true" />
                ) : (
                    <Warning size={14} aria-hidden="true" />
                )}
                <span role="status">{summaryText(summary, t)}</span>
                {summary.runs > 0 && (
                    <span className="compare-nav">
                        <button
                            type="button"
                            className="secondary compare-step"
                            aria-label={t("buffers.previousDifference")}
                            data-tooltip={t("buffers.previousDifference")}
                            onClick={() => onJump(false)}
                        >
                            <CaretUp size={14} aria-hidden="true" />
                        </button>
                        <button
                            type="button"
                            className="secondary compare-step"
                            aria-label={t("buffers.nextDifference")}
                            data-tooltip={t("buffers.nextDifference")}
                            onClick={() => onJump(true)}
                        >
                            <CaretDown size={14} aria-hidden="true" />
                        </button>
                    </span>
                )}
            </div>
            {(notes.length > 0 || notice || selected) && (
                <p className="compare-notes">
                    {selected && (
                        <span className="compare-selected selectable">
                            {t("buffers.selectedDifference", {
                                address: hex(selected.address, 8),
                                image: value(image),
                                dump: value(dump),
                            })}
                        </span>
                    )}
                    {notice && <span role="status">{t(notice)}</span>}
                    {notes.map((note) => (
                        <span key={note}>{note}</span>
                    ))}
                </p>
            )}
        </section>
    );
}

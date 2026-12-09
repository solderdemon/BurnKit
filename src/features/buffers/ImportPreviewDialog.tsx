import { Warning, X } from "@phosphor-icons/react";
import { useState } from "react";
import type {
    ChipDetail,
    ImportPreview,
    MemoryRegion,
} from "../../shared/contracts";
import { hex } from "../../shared/format";
import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { regionBytes } from "../chip-jobs/chipJobs";
import {
    addressFormatter,
    byteSize,
    formatName,
    parseAddress,
    rebase,
} from "./imageLayout";
import "./imageDialogs.css";

const listedRanges = 8;

/**
 * Shows where a sparse, addressed file lands in the buffer before it
 * replaces the current image, and lets the user choose the base address.
 */
export default function ImportPreviewDialog({
    preview,
    chip,
    region,
    pending,
    error,
    onCancel,
    onConfirm,
}: {
    preview: ImportPreview;
    chip: ChipDetail | null;
    /** The region the file is opened for. */
    region: MemoryRegion;
    pending: boolean;
    error: string | null;
    onCancel: () => void;
    onConfirm: (baseAddress: number) => void;
}) {
    const t = useTranslation();
    const { layout } = preview;
    const address = addressFormatter(layout.highestAddress);
    const fill = hex(layout.fill, 2);
    const [baseText, setBaseText] = useState(address(layout.baseAddress));
    const base = parseAddress(baseText);
    const result = base === null ? null : rebase(layout, base);
    const baseError =
        base === null || !result
            ? t("buffers.invalidBase")
            : result.error === "belowBase"
              ? t("errors.importBelowBase", {
                    lowest: address(layout.lowestAddress),
                    base: address(base),
                })
              : result.error === "tooLarge"
                ? t("buffers.baseTooLarge", { size: byteSize(result.size, t) })
                : null;
    const tooLargeForChip =
        result &&
        !baseError &&
        chip &&
        chip.fuseCount === null &&
        result.size > regionBytes(chip, region);

    const facts: [string, string][] = [
        [t("buffers.format"), formatName(preview.format, t)],
        [
            t("buffers.addressRange"),
            `${address(layout.lowestAddress)}–${address(layout.highestAddress)}`,
        ],
        [t("buffers.data"), byteSize(layout.dataBytes, t)],
        [t("buffers.dataRanges"), layout.rangeCount.toLocaleString()],
        [
            t("buffers.gaps"),
            layout.gapCount
                ? t("buffers.gapSummary", {
                      count: layout.gapCount.toLocaleString(),
                      size: byteSize(layout.gapBytes, t),
                  })
                : t("buffers.none"),
        ],
        [t("buffers.fillValue"), fill],
    ];
    if (layout.startAddress !== null)
        facts.push([t("buffers.startAddress"), address(layout.startAddress)]);

    const notices: string[] = [];
    if (layout.lowestAddress !== 0)
        notices.push(
            t("buffers.noticeBased", {
                lowest: address(layout.lowestAddress),
                base: address(base ?? layout.baseAddress),
            }),
        );
    if (result && !baseError && result.leadingFill > 0)
        notices.push(
            t("buffers.noticeLeadingFill", {
                size: byteSize(result.leadingFill, t),
                fill,
            }),
        );
    if (layout.gapCount > 0)
        notices.push(
            t("buffers.noticeGaps", {
                size: byteSize(layout.gapBytes, t),
                fill,
            }),
        );
    if (!layout.endRecord) notices.push(t("buffers.noticeNoEnd"));
    if (layout.duplicateBytes > 0)
        notices.push(
            t("buffers.noticeDuplicates", {
                count: layout.duplicateBytes.toLocaleString(),
            }),
        );

    return (
        <WorkspaceDialog
            titleId="import-preview-title"
            className="dialog import-preview"
            onClose={onCancel}
        >
            <div className="dialog-heading">
                <h2 id="import-preview-title">
                    {t("buffers.previewTitle", { name: preview.source })}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={onCancel}
                    aria-label={t("buffers.closePreview")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <dl className="image-facts selectable">
                {facts.map(([label, value]) => (
                    <div key={label}>
                        <dt>{label}</dt>
                        <dd>{value}</dd>
                    </div>
                ))}
            </dl>
            {notices.map((notice) => (
                <p key={notice} className="import-notice" role="status">
                    <Warning size={14} aria-hidden="true" />
                    {notice}
                </p>
            ))}
            {layout.rangeCount > 1 && (
                <details className="image-ranges">
                    <summary>{t("buffers.dataRanges")}</summary>
                    <ul className="selectable">
                        {layout.ranges.slice(0, listedRanges).map((range) => (
                            <li key={range.start}>
                                <code>
                                    {address(range.start)}–{address(range.end)}
                                </code>
                                <span>
                                    {byteSize(range.end - range.start + 1, t)}
                                </span>
                            </li>
                        ))}
                        {layout.rangeCount > listedRanges && (
                            <li>
                                {t("buffers.moreRanges", {
                                    count: (
                                        layout.rangeCount - listedRanges
                                    ).toLocaleString(),
                                })}
                            </li>
                        )}
                    </ul>
                </details>
            )}
            <div className="base-field">
                <label htmlFor="import-base">{t("buffers.baseAddress")}</label>
                <div className="base-input">
                    <input
                        id="import-base"
                        type="text"
                        spellCheck={false}
                        autoComplete="off"
                        value={baseText}
                        aria-invalid={baseError !== null}
                        aria-describedby="import-base-help"
                        onChange={(event) => setBaseText(event.target.value)}
                    />
                    <button
                        type="button"
                        className="secondary"
                        onClick={() =>
                            setBaseText(address(layout.lowestAddress))
                        }
                    >
                        {t("buffers.useLowest")}
                    </button>
                    <button
                        type="button"
                        className="secondary"
                        onClick={() => setBaseText(address(0))}
                    >
                        {t("buffers.useZero")}
                    </button>
                </div>
                <p id="import-base-help" className="base-help">
                    {baseError ??
                        (result &&
                            `${t("buffers.imageSize")}: ${byteSize(result.size, t)}`)}
                </p>
            </div>
            {tooLargeForChip && chip && result && (
                <p className="import-notice">
                    <Warning size={14} aria-hidden="true" />
                    {t("buffers.chipTooSmall", {
                        chip: chip.name,
                        capacity: byteSize(regionBytes(chip, region), t),
                    })}
                </p>
            )}
            {error && (
                <p className="import-notice" role="alert">
                    <Warning size={14} aria-hidden="true" />
                    {t(error)}
                </p>
            )}
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onCancel}>
                    {t("operations.cancel")}
                </button>
                <button
                    type="button"
                    className="primary"
                    disabled={pending || base === null || baseError !== null}
                    onClick={() => base !== null && onConfirm(base)}
                >
                    {t("buffers.loadImage")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

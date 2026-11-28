import { X } from "@phosphor-icons/react";
import { useState } from "react";
import type { BufferMetadata } from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import {
    addressFormatter,
    formatName,
    type SaveFormat,
    saveDetail,
    saveFormats,
} from "./imageLayout";
import "./imageDialogs.css";

/** Chooses the file format before the native save dialog opens. */
export default function SaveImageDialog({
    buffer,
    onClose,
    onSave,
}: {
    buffer: BufferMetadata;
    onClose: () => void;
    onSave: (format: SaveFormat) => void;
}) {
    const t = useTranslation();
    const [format, setFormat] = useState<SaveFormat>(
        saveFormats.find((candidate) => candidate === buffer.format) ?? "bin",
    );
    const layout = buffer.layout;
    const address = addressFormatter(
        (layout?.baseAddress ?? 0) + buffer.size - 1,
    );

    return (
        <WorkspaceDialog titleId="save-image-title" onClose={onClose}>
            <div className="dialog-heading">
                <h2 id="save-image-title">
                    {t("buffers.saveTitle", { name: buffer.source })}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={onClose}
                    aria-label={t("buffers.closeSave")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <fieldset className="save-formats">
                <legend>{t("buffers.format")}</legend>
                {saveFormats.map((candidate) => (
                    <label key={candidate}>
                        <input
                            type="radio"
                            name="save-format"
                            value={candidate}
                            checked={format === candidate}
                            onChange={() => setFormat(candidate)}
                        />
                        <span>
                            <strong>{formatName(candidate, t)}</strong>
                            <small>{saveDetail(candidate, buffer, t)}</small>
                        </span>
                    </label>
                ))}
            </fieldset>
            {format !== "bin" && layout && layout.baseAddress !== 0 && (
                <p className="notice">
                    {t("buffers.saveBased", {
                        base: address(layout.baseAddress),
                    })}
                </p>
            )}
            {format !== "bin" && layout?.startAddress != null && (
                <p className="notice">
                    {t("buffers.saveStart", {
                        address: address(layout.startAddress),
                    })}
                </p>
            )}
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onClose}>
                    {t("operations.cancel")}
                </button>
                <button
                    type="button"
                    className="primary"
                    onClick={() => onSave(format)}
                >
                    {t("buffers.saveButton")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

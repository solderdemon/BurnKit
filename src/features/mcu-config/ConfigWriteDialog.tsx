import { useState } from "react";
import { X } from "@phosphor-icons/react";
import { useTranslation } from "../../shared/i18n";
import type { ChipDetail } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import {
    changedBits,
    formatWord,
    riskLabels,
    type WordChange,
} from "./mcuConfig";

/**
 * The words a write changes, observed beside proposed. Changes that can
 * block programming need their own confirmation.
 */
export default function ConfigWriteDialog({
    chip,
    changes,
    onClose,
    onWrite,
}: {
    chip: ChipDetail;
    changes: WordChange[];
    onClose: () => void;
    onWrite: (accessRiskConfirmed: boolean) => void;
}) {
    const t = useTranslation();
    const [confirmed, setConfirmed] = useState(false);
    const [riskConfirmed, setRiskConfirmed] = useState(false);
    const risky = changes.some(({ risk }) => risk !== null);
    return (
        <WorkspaceDialog titleId="config-write-title" onClose={onClose}>
            <div className="dialog-heading">
                <h2 id="config-write-title">
                    {t("config.writeTitle", { name: chip.name })}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={onClose}
                    aria-label={t("operations.cancelOperation")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <table className="config-changes">
                <thead>
                    <tr>
                        <th scope="col">{t("config.word")}</th>
                        <th scope="col">{t("config.onChip")}</th>
                        <th scope="col">{t("config.proposed")}</th>
                        <th scope="col">{t("config.risk")}</th>
                    </tr>
                </thead>
                <tbody>
                    {changes.map(({ field, from, to, risk }) => (
                        <tr key={field.name}>
                            <th scope="row">{field.name}</th>
                            <td className="config-muted">
                                0x{formatWord(from, field.digits)}
                            </td>
                            <td>
                                0x{formatWord(to, field.digits)}
                                <span className="config-section">
                                    {changedBits(field, from, to).join(" ")}
                                </span>
                            </td>
                            <td>
                                {risk && (
                                    <span
                                        className="config-badge"
                                        data-risk={risk}
                                    >
                                        {t(riskLabels[risk])}
                                    </span>
                                )}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
            {risky && <p className="notice">{t("config.riskNotice")}</p>}
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={confirmed}
                    onChange={(event) => setConfirmed(event.target.checked)}
                />
                {t("config.confirmWrite")}
            </label>
            {risky && (
                <label className="confirmation">
                    <input
                        type="checkbox"
                        checked={riskConfirmed}
                        onChange={(event) =>
                            setRiskConfirmed(event.target.checked)
                        }
                    />
                    {t("config.confirmRisk")}
                </label>
            )}
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onClose}>
                    {t("operations.cancel")}
                </button>
                <button
                    type="button"
                    className="primary danger"
                    disabled={!confirmed || (risky && !riskConfirmed)}
                    onClick={() => onWrite(risky && riskConfirmed)}
                >
                    {t("config.write")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

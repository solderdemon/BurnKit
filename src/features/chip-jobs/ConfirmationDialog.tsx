import { useTranslation } from "../../shared/i18n";
import { X } from "@phosphor-icons/react";
import type { ChipDetail } from "../../shared/contracts";
import { size } from "../../shared/format";
import WorkspaceDialog from "../../shared/WorkspaceDialog";

export default function ConfirmationDialog({
    chip,
    destructiveConfirmed,
    blocked,
    onClose,
    onConfirmedChange,
    onRun,
}: {
    chip: ChipDetail;
    destructiveConfirmed: boolean;
    blocked: boolean;
    onClose: () => void;
    onConfirmedChange: (confirmed: boolean) => void;
    onRun: (operation: "erase", image: null, confirmed: boolean) => void;
}) {
    const t = useTranslation();
    return (
        <WorkspaceDialog titleId="operation-title" onClose={onClose}>
            <div className="dialog-heading">
                <h2 id="operation-title">
                    {t("operations.erase", { name: chip.name })}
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
            <p>
                {t("operations.eraseChipDetails", {
                    count: chip.pinCount,
                    model: chip.programmerModel,
                    size: size(chip.codeMemoryBytes, t("buffers.bytes")),
                })}
            </p>
            <p className="notice">
                {t(
                    "BurnKit erases the entire chip and checks that code memory is blank.",
                )}
            </p>
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={destructiveConfirmed}
                    onChange={(event) =>
                        onConfirmedChange(event.target.checked)
                    }
                />
                {t(
                    "I confirm the chip and its placement and understand that its current contents will be erased.",
                )}
            </label>
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onClose}>
                    {t("operations.cancel")}
                </button>
                <button
                    type="button"
                    className="primary danger"
                    disabled={!destructiveConfirmed || blocked}
                    onClick={() => {
                        onClose();
                        onRun("erase", null, destructiveConfirmed);
                    }}
                >
                    {t("operations.eraseChip")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

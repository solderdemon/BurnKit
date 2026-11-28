import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import { X } from "@phosphor-icons/react";
import type { ChipDetail } from "../../shared/contracts";
import { size } from "../../shared/format";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import UnvalidatedAcknowledgement from "./UnvalidatedAcknowledgement";
import type { RunOptions } from "./useChipJobWorkflow";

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
    onRun: (operation: "erase", image: null, options: RunOptions) => void;
}) {
    const t = useTranslation();
    const needsAcknowledgement = chip.support.acknowledgeDestructive;
    const [acknowledged, setAcknowledged] = useState(false);
    const details = {
        count: chip.pinCount,
        model: chip.programmerModel,
        size: size(chip.codeMemoryBytes, t("buffers.bytes")),
    };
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
                {chip.adapterPackage
                    ? t("operations.eraseChipDetailsAdapter", {
                          ...details,
                          package: chip.adapterPackage,
                      })
                    : t("operations.eraseChipDetails", details)}
            </p>
            <p className="notice">
                {t(
                    "BurnKit erases the entire chip and checks that code memory is blank.",
                )}
            </p>
            {needsAcknowledgement && (
                <UnvalidatedAcknowledgement
                    chip={chip}
                    acknowledged={acknowledged}
                    onChange={setAcknowledged}
                />
            )}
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
                    disabled={
                        !destructiveConfirmed ||
                        (needsAcknowledgement && !acknowledged) ||
                        blocked
                    }
                    onClick={() => {
                        onClose();
                        onRun("erase", null, {
                            confirmed: destructiveConfirmed,
                            acknowledged,
                        });
                    }}
                >
                    {t("operations.eraseChip")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

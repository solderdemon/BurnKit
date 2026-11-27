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
    return (
        <WorkspaceDialog titleId="operation-title" onClose={onClose}>
            <div className="dialog-heading">
                <h2 id="operation-title">Erase {chip.name}</h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={onClose}
                    aria-label="Cancel operation"
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <p>
                {chip.pinCount}-pin DIP · T48 ZIF · Code memory ·{" "}
                {size(chip.codeMemoryBytes)}
            </p>
            <p className="notice">
                BurnKit erases the entire chip and checks that code memory is
                blank.
            </p>
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={destructiveConfirmed}
                    onChange={(event) =>
                        onConfirmedChange(event.target.checked)
                    }
                />
                I confirm the chip and its placement and understand that its
                current contents will be erased.
            </label>
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onClose}>
                    Cancel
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
                    Erase chip
                </button>
            </div>
        </WorkspaceDialog>
    );
}

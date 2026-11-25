import { X } from "@phosphor-icons/react";
import type {
    BufferMetadata,
    ChipDetail,
    JobOperation,
} from "../../shared/contracts";
import { size } from "../../shared/format";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { bufferPadding, operationLabels } from "./chipJobs";

export type DestructiveOperation = Extract<JobOperation, "program" | "erase">;
export type Confirmation = {
    operation: DestructiveOperation;
    image: BufferMetadata | null;
};

export default function ConfirmationDialog({
    chip,
    confirmation,
    destructiveConfirmed,
    operationBlock,
    onClose,
    onConfirmedChange,
    onRun,
}: {
    chip: ChipDetail;
    confirmation: Confirmation;
    destructiveConfirmed: boolean;
    operationBlock: (
        operation: JobOperation,
        image: BufferMetadata | null,
    ) => string | null;
    onClose: () => void;
    onConfirmedChange: (confirmed: boolean) => void;
    onRun: (
        operation: JobOperation,
        image: BufferMetadata | null,
        confirmed: boolean,
    ) => void;
}) {
    return (
        <WorkspaceDialog titleId="operation-title" onClose={() => onClose()}>
            <div className="dialog-heading">
                <h2 id="operation-title">
                    {operationLabels[confirmation.operation]} {chip.name}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={() => onClose()}
                    aria-label="Cancel operation"
                >
                    <X size={22} aria-hidden="true" />
                </button>
            </div>
            <p>
                {chip.pinCount}-pin DIP · T48 ZIF · Code memory ·{" "}
                {size(chip.codeMemoryBytes)}
            </p>
            {confirmation.image && (
                <p>
                    <strong>{confirmation.image.source}</strong> ·{" "}
                    {size(confirmation.image.size)} · CRC-32{" "}
                    {confirmation.image.crc32}
                </p>
            )}
            {confirmation.image && bufferPadding(confirmation.image, chip) && (
                <p className="notice">
                    {bufferPadding(confirmation.image, chip)}
                </p>
            )}
            <p className="notice">
                {confirmation.operation === "program"
                    ? "BurnKit erases the entire chip, programs it from this buffer, and verifies every byte."
                    : "BurnKit erases the entire chip and checks that code memory is blank."}
            </p>
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={destructiveConfirmed}
                    onChange={(event) =>
                        onConfirmedChange(event.target.checked)
                    }
                />{" "}
                I confirm the chip and its placement and understand that its
                current contents will be erased.
            </label>
            <button
                type="button"
                className="primary"
                disabled={
                    !destructiveConfirmed ||
                    operationBlock(
                        confirmation.operation,
                        confirmation.image,
                    ) !== null
                }
                onClick={() => {
                    onClose();
                    onRun(
                        confirmation.operation,
                        confirmation.image,
                        destructiveConfirmed,
                    );
                }}
            >
                {operationLabels[confirmation.operation]} chip
            </button>
        </WorkspaceDialog>
    );
}

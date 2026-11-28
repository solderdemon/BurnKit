import { useTranslation } from "../../shared/i18n";
import { X } from "@phosphor-icons/react";
import type { ChipDetail, ZifPlacement } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipNameParts } from "./chipNames";
import SocketDiagram from "./SocketDiagram";
import "./chips.css";

/** Why the placement dialog opened: a message, and the chip pins to mark. */
export interface PlacementIssue {
    message: string;
    badPins: number[];
    /** How the diagram names `badPins`; pins without contact by default. */
    badPinsLabel?: string;
}

export default function PlacementDialog({
    chip,
    placementIssue,
    onClose,
}: {
    chip: ChipDetail & { placement: ZifPlacement };
    placementIssue?: PlacementIssue;
    onClose: () => void;
}) {
    const t = useTranslation();
    return (
        <WorkspaceDialog
            titleId="placement-title"
            className="dialog placement-dialog"
            onClose={() => onClose()}
        >
            <div className="dialog-heading">
                <h2 id="placement-title">
                    {chip.name} · DIP-{chip.pinCount}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={() => onClose()}
                    aria-label={t("chips.closeSocketPlacement")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            {placementIssue && (
                <div role="alert" className="notice placement-notice">
                    <p>{t(placementIssue.message)}</p>
                </div>
            )}
            <SocketDiagram
                placement={chip.placement}
                label={chipNameParts(chip.name).partNumber}
                badPins={placementIssue?.badPins ?? []}
                badPinsLabel={placementIssue?.badPinsLabel}
                compact
            />
        </WorkspaceDialog>
    );
}

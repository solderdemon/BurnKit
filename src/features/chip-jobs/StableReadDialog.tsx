import { X } from "@phosphor-icons/react";
import { useState } from "react";
import type { ChipDetail } from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { defaultPasses, passChoices } from "./stableRead";
import "./StableReadDialog.css";

/** Chooses the pass count of a stable read. */
export default function StableReadDialog({
    chip,
    blocked,
    onClose,
    onRun,
}: {
    chip: ChipDetail;
    blocked: string | null;
    onClose: () => void;
    onRun: (passes: number) => void;
}) {
    const t = useTranslation();
    const [passes, setPasses] = useState(defaultPasses);
    return (
        <WorkspaceDialog titleId="stable-read-title" onClose={onClose}>
            <div className="dialog-heading">
                <h2 id="stable-read-title">
                    {t("operations.stableReadTitle", { name: chip.name })}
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
            <p>{t("operations.stableReadExplanation")}</p>
            <fieldset className="pass-choices">
                <legend>{t("operations.stableReadPasses")}</legend>
                {passChoices.map((choice) => (
                    <label key={choice}>
                        <input
                            type="radio"
                            name="stable-read-passes"
                            value={choice}
                            checked={passes === choice}
                            onChange={() => setPasses(choice)}
                        />
                        {choice}
                    </label>
                ))}
            </fieldset>
            <p className="notice">{t("operations.stableReadNotice")}</p>
            {blocked && <p className="notice">{blocked}</p>}
            <div className="dialog-actions">
                <button type="button" className="secondary" onClick={onClose}>
                    {t("operations.cancel")}
                </button>
                <button
                    type="button"
                    className="primary"
                    disabled={blocked !== null}
                    onClick={() => {
                        onClose();
                        onRun(passes);
                    }}
                >
                    {t("operations.startStableRead", { count: passes })}
                </button>
            </div>
        </WorkspaceDialog>
    );
}

import { useTranslation } from "../../shared/i18n";
import type { ChipDetail } from "../../shared/contracts";

/**
 * The risk of writing a part that BurnKit has not validated on hardware,
 * and the acknowledgement that Erase and Program need for it. The backend
 * refuses the job without the acknowledgement as well.
 */
export default function UnvalidatedAcknowledgement({
    chip,
    acknowledged,
    disabled = false,
    onChange,
}: {
    chip: ChipDetail;
    acknowledged: boolean;
    disabled?: boolean;
    onChange: (acknowledged: boolean) => void;
}) {
    const t = useTranslation();
    return (
        <>
            <p className="notice" role="note">
                {t("operations.unvalidatedRisk", { name: chip.name })}
            </p>
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={acknowledged}
                    disabled={disabled}
                    onChange={(event) => onChange(event.target.checked)}
                />
                {t("operations.acknowledgeUnvalidated")}
            </label>
        </>
    );
}

import { useTranslation } from "../../shared/i18n";
import type { ChipDetail, MemoryRegion } from "../../shared/contracts";
import "./buffers.css";

/** What the workspace shows: a memory region, or an MCU's configuration. */
export type MemoryView = Extract<MemoryRegion, "code" | "data"> | "config";

const labels: Record<MemoryView, string> = {
    code: "buffers.code",
    data: "buffers.eeprom",
    config: "buffers.config",
};

/** Code, EEPROM, and Config, where the chip has more than code memory. */
export default function RegionSwitch({
    chip,
    view,
    disabled,
    onView,
}: {
    chip: ChipDetail;
    view: MemoryView;
    disabled: boolean;
    onView: (view: MemoryView) => void;
}) {
    const t = useTranslation();
    const views: MemoryView[] = [
        "code",
        ...(chip.dataMemoryBytes ? (["data"] as const) : []),
        ...(chip.configuration ? (["config"] as const) : []),
    ];
    if (views.length < 2) return null;
    return (
        <fieldset className="buffer-switch" aria-label={t("buffers.region")}>
            {views.map((option) => (
                <button
                    key={option}
                    type="button"
                    aria-pressed={view === option}
                    disabled={disabled}
                    onClick={() => onView(option)}
                >
                    {t(labels[option])}
                </button>
            ))}
        </fieldset>
    );
}

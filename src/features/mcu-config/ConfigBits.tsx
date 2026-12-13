import { useTranslation } from "../../shared/i18n";
import type { ConfigField } from "../../shared/contracts";
import { bitDigits, riskLabels } from "./mcuConfig";

/**
 * The named bits of a configuration word in its proposed value, bit 7
 * first. A single bit toggles on click; a field of several bits is edited
 * through the word.
 */
export default function ConfigBits({
    field,
    observed,
    proposed,
    disabled,
    onToggle,
}: {
    field: ConfigField;
    observed: number | null;
    proposed: number | null;
    disabled: boolean;
    onToggle: (mask: number) => void;
}) {
    const t = useTranslation();
    return (
        <ul className="config-bits">
            {field.bits.map((bit) => {
                const value = proposed ?? observed;
                const digits =
                    value === null ? "—" : bitDigits(value, bit.mask);
                const changed =
                    observed !== null &&
                    proposed !== null &&
                    ((observed ^ proposed) & bit.mask) !== 0;
                const single = (bit.mask & (bit.mask - 1)) === 0;
                const title = bit.risk ? t(riskLabels[bit.risk]) : undefined;
                const content = (
                    <>
                        <span>{bit.name}</span>
                        <span className="config-bit-value">{digits}</span>
                    </>
                );
                return (
                    <li
                        key={bit.name}
                        data-changed={changed}
                        data-risk={bit.risk ?? undefined}
                    >
                        {single ? (
                            <button
                                type="button"
                                className="config-bit"
                                disabled={disabled || proposed === null}
                                title={
                                    title ??
                                    t("config.toggleBit", { bit: bit.name })
                                }
                                onClick={() => onToggle(bit.mask)}
                            >
                                {content}
                            </button>
                        ) : (
                            <span className="config-bit" title={title}>
                                {content}
                            </span>
                        )}
                    </li>
                );
            })}
        </ul>
    );
}

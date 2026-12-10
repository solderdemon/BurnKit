import { useState } from "react";
import type { SerialChecksum, SerialFormat } from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import Select from "../../shared/Select";
import { binWidths, type SerialSettings } from "./batch";

/** Text typed for a number, kept while it does not parse. */
function NumberField({
    label,
    value,
    hex,
    onChange,
}: {
    label: string;
    value: number;
    hex?: boolean;
    onChange: (value: number) => void;
}) {
    const format = (number: number) =>
        Number.isNaN(number)
            ? ""
            : hex
              ? number.toString(16).toUpperCase()
              : number.toString();
    const [text, setText] = useState(() => format(value));
    const shown =
        Number.isNaN(value) || parse(text) === value ? text : format(value);

    function parse(input: string) {
        const digits = input.trim().replace(hex ? /^0x/i : /^$/, "");
        return (hex ? /^[0-9a-f]+$/i : /^\d+$/).test(digits)
            ? Number.parseInt(digits, hex ? 16 : 10)
            : Number.NaN;
    }

    return (
        <label className="serial-field">
            <span>{label}</span>
            <input
                type="text"
                inputMode={hex ? "text" : "numeric"}
                spellCheck={false}
                value={shown}
                aria-invalid={Number.isNaN(parse(shown))}
                onChange={(event) => {
                    setText(event.target.value);
                    onChange(parse(event.target.value));
                }}
            />
        </label>
    );
}

/** Where and how the next chip's serial number is written. */
export default function SerialFields({
    settings,
    onChange,
}: {
    settings: SerialSettings;
    onChange: (next: Partial<SerialSettings>) => void;
}) {
    const t = useTranslation();
    const bin = settings.format === "bin";
    return (
        <fieldset className="serial-fields">
            <label>
                <input
                    type="checkbox"
                    checked={settings.enabled}
                    onChange={(event) =>
                        onChange({ enabled: event.target.checked })
                    }
                />
                {t("operations.serialNumber")}
            </label>
            {settings.enabled && (
                <div className="serial-grid">
                    <NumberField
                        label={t("operations.serialNext")}
                        value={settings.next}
                        onChange={(next) => onChange({ next })}
                    />
                    <NumberField
                        label={t("operations.serialAddress")}
                        value={settings.address}
                        hex
                        onChange={(address) => onChange({ address })}
                    />
                    <span className="serial-field">
                        <span>{t("operations.serialFormat")}</span>
                        <Select<SerialFormat>
                            aria-label={t("operations.serialFormat")}
                            value={settings.format}
                            options={[
                                {
                                    value: "bin",
                                    label: t("operations.serialBin"),
                                },
                                { value: "ascii", label: "ASCII" },
                                { value: "bcd", label: "BCD" },
                            ]}
                            onChange={(format) =>
                                onChange({
                                    format,
                                    width:
                                        format === "bin"
                                            ? 4
                                            : Math.max(settings.width, 6),
                                })
                            }
                        />
                    </span>
                    {bin ? (
                        <span className="serial-field">
                            <span>{t("operations.serialBytes")}</span>
                            <Select
                                aria-label={t("operations.serialBytes")}
                                value={String(settings.width)}
                                options={binWidths.map((width) => ({
                                    value: String(width),
                                    label: String(width),
                                }))}
                                onChange={(width) =>
                                    onChange({ width: Number(width) })
                                }
                            />
                        </span>
                    ) : (
                        <NumberField
                            key={settings.format}
                            label={t("operations.serialDigitsLabel")}
                            value={settings.width}
                            onChange={(width) => onChange({ width })}
                        />
                    )}
                    {bin && (
                        <span className="serial-field">
                            <span>{t("operations.serialOrder")}</span>
                            <Select
                                aria-label={t("operations.serialOrder")}
                                value={settings.littleEndian ? "le" : "be"}
                                options={[
                                    {
                                        value: "le",
                                        label: t("operations.littleEndian"),
                                    },
                                    {
                                        value: "be",
                                        label: t("operations.bigEndian"),
                                    },
                                ]}
                                onChange={(order) =>
                                    onChange({ littleEndian: order === "le" })
                                }
                            />
                        </span>
                    )}
                    <span className="serial-field">
                        <span>{t("operations.serialChecksum")}</span>
                        <Select<SerialChecksum>
                            aria-label={t("operations.serialChecksum")}
                            value={settings.checksum}
                            options={[
                                { value: "none", label: t("operations.none") },
                                { value: "xor", label: "XOR" },
                                { value: "crc8", label: "CRC-8" },
                            ]}
                            onChange={(checksum) => onChange({ checksum })}
                        />
                    </span>
                </div>
            )}
        </fieldset>
    );
}

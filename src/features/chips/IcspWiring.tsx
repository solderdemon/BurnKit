import { useId } from "react";
import { useTranslation } from "../../shared/i18n";
import type { IcspGuide } from "../../shared/contracts";

/**
 * Which pin of the programmer's ICSP header goes to which pin or signal of
 * the chip, as the library's verified table for the chip's class gives it.
 */
export default function IcspWiring({
    guide,
    power,
}: {
    guide: IcspGuide;
    /** The target power switch, where jobs run over ICSP. */
    power?: { on: boolean; disabled: boolean; onChange: (on: boolean) => void };
}) {
    const t = useTranslation();
    const titleId = useId();
    return (
        <section className="icsp-wiring" aria-labelledby={titleId}>
            <h2 id={titleId}>{t("icsp.wiring")}</h2>
            <p className="icsp-class">{t(guide.title)}</p>
            {power && (
                <label className="icsp-power">
                    <input
                        type="checkbox"
                        checked={power.on}
                        disabled={power.disabled}
                        onChange={(event) =>
                            power.onChange(event.target.checked)
                        }
                    />
                    {t("icsp.powerTarget")}
                </label>
            )}
            <table className="selectable">
                <thead>
                    <tr>
                        <th scope="col">{t("icsp.header")}</th>
                        <th scope="col">{t("icsp.signal")}</th>
                        <th scope="col">{t("icsp.chip")}</th>
                    </tr>
                </thead>
                <tbody>
                    {guide.wires.map((wire) => (
                        <tr key={wire.headerPin}>
                            <td>{wire.headerPin}</td>
                            <td>{wire.signal}</td>
                            <td>
                                {wire.chipPin !== null && (
                                    <span className="icsp-chip-pin">
                                        {wire.chipPin}
                                    </span>
                                )}
                                {wire.chipSignal}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
            {guide.notes.map((note) => (
                <p key={note} className="icsp-note">
                    {t(note)}
                </p>
            ))}
        </section>
    );
}

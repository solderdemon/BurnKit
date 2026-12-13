import { useTranslation } from "../../shared/i18n";
import type { IcspGuide } from "../../shared/contracts";

/**
 * Which pin of the programmer's ICSP header goes to which pin or signal of
 * the chip, as the library's verified table for the chip's class gives it.
 */
export default function IcspWiring({ guide }: { guide: IcspGuide }) {
    const t = useTranslation();
    return (
        <section className="icsp-wiring" aria-labelledby="icsp-wiring-title">
            <h2 id="icsp-wiring-title">{t("icsp.wiring")}</h2>
            <p className="icsp-class">{t(guide.title)}</p>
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

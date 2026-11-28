import { size } from "../../shared/format";
import { useTranslation } from "../../shared/i18n";
import SocketDiagram from "../chips/SocketDiagram";
import { type SramEntry, sramPlacement } from "./sramCatalog";
import "../chips/chips.css";

export default function SramInspector({ sram }: { sram: SramEntry }) {
    const t = useTranslation();
    const { profile } = sram;
    return (
        <aside className="inspector" aria-labelledby="inspector-title">
            <h2 id="inspector-title">{t("app.chipInspector")}</h2>
            <h3 className="selectable">{sram.name}</h3>
            <p className="inspector-subtitle">{sram.manufacturer}</p>
            <dl className="selectable">
                <div>
                    <dt>{t("chips.memory")}</dt>
                    <dd>{size(profile.bytes, t("buffers.bytes"))}</dd>
                </div>
                <div>
                    <dt>{t("chips.packagePins")}</dt>
                    <dd>{profile.pins}</dd>
                </div>
                <div>
                    <dt>{t("chips.connection")}</dt>
                    <dd>{t("chips.zifSocket")}</dd>
                </div>
            </dl>
            <h2>{t("chips.socketPlacement")}</h2>
            <SocketDiagram
                placement={sramPlacement(profile)}
                label={profile.part}
                badPins={[]}
                compact
            />
        </aside>
    );
}

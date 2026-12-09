import { Info, ShieldCheck, Warning } from "@phosphor-icons/react";
import type { BufferMetadata } from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import {
    addressFormatter,
    byteSize,
    formatName,
    layoutNotices,
} from "./imageLayout";

/** File name, size, format, and address facts for the selected buffer. */
export default function BufferHeader({ buffer }: { buffer: BufferMetadata }) {
    const t = useTranslation();
    const fuses = buffer.region === "fuses";
    const layout = buffer.layout;
    const address = layout ? addressFormatter(layout.highestAddress) : null;
    const notices = layout ? layoutNotices(layout, t) : [];
    const plain = layout ? !layout.endRecord : false;
    return (
        <>
            <div className="buffer-meta selectable">
                <strong data-tooltip={buffer.source}>{buffer.source}</strong>
                <span>
                    {buffer.size.toLocaleString()}{" "}
                    {fuses ? t("buffers.fuses") : t("buffers.bytes")}
                </span>
                {buffer.format && buffer.format !== "jedec" && (
                    <span>{formatName(buffer.format, t)}</span>
                )}
                <span>
                    {fuses
                        ? t("buffers.jedecFuseMapOneBit")
                        : buffer.region === "data"
                          ? t("buffers.eeprom")
                          : t("buffers.code")}
                </span>
                {layout && address && (
                    <>
                        <span>
                            <code>
                                {address(layout.lowestAddress)}–
                                {address(layout.highestAddress)}
                            </code>
                        </span>
                        <span>
                            {t("buffers.headerBase", {
                                address: address(layout.baseAddress),
                            })}
                        </span>
                        {layout.gapCount > 0 && (
                            <span>
                                {t("buffers.headerGaps", {
                                    count: layout.gapCount.toLocaleString(),
                                    size: byteSize(layout.gapBytes, t),
                                })}
                            </span>
                        )}
                    </>
                )}
                <span>
                    CRC-32 <code>{buffer.crc32}</code>
                </span>
                {buffer.stablePasses && (
                    <span
                        className="buffer-stable"
                        data-tooltip={t("buffers.stableDumpHint", {
                            count: buffer.stablePasses,
                        })}
                    >
                        <ShieldCheck size={13} aria-hidden="true" />
                        {t("buffers.stableDump", {
                            count: buffer.stablePasses,
                        })}
                    </span>
                )}
            </div>
            {notices.length > 0 && (
                <p
                    className={plain ? "buffer-warning" : "buffer-message"}
                    role="status"
                >
                    {plain ? (
                        <Warning size={14} aria-hidden="true" />
                    ) : (
                        <Info size={14} aria-hidden="true" />
                    )}
                    {notices.join(" ")}
                </p>
            )}
        </>
    );
}

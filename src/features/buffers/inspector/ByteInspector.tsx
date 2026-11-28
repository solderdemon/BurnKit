import { useEffect, useState } from "react";
import type { BufferMetadata } from "../../../shared/contracts";
import { hex } from "../../../shared/format";
import { useTranslation } from "../../../shared/i18n";
import { bufferRange } from "../bufferClient";
import { interpret } from "./byteValues";
import "./byteInspector.css";

/** Reads up to four bytes from the selection through the bounded range command. */
function useSelectedBytes(
    demo: boolean,
    buffer: BufferMetadata,
    address: number | null,
) {
    const [bytes, setBytes] = useState<{
        address: number;
        values: Uint8Array;
    }>();
    const [error, setError] = useState("");
    const { id, revision, crc32, size } = buffer;
    useEffect(() => {
        setError("");
        if (address === null || address >= size) return;
        let current = true;
        bufferRange(
            demo,
            { id, revision, crc32 },
            address,
            Math.min(4, size - address),
        ).then(
            (values) => {
                if (current) setBytes({ address, values });
            },
            (reason) => {
                if (current) setError(String(reason));
            },
        );
        return () => {
            current = false;
        };
    }, [demo, id, revision, crc32, size, address]);
    return { values: bytes?.address === address ? bytes.values : null, error };
}

/** The selected byte and the 16- and 32-bit values that start at it. */
export default function ByteInspector({
    demo,
    buffer,
    address,
}: {
    demo: boolean;
    buffer: BufferMetadata;
    address: number | null;
}) {
    const t = useTranslation();
    const { values, error } = useSelectedBytes(demo, buffer, address);
    const outside = address !== null && address >= buffer.size;
    const view = values ? interpret(values) : null;
    const row = (label: string, value: string | null, detail?: string) => (
        <div key={label}>
            <dt>{label}</dt>
            <dd>
                {value ?? (
                    <span className="muted">{t("buffers.notEnoughBytes")}</span>
                )}
                {value !== null && detail && <small>{detail}</small>}
            </dd>
        </div>
    );
    return (
        <section
            className="byte-inspector"
            aria-labelledby="byte-inspector-title"
        >
            <h2 id="byte-inspector-title">{t("buffers.byteInspector")}</h2>
            {address === null ? (
                <p className="inspector-empty">
                    {t("buffers.byteInspectorEmpty")}
                </p>
            ) : outside ? (
                <p className="inspector-empty">{t("buffers.byteOutside")}</p>
            ) : error ? (
                <p className="inspector-empty" role="alert">
                    {t(error)}
                </p>
            ) : (
                <dl className="selectable" aria-live="polite">
                    {row(
                        t("buffers.address"),
                        hex(address, 8),
                        address.toLocaleString(),
                    )}
                    {view && (
                        <>
                            {row(t("buffers.byteHex"), hex(view.byte, 2))}
                            {row(t("buffers.byteDecimal"), String(view.byte))}
                            {row(t("buffers.byteBinary"), view.binary)}
                            {row(
                                t("buffers.byteAscii"),
                                view.ascii ?? t("buffers.notPrintable"),
                            )}
                            {view.words.map(({ label, value, digits }) =>
                                row(
                                    t(`buffers.${label}`),
                                    value === null ? null : hex(value, digits),
                                    value?.toLocaleString(),
                                ),
                            )}
                        </>
                    )}
                </dl>
            )}
        </section>
    );
}

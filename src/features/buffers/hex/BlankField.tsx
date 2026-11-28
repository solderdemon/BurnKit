import { type ComponentProps, useMemo } from "react";
import type { BufferMetadata, ChipDetail } from "../../../shared/contracts";
import { useTranslation } from "../../../shared/i18n";
import HexView from "./HexView";
import "../buffers.css";

/** Whether the chip has a byte-wide region to show before an image is open. */
export function hasBlankField(chip: ChipDetail | null): chip is ChipDetail {
    return chip !== null && chip.fuseCount === null && chip.codeMemoryBytes > 0;
}

/**
 * A chip's memory filled with one value, such as an erased code region. It is
 * only a view: no buffer exists, so it cannot be saved, compared, or programmed.
 */
export default function BlankField({
    size,
    value,
    title,
    detail,
    ...view
}: {
    size: number;
    value: number;
    title: string;
    detail: string;
} & Pick<
    ComponentProps<typeof HexView>,
    "demo" | "selection" | "reveal" | "onSelect" | "onTopAddress"
>) {
    const t = useTranslation();
    const buffer = useMemo<BufferMetadata>(
        () => ({
            id: "image",
            revision: 0,
            source: "",
            size,
            crc32: "",
            chipName: null,
            region: "code",
            format: null,
            layout: null,
        }),
        [size],
    );
    return (
        <div className="blank-field">
            <div className="buffer-meta">
                <strong>{title}</strong>
                <span>
                    {size.toLocaleString()} {t("buffers.bytes")}
                </span>
                <span>{detail}</span>
            </div>
            <HexView {...view} buffer={buffer} fill={value} comparison={null} />
        </div>
    );
}

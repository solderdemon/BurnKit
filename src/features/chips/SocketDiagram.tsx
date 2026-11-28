import { useTranslation } from "../../shared/i18n";
import type { ZifPlacement } from "../../shared/contracts";
import "./chips.css";

const width = 150;
const center = width / 2;
const pitch = 9;
const bodyTop = 20;
const bodyPad = 8;

export default function SocketDiagram({
    placement,
    badPins,
    compact = false,
}: {
    placement: ZifPlacement;
    badPins: number[];
    compact?: boolean;
}) {
    const t = useTranslation();
    const half = placement.socketPins / 2;
    const firstSocketPin = placement.chipPinToSocket[0];
    const lastChipRow = placement.chipPinToSocket.length / 2;
    const unusedRows = half - lastChipRow;
    const contacts = Array.from(
        { length: placement.socketPins },
        (_, index) => {
            const socketPin = index + 1;
            const chipPin = placement.chipPinToSocket.indexOf(socketPin) + 1;
            const left = socketPin <= half;
            const row = left ? socketPin : placement.socketPins + 1 - socketPin;
            return { socketPin, chipPin, left, row };
        },
    );
    const chipPins = placement.chipPinToSocket.length;
    const rowY = (row: number) => bodyTop + bodyPad + pitch * (row - 0.5);
    const bodyHeight = half * pitch + bodyPad * 2;
    const bodyBottom = bodyTop + bodyHeight;
    const chipTop = rowY(firstSocketPin) - pitch / 2 + 0.5;
    const chipBottom = rowY(firstSocketPin + lastChipRow - 1) + pitch / 2 - 0.5;
    const corners = [
        { pin: 1, left: true, y: chipTop },
        { pin: chipPins, left: false, y: chipTop },
        { pin: lastChipRow, left: true, y: chipBottom },
        { pin: lastChipRow + 1, left: false, y: chipBottom },
    ];

    return (
        <figure className={compact ? "zif-figure zif-compact" : "zif-figure"}>
            <div className="zif-drawing" aria-hidden="true">
                <svg
                    viewBox={`0 0 ${width} ${bodyBottom + 36}`}
                    role="presentation"
                >
                    <text className="zif-label" x={center} y={11}>
                        {t("chips.usbEnd")}
                    </text>
                    <rect
                        className="zif-body"
                        x={30}
                        y={bodyTop}
                        width={90}
                        height={bodyHeight}
                        rx={6}
                    />
                    <rect
                        className="zif-groove"
                        x={58}
                        y={bodyTop + 5}
                        width={34}
                        height={bodyHeight - 10}
                        rx={3}
                    />
                    <rect
                        className="zif-lever-base"
                        x={103}
                        y={bodyBottom - 3}
                        width={12}
                        height={9}
                        rx={2}
                    />
                    <rect
                        className="zif-lever-arm"
                        x={107.5}
                        y={bodyBottom + 6}
                        width={3}
                        height={14}
                    />
                    <rect
                        className="zif-lever-knob"
                        x={104.5}
                        y={bodyBottom + 18}
                        width={9}
                        height={14}
                        rx={4.5}
                    />
                    <text
                        className="zif-label zif-label-end"
                        x={98}
                        y={bodyBottom + 28}
                    >
                        {t("chips.lever")}
                    </text>
                    {contacts.map(({ socketPin, chipPin, left, row }) => {
                        const state = badPins.includes(chipPin)
                            ? "missing"
                            : chipPin
                              ? "seated"
                              : "unused";
                        return (
                            <g
                                key={socketPin}
                                data-state={state}
                                data-pin-one={chipPin === 1 || undefined}
                            >
                                <rect
                                    className="zif-slot"
                                    x={left ? 37 : 99}
                                    y={rowY(row) - 3}
                                    width={14}
                                    height={6}
                                    rx={1.5}
                                />
                                {chipPin > 0 && (
                                    <rect
                                        className="zif-leg"
                                        x={left ? 40 : 96}
                                        y={rowY(row) - 2}
                                        width={14}
                                        height={4}
                                        rx={1}
                                    />
                                )}
                            </g>
                        );
                    })}
                    <rect
                        className="zif-chip"
                        x={52}
                        y={chipTop}
                        width={46}
                        height={chipBottom - chipTop}
                        rx={2.5}
                    />
                    <path
                        className="zif-notch"
                        d={`M${center - 5} ${chipTop}a5 5 0 0 0 10 0z`}
                    />
                    <circle
                        className="zif-dot"
                        cx={59}
                        cy={chipTop + 7}
                        r={2}
                    />
                    <text
                        className="zif-chip-label"
                        x={center}
                        y={(chipTop + chipBottom) / 2 + 3.5}
                    >
                        DIP-{chipPins}
                    </text>
                    {corners.map(({ pin, left, y }) => (
                        <text
                            key={pin}
                            className={
                                left
                                    ? "zif-number zif-label-end"
                                    : "zif-number zif-label-start"
                            }
                            data-pin-one={pin === 1 || undefined}
                            x={left ? 26 : 124}
                            y={
                                y === chipTop
                                    ? chipTop + pitch / 2 + 3
                                    : chipBottom - pitch / 2 + 3.5
                            }
                        >
                            {pin}
                        </text>
                    ))}
                </svg>
            </div>
            <figcaption>
                <strong>{t("chips.pin1Zif", { pin: firstSocketPin })}</strong>
                <p>
                    {t(
                        "Place the notch and pin 1 toward the USB end. Insert the chip directly in the socket, leaving {{count}} rows open at the lever end.",
                        { count: unusedRows },
                    )}
                </p>
                <p>{t("chips.closeTheLeverAfterSeating")}</p>
            </figcaption>
        </figure>
    );
}

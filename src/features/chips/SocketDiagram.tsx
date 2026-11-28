import { useId } from "react";
import { useTranslation } from "../../shared/i18n";
import type { ZifPlacement } from "../../shared/contracts";
import "./chips.css";

const width = 150;
const center = width / 2;
const pitch = 9;
const bodyTop = 20;
const bodyPad = 8;

/**
 * The chip in the ZIF socket. `badPins` are chip pins without contact, or
 * the pins that `badPinsLabel` names (a plural message with `pins`): they
 * are drawn hatched and numbered, and listed in text for screen readers.
 *
 * With `adapter`, the drawn DIP is the DIP side of an adapter, and the
 * caption says how to seat the adapter.
 *
 * A placement without chip pins draws the empty socket. `badPins` are then
 * socket positions, marked on their contacts, and `note` replaces the
 * seating instructions.
 */
export default function SocketDiagram({
    placement,
    badPins,
    badPinsLabel = "chips.pinsWithoutContact",
    compact = false,
    note,
    adapter = false,
}: {
    placement: ZifPlacement;
    badPins: number[];
    badPinsLabel?: string;
    compact?: boolean;
    note?: string;
    adapter?: boolean;
}) {
    const t = useTranslation();
    const hatchId = `zif-hatch-${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
    const half = placement.socketPins / 2;
    const seated = placement.chipPinToSocket.length > 0;
    const firstSocketPin = placement.chipPinToSocket[0] ?? 1;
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
    // Seated, a chip pin is marked; empty, a socket position.
    const marked = (chipPin: number, socketPin: number) =>
        seated
            ? chipPin > 0 && badPins.includes(chipPin)
            : badPins.includes(socketPin);
    const missing = contacts.filter(({ chipPin, socketPin }) =>
        marked(chipPin, socketPin),
    );
    const missingList = [...missing]
        .sort((a, b) => a.chipPin - b.chipPin || a.socketPin - b.socketPin)
        .map(({ chipPin, socketPin }) =>
            seated
                ? t("chips.pinAtSocket", { pin: chipPin, socket: socketPin })
                : String(socketPin),
        )
        .join(", ");
    const rowY = (row: number) => bodyTop + bodyPad + pitch * (row - 0.5);
    const bodyHeight = half * pitch + bodyPad * 2;
    const bodyBottom = bodyTop + bodyHeight;
    const chipTop = rowY(firstSocketPin) - pitch / 2 + 0.5;
    const chipBottom = rowY(firstSocketPin + lastChipRow - 1) + pitch / 2 - 0.5;
    // A pin without contact carries its own number label.
    const corners = [
        { pin: 1, left: true, y: chipTop },
        { pin: chipPins, left: false, y: chipTop },
        { pin: lastChipRow, left: true, y: chipBottom },
        { pin: lastChipRow + 1, left: false, y: chipBottom },
    ].filter(({ pin }) => seated && !badPins.includes(pin));

    return (
        <figure className={compact ? "zif-figure zif-compact" : "zif-figure"}>
            <div className="zif-drawing" aria-hidden="true">
                <svg
                    viewBox={`0 0 ${width} ${bodyBottom + 36}`}
                    role="presentation"
                >
                    <defs>
                        <pattern
                            id={hatchId}
                            width={3}
                            height={3}
                            patternUnits="userSpaceOnUse"
                            patternTransform="rotate(45)"
                        >
                            <rect
                                className="zif-hatch-ground"
                                width={3}
                                height={3}
                            />
                            <rect
                                className="zif-hatch-line"
                                width={1.5}
                                height={3}
                            />
                        </pattern>
                    </defs>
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
                        const state = marked(chipPin, socketPin)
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
                                    style={
                                        state === "missing" && !seated
                                            ? { fill: `url(#${hatchId})` }
                                            : undefined
                                    }
                                />
                                {chipPin > 0 && (
                                    <rect
                                        className="zif-leg"
                                        x={left ? 40 : 96}
                                        y={rowY(row) - 2}
                                        width={14}
                                        height={4}
                                        rx={1}
                                        style={
                                            state === "missing"
                                                ? { fill: `url(#${hatchId})` }
                                                : undefined
                                        }
                                    />
                                )}
                            </g>
                        );
                    })}
                    {seated && (
                        <>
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
                        </>
                    )}
                    {missing.map(({ chipPin, socketPin, left, row }) => (
                        <text
                            key={`missing-${socketPin}`}
                            className={
                                left
                                    ? "zif-number zif-missing-number zif-label-end"
                                    : "zif-number zif-missing-number zif-label-start"
                            }
                            x={left ? 26 : 124}
                            y={rowY(row) + 3}
                        >
                            ×{seated ? chipPin : socketPin}
                        </text>
                    ))}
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
                {missing.length > 0 && (
                    <span className="zif-missing-list">
                        {t(badPinsLabel, {
                            count: missing.length,
                            pins: missingList,
                        })}
                    </span>
                )}
                {seated ? (
                    <>
                        <strong>
                            {t(
                                adapter
                                    ? "chips.adapterPin1Zif"
                                    : "chips.pin1Zif",
                                { pin: firstSocketPin },
                            )}
                        </strong>
                        <p>
                            {adapter
                                ? t("chips.seatAdapter", {
                                      pins: chipPins,
                                      count: unusedRows,
                                  })
                                : t(
                                      "Place the notch and pin 1 toward the USB end. Insert the chip directly in the socket, leaving {{count}} rows open at the lever end.",
                                      { count: unusedRows },
                                  )}
                        </p>
                        <p>{t("chips.closeTheLeverAfterSeating")}</p>
                    </>
                ) : (
                    note && <p>{note}</p>
                )}
            </figcaption>
        </figure>
    );
}

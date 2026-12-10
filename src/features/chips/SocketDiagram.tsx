import { useTranslation } from "../../shared/i18n";
import type { ZifPlacement } from "../../shared/contracts";
import "./chips.css";

const width = 160;
const center = width / 2;
const pitch = 9;
const margin = 2;
const leverLength = 22;
const bodyPad = 14;
const slot = { width: 30, height: 4.5, left: 35, right: 95 };
// The chip covers the inner end of the slots; its legs reach into them.
const chip = { left: 58, width: 44, leg: 5 };
const labelSize = 11;
const notch = 5;

/**
 * The chip in the ZIF socket, seen from the front of the programmer, with
 * the lever at the bottom (T48) or at the top (T56, T76). Socket pin 1 is
 * at the top left either way. `badPins` are chip pins without contact, or
 * the pins that `badPinsLabel` names (a plural message with `pins`): they
 * are drawn in red and numbered, and listed in text for screen readers.
 *
 * With `adapter`, the drawn DIP is the DIP side of an adapter, and the
 * caption says how to seat the adapter.
 *
 * `label` is written along the chip; by default, its package.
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
    label,
}: {
    placement: ZifPlacement;
    badPins: number[];
    badPinsLabel?: string;
    compact?: boolean;
    note?: string;
    adapter?: boolean;
    label?: string;
}) {
    const t = useTranslation();
    const half = placement.socketPins / 2;
    const seated = placement.chipPinToSocket.length > 0;
    const firstSocketPin = placement.chipPinToSocket[0] ?? 1;
    const lastChipRow = placement.chipPinToSocket.length / 2;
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
    // Row 1 is the top row, which holds socket pin 1.
    const bodyTop = margin + (placement.leverTop ? leverLength : 0);
    const rowY = (row: number) => bodyTop + bodyPad + pitch * (row - 0.5);
    const bodyHeight = half * pitch + bodyPad * 2;
    const bodyBottom = bodyTop + bodyHeight;
    const firstY = rowY(firstSocketPin);
    const lastY = rowY(firstSocketPin + lastChipRow - 1);
    const chipTop = firstY - pitch / 2;
    const chipBottom = lastY + pitch / 2;
    // The label shrinks to the chip, clear of the notch.
    const text = label ?? `DIP-${chipPins}`;
    const room = chipBottom - notch - chipTop - 8;
    const textSize = Math.min(labelSize, room / (text.length * 0.62));
    // A pin without contact carries its own number label.
    const corners = [
        { pin: 1, left: true, y: firstY },
        { pin: chipPins, left: false, y: firstY },
        { pin: lastChipRow, left: true, y: lastY },
        { pin: lastChipRow + 1, left: false, y: lastY },
    ].filter(({ pin }) => seated && !badPins.includes(pin));

    return (
        <figure className={compact ? "zif-figure zif-compact" : "zif-figure"}>
            <div className="zif-drawing" aria-hidden="true">
                <svg
                    viewBox={`0 0 ${width} ${margin + bodyHeight + leverLength}`}
                    role="presentation"
                >
                    <path
                        className="zif-lever"
                        d={
                            placement.leverTop
                                ? `M124 ${bodyTop}v-10`
                                : `M124 ${bodyBottom}v10`
                        }
                    />
                    <circle
                        className="zif-lever"
                        cx={124}
                        cy={placement.leverTop ? bodyTop - 15 : bodyBottom + 15}
                        r={5}
                    />
                    <rect
                        className="zif-body"
                        x={28}
                        y={bodyTop}
                        width={104}
                        height={bodyHeight}
                        rx={6}
                    />
                    <rect
                        className="zif-groove"
                        x={center - 4}
                        y={bodyTop + 1.25}
                        width={8}
                        height={bodyHeight - 2.5}
                    />
                    {contacts.map(({ socketPin, chipPin, left, row }) => {
                        const missing = marked(chipPin, socketPin);
                        return (
                            <g
                                key={socketPin}
                                data-state={missing ? "missing" : undefined}
                                data-pin-one={chipPin === 1 || undefined}
                            >
                                <rect
                                    className="zif-slot"
                                    x={left ? slot.left : slot.right}
                                    y={rowY(row) - slot.height / 2}
                                    width={slot.width}
                                    height={slot.height}
                                    rx={1.5}
                                />
                                {chipPin > 0 && (
                                    <rect
                                        className="zif-leg"
                                        x={
                                            left
                                                ? chip.left - chip.leg
                                                : chip.left + chip.width
                                        }
                                        y={rowY(row) - slot.height / 2}
                                        width={chip.leg}
                                        height={slot.height}
                                    />
                                )}
                            </g>
                        );
                    })}
                    {seated && (
                        <>
                            <rect
                                className="zif-chip"
                                x={chip.left}
                                y={chipTop}
                                width={chip.width}
                                height={chipBottom - chipTop}
                                rx={3}
                            />
                            <path
                                className="zif-notch"
                                d={`M${center - notch} ${chipTop}a${notch} ${notch} 0 0 0 ${2 * notch} 0z`}
                            />
                            <circle
                                className="zif-dot"
                                cx={chip.left + 7}
                                cy={chipTop + 8}
                                r={2.5}
                            />
                            <text
                                className="zif-chip-label"
                                style={{ fontSize: textSize }}
                                transform={`translate(${center} ${(chipTop + chipBottom + notch) / 2}) rotate(-90)`}
                                y={textSize * 0.35}
                            >
                                {text}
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
                            x={left ? 23 : 137}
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
                            x={left ? 23 : 137}
                            y={y + 3}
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
                    <strong>
                        {t(adapter ? "chips.adapterPin1Zif" : "chips.pin1Zif", {
                            pin: firstSocketPin,
                        })}
                    </strong>
                ) : (
                    note && <p>{note}</p>
                )}
            </figcaption>
        </figure>
    );
}

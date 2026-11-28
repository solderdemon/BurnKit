import type { ZifPlacement } from "../../shared/contracts";
import "./chips.css";

export default function SocketDiagram({
    placement,
    badPins,
    compact = false,
}: {
    placement: ZifPlacement;
    badPins: number[];
    compact?: boolean;
}) {
    const half = placement.socketPins / 2;
    const firstSocketPin = placement.chipPinToSocket[0];
    const lastChipRow = placement.chipPinToSocket.length / 2;
    const unusedRows = half - lastChipRow;
    const contacts = Array.from(
        { length: placement.socketPins },
        (_, index) => {
            const socketPin = index + 1;
            const chipPin = placement.chipPinToSocket.indexOf(socketPin) + 1;
            const row =
                socketPin <= half
                    ? socketPin
                    : placement.socketPins + 1 - socketPin;
            return { socketPin, chipPin, row };
        },
    );

    return (
        <figure className={compact ? "zif-figure zif-compact" : "zif-figure"}>
            <div className="zif-drawing" aria-hidden="true">
                <span className="zif-end">USB end</span>
                <div className="zif-socket">
                    <div
                        className="zif-chip"
                        style={{
                            gridRow: `${firstSocketPin} / span ${lastChipRow}`,
                        }}
                    >
                        <span>DIP-{placement.chipPinToSocket.length}</span>
                    </div>
                    {contacts.map(({ socketPin, chipPin, row }) => (
                        <span
                            key={socketPin}
                            className="zif-pin"
                            data-state={
                                badPins.includes(chipPin)
                                    ? "missing"
                                    : chipPin
                                      ? "seated"
                                      : "unused"
                            }
                            data-pin-one={chipPin === 1 || undefined}
                            style={{
                                gridColumn: socketPin <= half ? 1 : 3,
                                gridRow: row,
                            }}
                        />
                    ))}
                    <span className="zif-handle" />
                </div>
                <span className="zif-end zif-lever">ZIF lever</span>
            </div>
            <figcaption>
                <strong>Pin 1 → ZIF {firstSocketPin}</strong>
                <p>
                    Place the notch and pin 1 toward the USB end. Insert the
                    chip directly in the socket, leaving {unusedRows} rows open
                    at the lever end.
                </p>
                <p>Close the lever after seating the chip.</p>
            </figcaption>
        </figure>
    );
}

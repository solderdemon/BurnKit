import { useState } from "react";
import type { ChipDetail, ConnectionMethod } from "../../shared/contracts";

/** Where jobs reach the chip, and whether the programmer powers its board. */
export interface ChipConnection {
    method: ConnectionMethod;
    /** Over ICSP: VCC on the header. Off unless chosen, for each chip. */
    icspPower: boolean;
}

/** An in-circuit-only entry runs over ICSP; every other chip in the socket. */
function defaultConnection(chip: ChipDetail | null): ChipConnection {
    return {
        method: chip?.icsp?.inCircuitOnly ? "icsp" : "zif",
        icspPower: false,
    };
}

/**
 * The chip as jobs over this connection see it: over ICSP, its ICSP
 * capabilities and no socket placement or adapter.
 */
export function overConnection(
    chip: ChipDetail | null,
    connection: ChipConnection,
): ChipDetail | null {
    if (!chip || connection.method !== "icsp" || !chip.icspCapabilities)
        return chip;
    return {
        ...chip,
        capabilities: chip.icspCapabilities,
        placement: null,
        adapter: null,
    };
}

/** The connection chosen for the selected chip, reset when it changes. */
export function useChipConnection(chip: ChipDetail | null) {
    const name = chip?.name ?? null;
    const [chosen, setChosen] = useState<{
        name: string | null;
        connection: ChipConnection;
    }>({ name, connection: defaultConnection(chip) });
    const connection =
        chosen.name === name ? chosen.connection : defaultConnection(chip);
    const update = (change: Partial<ChipConnection>) =>
        setChosen({ name, connection: { ...connection, ...change } });
    return {
        connection,
        activeChip: overConnection(chip, connection),
        /** The socket or ICSP, where the chip offers both. */
        setMethod: (method: ConnectionMethod) =>
            update({ method, icspPower: false }),
        setIcspPower: (icspPower: boolean) => update({ icspPower }),
    };
}

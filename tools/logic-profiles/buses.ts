import {
    type Expect,
    type Level,
    type Row,
    bit,
    bus,
    not,
    numbers,
    openCollector,
    profile,
    word,
} from "./profile";

const driven = (level: Level): Expect => level;
const patterns = [0x00, 0xff, 0x55, 0xaa];

/**
 * Octal transceivers. Directions change through an isolated vector, so the
 * programmer and the chip never drive a pin together.
 */
function transceiver(
    names: string,
    controls: [string, string],
    toB: Row,
    toA: Row,
    isolated: Row,
    inverting: boolean,
    [driveA, driveB]: ((level: Level) => Expect)[],
) {
    const a = "A1 A2 A3 A4 A5 A6 A7 A8";
    const b = "B8 B7 B6 B5 B4 B3 B2 B1";
    const rows = [
        isolated,
        ...patterns.map((value) => ({ ...toB, ...byte("A", value) })),
        isolated,
        ...patterns.map((value) => ({ ...toA, ...byte("B", value) })),
        isolated,
    ];
    return profile(
        names,
        `${controls[0]} ${a} G ${b} ${controls[1]} V`,
        rows,
        (row) => {
            const side = (to: string, from: string, drive = driven) =>
                bus<Expect>(
                    to,
                    8,
                    (i) => {
                        const level = row[`${from}${i + 1}`] as
                            | Level
                            | undefined;
                        if (level === undefined) return "Z";
                        return drive(inverting ? not(level) : level);
                    },
                    1,
                );
            return {
                ...("A1" in row ? {} : side("A", "B", driveA)),
                ...("B1" in row ? {} : side("B", "A", driveB)),
            };
        },
    );
}
const byte = (prefix: string, value: number) =>
    bus(prefix, 8, (i) => bit(value, i), 1);

const dualEnable = (
    name: string,
    inverting: boolean,
    drive: (level: Level) => Expect,
) =>
    transceiver(
        name,
        ["GAB", "GBA"],
        { GAB: 1, GBA: 1 },
        { GAB: 0, GBA: 0 },
        { GAB: 0, GBA: 1 },
        inverting,
        [drive, drive],
    );
const directed = (name: string, inverting: boolean) =>
    transceiver(
        name,
        ["DIR", "OE"],
        { DIR: 1, OE: 0 },
        { DIR: 0, OE: 0 },
        { DIR: 0, OE: 1 },
        inverting,
        [openCollector, driven],
    );

/** Dual inverting 4-to-1 multiplexers; a disabled half reads `disabled`. */
function multiplexer(name: string, disabled: Expect) {
    const rows: Row[] = numbers(4).flatMap((select) =>
        [1 << select, 0xf & ~(1 << select)].map((data) => ({
            ...word("S", 2, select),
            ...word("IA", 4, data),
            ...word("IB", 4, ~data),
            EA: 0,
            EB: 0,
        })),
    );
    for (const data of [0, 0xf])
        rows.push(
            ...([
                [0, 1],
                [1, 0],
                [1, 1],
            ] as Level[][]).map(([EA, EB]) => ({
                ...word("S", 2, 2),
                ...word("IA", 4, data),
                ...word("IB", 4, data),
                EA,
                EB,
            })),
        );
    return profile(
        name,
        "EA S1 IA3 IA2 IA1 IA0 YA G YB IB0 IB1 IB2 IB3 S0 EB V",
        rows,
        (row) => {
            const select = Number(row.S0) + 2 * Number(row.S1);
            const half = (side: string): Expect =>
                row[`E${side}`]
                    ? disabled
                    : not(row[`I${side}${select}`] as Level);
            return { YA: half("A"), YB: half("B") };
        },
    );
}

export const busProfiles = [
    multiplexer("74352", 1),
    multiplexer("74353", "Z"),
    dualEnable("74620", true, driven),
    dualEnable("74621", false, openCollector),
    dualEnable("74622", true, openCollector),
    directed("74638", true),
    directed("74639", false),
];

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

const number = (row: Row, pins: string[]) =>
    pins.reduce((sum, pin, i) => sum + (row[pin] === 1 ? 1 << i : 0), 0);

/** Dual 4-bit addressable latch with common enable and clear. */
function addressableLatch() {
    const rows: Row[] = [];
    const add = (E: Level, CL: Level, address: number, DA: Level, DB: Level) =>
        rows.push({ E, CL, ...word("A", 2, address), DA, DB });
    // A latch is written with the address and data stable around the enable.
    const write = (address: number, a: Level, b: Level) => {
        add(1, 1, address, a, b);
        add(0, 1, address, a, b);
        add(1, 1, address, a, b);
    };
    add(1, 0, 0, 0, 0);
    for (const i of numbers(4)) write(i, 1, not(bit(i, 0)));
    for (const i of numbers(4)) write(i, bit(i, 0), 1);
    add(1, 0, 0, 1, 1);
    for (const i of numbers(4)) add(0, 0, i, 1, not(bit(i, 0)));
    const state = { A: [0, 0, 0, 0] as Level[], B: [0, 0, 0, 0] as Level[] };
    return profile(
        "74256",
        "A0 A1 DA QA0 QA1 QA2 QA3 G QB0 QB1 QB2 QB3 DB E CL V",
        rows,
        (row) => {
            const address = number(row, ["A0", "A1"]);
            for (const side of ["A", "B"] as const) {
                if (!row.CL) state[side].fill(0);
                if (!row.E) state[side][address] = row[`D${side}`] as Level;
            }
            return {
                ...bus("QA", 4, (i) => state.A[i]),
                ...bus("QB", 4, (i) => state.B[i]),
            };
        },
    );
}

/** 4-bit shift register, parallel load while PE is high. */
function universalShift() {
    const rows: Row[] = [];
    const add = (PE: Level, DS: Level, data: number, row: Row = {}) =>
        rows.push({ PE, DS, CP: "C", OE: 1, ...word("P", 4, data), ...row });
    for (const data of [0x0, 0xf, 0x5, 0xa]) add(1, 0, data);
    for (const serial of [1, 1, 0, 1, 0, 0, 0] as Level[]) add(0, serial, 0xf);
    add(1, 0, 0x9);
    add(1, 0, 0x6, { CP: 0 });
    add(1, 0, 0x6, { CP: 0, OE: 0 });
    let state = 0;
    return profile(
        "74295",
        "DS P0 P1 P2 P3 PE G OE CP Q3 Q2 Q1 Q0 V",
        rows,
        (row) => {
            if (row.CP === "C")
                state = row.PE
                    ? number(row, ["P0", "P1", "P2", "P3"])
                    : ((state << 1) | Number(row.DS)) & 0xf;
            return bus<Expect>("Q", 4, (i) => (row.OE ? bit(state, i) : "Z"));
        },
    );
}

function multiplexedRegister() {
    const rows: Row[] = [];
    for (const data of [0x0, 0xf, 0x5, 0xa])
        for (const S of [0, 1] as Level[])
            rows.push({
                S,
                CP: "C",
                ...bus("X", 4, (i) => bit(data, i)),
                ...bus("Y", 4, (i) => not(bit(data, i))),
            });
    rows.push({ ...rows[rows.length - 2], CP: 0 });
    let state: Level[] = [];
    return profile(
        "74398",
        "S Q0 N0 X0 Y0 Y1 X1 N1 Q1 G CP Q2 N2 X2 Y2 Y3 X3 N3 Q3 V",
        rows,
        (row) => {
            if (row.CP === "C")
                state = numbers(4).map(
                    (i) => row[`${row.S ? "Y" : "X"}${i}`] as Level,
                );
            return {
                ...bus("Q", 4, (i) => state[i]),
                ...bus("N", 4, (i) => not(state[i])),
            };
        },
    );
}

/** Shift register behind an output register; pin 13 clears or disables it. */
function storedShift(name: string, pin13: "RCLR" | "OE") {
    const clears = pin13 === "RCLR";
    const rows: Row[] = [];
    const add = (row: Row) =>
        rows.push({
            SER: 0,
            SRCLR: 1,
            SRCK: 0,
            RCK: 0,
            [pin13]: clears ? 1 : 0,
            ...row,
        });
    add({ SRCLR: 0, [pin13]: clears ? 0 : 1 });
    add({ RCK: "C" });
    for (const data of [0xff, 0x00, 0x55, 0xaa, 0x01])
        for (const i of numbers(8)) {
            add({ SER: bit(data, 7 - i), SRCK: "C" });
            add({ RCK: "C" });
        }
    add({ SRCLR: 0 });
    add({ RCK: "C" });
    for (let i = 0; i < 8; i++) add({ SER: 1, SRCK: "C" });
    add({ RCK: "C" });
    add({ [pin13]: clears ? 0 : 1 });
    let shift = 0;
    let stored: number | null = null;
    return profile(
        name,
        `Q1 Q2 Q3 Q4 Q5 Q6 Q7 G QS SRCLR SRCK RCK ${pin13} SER Q0 V`,
        rows,
        (row) => {
            if (!row.SRCLR) shift = 0;
            else if (row.SRCK === "C")
                shift = ((shift << 1) | Number(row.SER)) & 0xff;
            if (row.RCK === "C") stored = shift;
            if (clears && !row.RCLR) stored = 0;
            const output = (i: number): Expect => {
                if (!clears && row.OE) return "Z";
                if (stored === null) return "X";
                return clears
                    ? bit(stored, i)
                    : openCollector(bit(stored, i));
            };
            return { ...bus("Q", 8, output), QS: bit(shift, 7) };
        },
    );
}

/** 4 x 4 register file; a disabled read floats on both output types. */
function registerFile(name: string, output: (level: Level) => Expect) {
    const rows: Row[] = [];
    const add = (EW: Level, ER: Level, at: number, read: number, data: number) =>
        rows.push({
            EW,
            ER,
            WA: bit(at, 0),
            WB: bit(at, 1),
            RA: bit(read, 0),
            RB: bit(read, 1),
            ...bus("D", 4, (i) => bit(data, i), 1),
        });
    for (const contents of [
        [0x1, 0x2, 0x4, 0x8],
        [0xe, 0xd, 0xb, 0x7],
        [0x5, 0xa, 0x0, 0xf],
    ]) {
        for (const [at, data] of contents.entries()) {
            add(1, 1, at, 0, data);
            add(0, 1, at, 0, data);
            add(1, 1, at, 0, data);
        }
        for (const read of numbers(4)) add(1, 0, 0, read, 0);
    }
    const memory: number[] = [0, 0, 0, 0];
    return profile(
        name,
        "D2 D3 D4 RB RA Q4 Q3 G Q2 Q1 ER EW WB WA D1 V",
        rows,
        (row) => {
            if (!row.EW)
                memory[number(row, ["WA", "WB"])] = number(row, [
                    "D1",
                    "D2",
                    "D3",
                    "D4",
                ]);
            const word = memory[number(row, ["RA", "RB"])];
            return bus<Expect>(
                "Q",
                4,
                (i) => (row.ER ? "Z" : output(bit(word, i))),
                1,
            );
        },
    );
}

export const registerProfiles = [
    registerFile("74170", openCollector),
    addressableLatch(),
    universalShift(),
    multiplexedRegister(),
    storedShift("74594", "RCLR"),
    storedShift("74596", "OE"),
    registerFile("74670", (level) => level),
];

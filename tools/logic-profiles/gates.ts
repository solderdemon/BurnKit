import {
    type Drive,
    type Expect,
    type Level,
    type Row,
    bit,
    numbers,
    openCollector,
    profile,
} from "./profile";

/** Identical gates: each runs every input combination, offset per gate. */
function gates(
    names: string,
    pins: string,
    count: number,
    inputs: string,
    output: (values: Level[]) => Expect,
) {
    const combinations = 1 << inputs.length;
    const rows = numbers(combinations).map((step) => {
        const row: Row = {};
        for (const gate of numbers(count))
            for (const [i, input] of [...inputs].entries())
                row[`${input}${gate + 1}`] = bit(
                    (step + gate) % combinations,
                    i,
                );
        return row;
    });
    return profile(names, pins, rows, (row) =>
        Object.fromEntries(
            numbers(count).map((gate) => [
                `Y${gate + 1}`,
                output(
                    [...inputs].map(
                        (input) => row[`${input}${gate + 1}`] as Level,
                    ),
                ),
            ]),
        ),
    );
}

const hex = "A1 Y1 A2 Y2 A3 Y3 G Y4 A4 Y5 A5 Y6 A6 V";
const inverted = (value: boolean) => openCollector(value ? 0 : 1);
const all = (values: Level[]) => values.every((value) => value === 1);
const any = (values: Level[]) => values.some((value) => value === 1);

/** Excess-3 decoders with the 7442 pinout. */
function decoder(name: string, code: (digit: number) => number) {
    return profile(
        name,
        "Y0 Y1 Y2 Y3 Y4 Y5 Y6 G Y7 Y8 Y9 D C B A V",
        numbers(16).map((value) => ({
            A: bit(value, 0),
            B: bit(value, 1),
            C: bit(value, 2),
            D: bit(value, 3),
        })),
        (row) => {
            const value = ["A", "B", "C", "D"].reduce(
                (sum, pin, i) => sum + ((row[pin] as Level) << i),
                0,
            );
            return Object.fromEntries(
                numbers(10).map((digit) => [
                    `Y${digit}`,
                    code(digit) === value ? 0 : 1,
                ]),
            );
        },
    );
}

/** 8-bit comparators with the 74688 pinout. */
function comparator(
    names: string,
    output: (equal: boolean) => Expect,
) {
    const pairs = [
        [0, 0],
        [0xff, 0xff],
        [0x55, 0x55],
        [0xaa, 0xaa],
        [0x55, 0xaa],
        ...numbers(8).flatMap((i) => [
            [1 << i, 0],
            [0, 1 << i],
        ]),
    ];
    const rows = [0, 1].flatMap((enable) =>
        pairs.slice(0, enable ? 4 : undefined).map(([p, q]) => {
            const row: Row = { E: enable as Drive };
            for (const i of numbers(8)) {
                row[`P${i}`] = bit(p, i);
                row[`Q${i}`] = bit(q, i);
            }
            return row;
        }),
    );
    return profile(
        names,
        "E P0 Q0 P1 Q1 P2 Q2 P3 Q3 G P4 Q4 P5 Q5 P6 Q6 P7 Q7 Y V",
        rows,
        (row) => ({
            Y: output(
                row.E === 0 &&
                    numbers(8).every((i) => row[`P${i}`] === row[`Q${i}`]),
            ),
        }),
    );
}

export const gateProfiles = [
    // The vendored catalog expects driven highs from these open-collector parts.
    gates("7405,7406,7416", hex, 6, "A", ([a]) => inverted(a === 1)),
    gates("7407", hex, 6, "A", ([a]) => openCollector(a)),
    gates(
        "7412",
        "A1 B1 A2 B2 C2 Y2 G Y3 A3 B3 C3 Y1 C1 V",
        3,
        "ABC",
        (values) => inverted(all(values)),
    ),
    gates(
        "7433",
        "Y1 A1 B1 Y2 A2 B2 G A3 B3 Y3 A4 B4 Y4 V",
        4,
        "AB",
        (values) => inverted(any(values)),
    ),
    // The vendored catalog lists the 7425 as a 20-pin 74245.
    gates(
        "7425",
        "A1 B1 S1 C1 D1 Y1 G Y2 A2 B2 S2 C2 D2 V",
        2,
        "ABCDS",
        ([a, b, c, d, s]) => (s && any([a, b, c, d]) ? 0 : 1),
    ),
    decoder("7443", (digit) => digit + 3),
    decoder("7444", (digit) => (digit + 3) ^ ((digit + 3) >> 1)),
    comparator("74518,74519", (equal) => (equal ? "Z" : 0)),
    comparator("74520,74521", (equal) => (equal ? 0 : 1)),
];

import { type Level, type Row, bit, numbers, profile, word } from "./profile";

const value = (row: Row, prefix: string, width: number) =>
    numbers(width).reduce((sum, i) => sum + (row[`${prefix}${i}`] === 1 ? 1 << i : 0), 0);

function synchronous(names: string) {
    const rows: Row[] = [];
    const add = (count: number, row: Row, data = 0) => {
        for (let i = 0; i < count; i++)
            rows.push({
                UP: 1,
                CP: "C",
                CEP: 0,
                CET: 0,
                PE: 1,
                ...word("P", 4, data),
                ...row,
            });
    };
    for (const data of [0xa, 0x5, 0xd]) add(1, { PE: 0 }, data);
    add(17, {});
    add(2, { CEP: 1 });
    add(2, { CET: 1 });
    add(17, { UP: 0 });
    let count = 0;
    return profile(
        names,
        "UP CP P0 P1 P2 P3 CEP G PE CET Q3 Q2 Q1 Q0 TC V",
        rows,
        (row) => {
            if (row.PE === 0) count = value(row, "P", 4);
            else if (row.CEP === 0 && row.CET === 0)
                count = (count + (row.UP ? 1 : 15)) % 16;
            const end = row.UP ? 15 : 0;
            return {
                ...word("Q", 4, count),
                TC: row.CET === 0 && count === end ? 0 : 1,
            };
        },
    );
}

/** A divide-by-two and a divide-by-`modulus` section, clocked separately. */
function presettable(names: string, modulus: number, presets: number[]) {
    const rows: Row[] = [];
    const add = (row: Row, data = 0) =>
        rows.push({ PL: 1, MR: 1, CP0: 0, CP1: 0, ...word("P", 4, data), ...row });
    add({ MR: 0 });
    add({});
    for (const data of presets) {
        add({ PL: 0 }, data);
        add({});
    }
    add({ MR: 0 });
    add({});
    for (let i = 0; i < 3; i++) add({ CP0: "C" });
    for (let i = 0; i <= modulus; i++) add({ CP1: "C" });
    let low: Level = 0;
    let high = 0;
    return profile(
        names,
        "PL Q2 P2 P0 Q0 CP1 G CP0 Q1 P1 P3 Q3 MR V",
        rows,
        (row) => {
            if (row.MR === 0) {
                low = 0;
                high = 0;
            } else if (row.PL === 0) {
                const data = value(row, "P", 4);
                low = bit(data, 0);
                high = data >> 1;
            } else {
                if (row.CP0 === "C") low = low ? 0 : 1;
                if (row.CP1 === "C") high = (high + 1) % modulus;
            }
            return { Q0: low, ...word("Q", 4, low + 2 * high) };
        },
    );
}

function registered() {
    const rows: Row[] = [];
    const add = (row: Row) =>
        rows.push({ OE: 0, CLR: 1, CE: 0, CPC: 0, CPR: 0, ...row });
    const store = () => add({ CPR: "C" });
    add({ CLR: 0 });
    store();
    for (let count = 1; count <= 256; count++) {
        add({ CPC: "C" });
        if ([0x01, 0x02, 0x55, 0xaa, 0xff, 0x100].includes(count)) store();
    }
    add({ CPC: "C" });
    add({ CPC: "C", CE: 1 });
    store();
    add({ CLR: 0 });
    store();
    add({ OE: 1 });
    let count = 0;
    let stored: number | null = null;
    return profile(
        "74590",
        "Q1 Q2 Q3 Q4 Q5 Q6 Q7 G RCO CLR CPC CE CPR OE Q0 V",
        rows,
        (row) => {
            if (row.CLR === 0) count = 0;
            else if (row.CPC === "C" && row.CE === 0) count = (count + 1) % 256;
            if (row.CPR === "C") stored = count;
            const outputs = Object.fromEntries(
                numbers(8).map((i) => [
                    `Q${i}`,
                    row.OE ? "Z" : stored === null ? "X" : bit(stored, i),
                ]),
            );
            return { ...outputs, RCO: count === 255 ? 0 : 1 };
        },
    );
}

export const counterProfiles = [
    synchronous("74169,74669"),
    presettable("74176,74196", 5, [0x0, 0x9, 0x6, 0x5, 0x2]),
    presettable("74197", 8, [0x0, 0xf, 0x5, 0xa]),
    registered(),
];

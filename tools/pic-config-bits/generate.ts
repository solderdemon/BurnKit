/**
 * Builds `src-tauri/src/mcu_config/pic_config_bits.json`: the named fields
 * of every PIC configuration word in the chip catalog, from the config
 * tables of gputils (`libgputils/gpcfg-table.c`).
 *
 *     bun tools/pic-config-bits/generate.ts <gputils>/libgputils/gpcfg-table.c
 *
 * The catalog names PIC words `word1`, `word2`…: on 12-bit and 14-bit parts
 * one per configuration address, in address order; on PIC18 parts one per
 * CONFIGxL/CONFIGxH pair, the high byte in bits 8–15, at 0x300000 or, on
 * J-series parts, at the end of program memory. A catalog part that
 * gputils lists only in its F version (PIC16LF628A as PIC16F628A) takes that
 * version's fields. A part where gputils has a word the catalog lacks
 * numbers its words otherwise and is left out.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";

const root = new URL("../../", import.meta.url).pathname;
const output = `${root}src-tauri/src/mcu_config/pic_config_bits.json`;
const catalog = `${root}src-tauri/vendor/minipro-core/embedded/infoic.xml.gz`;

const tablePath = process.argv[2];
if (!tablePath) {
    console.error("usage: generate.ts <gputils>/libgputils/gpcfg-table.c");
    process.exit(1);
}
const table = readFileSync(tablePath, "utf8");

type Field = [name: string, mask: string];

/** Directive arrays: name → [[directive, mask]]. */
const directives = new Map<string, [string, number][]>();
for (const match of table.matchAll(
    /gp_cfg_directive_t (\w+)\[\] = \{([^;]*)\};/g,
)) {
    const entries = [...match[2].matchAll(/\{ "(\w+)"\s*, (0x[0-9A-F]+),/g)];
    directives.set(
        match[1],
        entries.map((entry) => [entry[1], Number.parseInt(entry[2], 16)]),
    );
}

/** Address arrays: name → [[address, directive array]]. */
const addresses = new Map<string, [number, string][]>();
for (const match of table.matchAll(
    /gp_cfg_addr_t (\w+)\[\] = \{([^;]*)\};/g,
)) {
    const entries = [
        ...match[2].matchAll(/\{ (0x[0-9A-F]+), 0x[0-9A-F]+,\s*\d+, (\w+)\s*\}/g),
    ];
    addresses.set(
        match[1],
        entries.map((entry) => [Number.parseInt(entry[1], 16), entry[2]]),
    );
}

/** Devices: name → address array. */
const devices = new Map<string, string>();
for (const match of table.matchAll(/\{ "(PIC\w+)"\s*,\s*\d+, (\w+)\s*\}/g)) {
    devices.set(match[1], match[2]);
}

/**
 * The catalog's words of one gputils address layout. PIC18 configuration
 * bytes pair into words from the first even address: at 0x300000, or at
 * the end of program memory on J-series parts.
 */
function words(layout: string, pic18: boolean): Record<string, Field[]> {
    const entries = [...(addresses.get(layout) ?? [])].sort(
        ([a], [b]) => a - b,
    );
    const base = (entries[0]?.[0] ?? 0) & ~1;
    const result: Record<string, [string, number][]> = {};
    const add = (word: string, name: string, mask: number) => {
        const fields = result[word] ?? [];
        result[word] = fields;
        const field = fields.find(([known]) => known === name);
        if (field) field[1] |= mask;
        // A second name for the same bits (IOFSCS beside IOSCFS) is an alias.
        else if (!fields.some(([, known]) => (known & mask) !== 0))
            fields.push([name, mask]);
    };
    entries.forEach(([address, array], index) => {
        const word = pic18
            ? `word${Math.floor((address - base) / 2) + 1}`
            : `word${index + 1}`;
        const shift = pic18 && address % 2 === 1 ? 8 : 0;
        for (const [name, mask] of directives.get(array) ?? []) {
            add(word, name, mask << shift);
        }
    });
    return Object.fromEntries(
        Object.entries(result).map(([word, fields]) => [
            word,
            fields
                .sort(([, a], [, b]) => b - a)
                .map(([name, mask]): Field => [
                    name,
                    `0x${mask.toString(16).padStart(4, "0")}`,
                ]),
        ]),
    );
}

/** The word names of each catalog PIC configuration. */
const xml = gunzipSync(readFileSync(catalog)).toString("utf8");
const configWords = new Map<string, Set<string>>();
for (const match of xml.matchAll(
    /<config\s+name="(pic_\d+)"([\s\S]*?)<\/config/g,
)) {
    const names = [...match[2].matchAll(/<fuse\s+name="(\w+)"/g)];
    configWords.set(match[1], new Set(names.map((name) => name[1])));
}

/** PIC part names in the catalog, without package or mode suffixes, with
 * the words of each of their entries. */
const catalogParts = new Map<string, Set<string>[]>();
for (const match of xml.matchAll(
    /<ic\s+name="([^"]*)"[^>]*?config="(pic_\d+)"/g,
)) {
    for (const name of match[1].split(",")) {
        const part = name.split(/[@(]/)[0].toUpperCase();
        const entries = catalogParts.get(part) ?? [];
        catalogParts.set(part, entries);
        entries.push(configWords.get(match[2]) ?? new Set());
    }
}

const layouts: Record<string, Record<string, Field[]>> = {};
const parts: Record<string, string> = {};
const misaligned: string[] = [];
for (const [part, entries] of [...catalogParts].sort(([a], [b]) =>
    a.localeCompare(b),
)) {
    const device = [part, part.replace("LF", "F")].find((name) =>
        devices.has(name),
    );
    if (!device) continue;
    const layout = devices.get(device) as string;
    const fields = words(layout, part.startsWith("PIC18"));
    // A word the catalog does not have means the two number the words
    // differently; such a part keeps the risk of the whole word.
    if (
        entries.some((names) =>
            Object.keys(fields).some((word) => !names.has(word)),
        )
    ) {
        misaligned.push(part);
        continue;
    }
    layouts[layout] = fields;
    parts[part] = layout;
}

const sortedLayouts = Object.fromEntries(
    Object.entries(layouts).sort(([a], [b]) => a.localeCompare(b)),
);
/** JSON with each [name, mask] pair on one line. */
const text = (value: unknown) =>
    JSON.stringify(value, null, 4).replace(
        /\[\s+("\w+"),\s+("0x[0-9a-f]+")\s+\]/g,
        "[$1, $2]",
    );
writeFileSync(
    output,
    `${text(
        {
            description:
                "PIC configuration fields per catalog word, generated by tools/pic-config-bits/generate.ts from gputils 1.5.2 (libgputils/gpcfg-table.c). Fields are listed from the highest bit, each with its mask in the word. A catalog part that gputils lists only in its F version takes that version's fields; a part whose words gputils numbers otherwise than the catalog is left out.",
            layouts: sortedLayouts,
            parts,
        })}\n`,
);
const missing = [...catalogParts.keys()].filter(
    (part) => !(part in parts) && !misaligned.includes(part),
);
console.log(
    `${Object.keys(parts).length} parts, ${Object.keys(layouts).length} layouts; words numbered otherwise: ${misaligned.join(" ") || "none"}; not in gputils: ${missing.sort().join(" ") || "none"}`,
);

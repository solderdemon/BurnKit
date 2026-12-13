import { demoVectors } from "../logic-test/demoVectors";
import type {
    AdapterGuide,
    ActionAvailability,
    CatalogEntry,
    ChipCapabilities,
    ChipDetail,
    ConfigField,
    IcspGuide,
    SupportSummary,
} from "../../shared/contracts";
import { demoAvr, demoI2cEeprom } from "./demoIcsp";
import {
    defaultModel as demoModel,
    partSupport,
} from "../../shared/supportTiers";

// Backend reasons, in the backend's wording, so they translate the same way.
const reasons = {
    noChipId: "This chip has no electronic ID.",
    noErase: "No electrical erase.",
    pld: "PLD: only 16V8, 20V8, and 22V10 are supported.",
    nand: "NAND bad-block handling is not supported.",
    unsupported: "Not supported for this chip.",
};

/** A demo part: its catalog facts and what the support rules allow. */
interface DemoPart extends Omit<CatalogEntry, "support"> {
    /** Opened by the T48 memory family default, not by an exact-part rule. */
    familyDefault?: boolean;
    unavailableReason?: string;
    bytes: number;
    pins: number;
    adapterPackage?: string;
    /** The DIP version the backend finds for an adapter package. */
    dipEquivalent?: string;
    expectedId?: number;
    /** Why Erase and Program are disabled on an enabled part. */
    noWrite?: string;
    /** The part has no electrical erase: Program runs without it. */
    noErase?: boolean;
    /** An MCU's EEPROM; its Erase clears the whole chip. */
    eepromBytes?: number;
    clearsWriteProtection?: boolean;
    /** A logic IC, opened for its test by the T48 logic rule. */
    logic?: boolean;
    /** An MCU's configuration words. */
    configuration?: ConfigField[];
    /** The ICSP wiring on the T48. */
    icsp?: IcspGuide;
}

/**
 * The ATmega328P words as the catalog's avr_11 configuration gives them,
 * with the bits the backend names from avr-libc.
 */
const atmegaConfiguration: ConfigField[] = [
    {
        name: "lfuse",
        section: "fuse",
        mask: 0xff,
        default: 0x62,
        digits: 2,
        risk: "clockSource",
        bits: [
            { name: "CKDIV8", mask: 0x80, risk: null },
            { name: "CKOUT", mask: 0x40, risk: null },
            { name: "SUT", mask: 0x30, risk: null },
            { name: "CKSEL", mask: 0x0f, risk: "clockSource" },
        ],
    },
    {
        name: "hfuse",
        section: "fuse",
        mask: 0xff,
        default: 0xd9,
        digits: 2,
        risk: "programmingAccess",
        bits: [
            { name: "RSTDISBL", mask: 0x80, risk: "programmingAccess" },
            { name: "DWEN", mask: 0x40, risk: "programmingAccess" },
            { name: "SPIEN", mask: 0x20, risk: "programmingAccess" },
            { name: "WDTON", mask: 0x10, risk: null },
            { name: "EESAVE", mask: 0x08, risk: null },
            { name: "BOOTSZ", mask: 0x06, risk: null },
            { name: "BOOTRST", mask: 0x01, risk: null },
        ],
    },
    {
        name: "efuse",
        section: "fuse",
        mask: 0x07,
        default: 0xf8,
        digits: 2,
        risk: null,
        bits: [{ name: "BODLEVEL", mask: 0x07, risk: null }],
    },
    {
        name: "lock",
        section: "lock",
        mask: 0x3f,
        default: 0xff,
        digits: 2,
        risk: "lockBits",
        bits: [],
    },
];

const parts: DemoPart[] = [
    {
        name: "SST39SF040",
        manufacturer: "Microchip",
        category: "norFlash",
        bytes: 524288,
        pins: 32,
        expectedId: 0xbfb7,
    },
    {
        name: "SST39SF010A",
        manufacturer: "Microchip",
        category: "norFlash",
        familyDefault: true,
        bytes: 131072,
        pins: 32,
        expectedId: 0xbfb5,
    },
    {
        name: "W25Q64FV@SOIC8",
        manufacturer: "Winbond",
        category: "spi",
        familyDefault: true,
        bytes: 8388608,
        pins: 8,
        adapterPackage: "SOIC8",
        dipEquivalent: "W25Q64FV",
        expectedId: 0xef4017,
        clearsWriteProtection: true,
    },
    {
        name: "AT28C256@DIP28",
        manufacturer: "Microchip",
        category: "parallelRom",
        familyDefault: true,
        bytes: 32768,
        pins: 28,
        clearsWriteProtection: true,
    },
    {
        name: "M27C256B@DIP28",
        manufacturer: "ST",
        category: "parallelRom",
        familyDefault: true,
        bytes: 32768,
        pins: 28,
        expectedId: 0x208d,
        noErase: true,
    },
    {
        name: "AT24C256@SOIC8",
        manufacturer: "Microchip",
        category: "serialEeprom",
        icsp: demoI2cEeprom,
        familyDefault: true,
        bytes: 32768,
        pins: 8,
        adapterPackage: "SOIC8",
        dipEquivalent: "AT24C256",
        noErase: true,
    },
    {
        name: "DS35M1GA(x1+ISP)@SOP16",
        manufacturer: "DOSILICON",
        category: "nand",
        unavailableReason: reasons.nand,
        bytes: 138412032,
        pins: 16,
        adapterPackage: "SOP16",
    },
    {
        name: "ATMEGA328P@DIP28",
        manufacturer: "Microchip",
        category: "mcu",
        familyDefault: true,
        bytes: 32768,
        pins: 28,
        expectedId: 0x1e950f,
        eepromBytes: 1024,
        configuration: atmegaConfiguration,
        icsp: demoAvr,
    },
    {
        name: "ATF750C@DIP24",
        manufacturer: "Microchip",
        category: "pld",
        unavailableReason: reasons.pld,
        bytes: 14504,
        pins: 24,
    },
    // The demo socket's 7400 and the catalog parts listed with it.
    ...["7400", "7437", "74132", "7424"].map((name) => ({
        name,
        manufacturer: "Logic Ic",
        category: "logic" as const,
        logic: true,
        bytes: 0,
        pins: 14,
    })),
];

function demoSupport(part: DemoPart): SupportSummary {
    if (part.unavailableReason) return { reason: part.unavailableReason };
    if (part.familyDefault || part.logic) return { reason: null };
    return partSupport(demoModel, part.name, "read");
}

// Demo support mirrors the backend: exact parts from the same rules, and the
// T48 memory family default for the rest.
export const demoEntries: CatalogEntry[] = parts.map((part) => ({
    name: part.name,
    manufacturer: part.manufacturer,
    category: part.category,
    support: demoSupport(part),
}));

export const unavailable = {
    available: false,
    reason: reasons.unsupported,
};

const enabled: ActionAvailability = { available: true, reason: "" };

function directPlacement(pins: number) {
    return {
        socketPins: 40,
        chipPinToSocket: Array.from({ length: pins }, (_, index) =>
            index < pins / 2 ? index + 1 : index + 1 + 40 - pins,
        ),
    };
}

/** The adapter guidance the backend gives these demo packages. */
function demoAdapter(
    catalog: string,
    pins: number,
    dipName: string | undefined,
    supported: boolean,
): AdapterGuide {
    const name = catalog.replace(/\d+$/, "");
    return {
        package: {
            catalog,
            family: "smallOutline",
            name,
            pins,
            widthMil: null,
            note: null,
        },
        adapterCode: 0,
        dipEquivalent: dipName
            ? {
                  name: dipName,
                  pins,
                  placement: supported ? directPlacement(pins) : null,
              }
            : null,
    };
}

/**
 * Over ICSP no contact check runs, and a write needs the chip ID check, as
 * the backend's rules have it.
 */
function icspCapabilities(
    socket: ChipCapabilities,
    hasId: boolean,
): ChipCapabilities {
    const noId = {
        available: false,
        reason: "No chip ID: writes over ICSP unavailable.",
    };
    return {
        ...socket,
        checkContacts: {
            available: false,
            reason: "No contact check for this chip.",
        },
        ...(hasId ? {} : { program: noId, erase: noId, writeConfig: noId }),
    };
}

export function demoChip({
    name,
    manufacturer,
    support,
}: CatalogEntry): ChipDetail {
    const part = parts.find((candidate) => candidate.name === name);
    const pins = part?.pins ?? 0;
    const supported = support.reason === null;
    const blocked = (reason: string) => ({ available: false, reason });
    const logic = part?.logic === true;
    const read =
        supported && !logic
            ? enabled
            : blocked(
                  logic && supported
                      ? reasons.unsupported
                      : (support.reason ?? unavailable.reason),
              );
    const write =
        !supported || logic
            ? read
            : part?.noWrite
              ? blocked(part.noWrite)
              : enabled;
    const adapterPackage = part?.adapterPackage ?? null;
    const configuration = supported ? (part?.configuration ?? null) : null;
    const noConfiguration = supported
        ? "No configuration words."
        : (support.reason ?? unavailable.reason);
    const capabilities: ChipCapabilities = {
        read,
        readId:
            supported && !logic && part?.expectedId === undefined
                ? blocked(reasons.noChipId)
                : read,
        blankCheck: read,
        program: write,
        erase:
            part?.noErase && write.available ? blocked(reasons.noErase) : write,
        verify: read,
        checkContacts: read,
        logicTest:
            logic && supported
                ? enabled
                : blocked(support.reason ?? reasons.unsupported),
        readConfig: configuration ? enabled : blocked(noConfiguration),
        writeConfig: configuration ? enabled : blocked(noConfiguration),
    };
    return {
        name,
        manufacturer,
        programmerModel: demoModel,
        support,
        codeMemoryBytes: part?.bytes ?? 0,
        dataMemoryBytes: supported ? (part?.eepromBytes ?? null) : null,
        blankValue: 0xff,
        fuseCount: null,
        standardFuseCount: null,
        omittedSignature: null,
        additionalRegions: [],
        pinCount: pins,
        adapterCode: 0,
        adapterPackage,
        adapter: adapterPackage
            ? demoAdapter(adapterPackage, pins, part?.dipEquivalent, supported)
            : null,
        expectedId: part?.expectedId ?? null,
        clearsWriteProtection: part?.clearsWriteProtection ?? false,
        erasesWholeChip: supported && part?.eepromBytes !== undefined,
        placement: supported && !adapterPackage ? directPlacement(pins) : null,
        icsp: part?.icsp ?? null,
        capabilities,
        icspCapabilities: part?.icsp
            ? icspCapabilities(capabilities, part.expectedId !== undefined)
            : null,
        configuration,
        logic: logic
            ? {
                  vectorCount: demoVectors.length,
                  vectors: demoVectors,
                  supply: "5",
                  supplyPins: [14],
                  groundPins: [7],
              }
            : null,
    };
}

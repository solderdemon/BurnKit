export interface ProgrammerStatus {
    model: string;
    firmware: string;
    supported: boolean;
    socketPins: number;
}

export type JobOperation =
    | "readId"
    | "read"
    | "blankCheck"
    | "verify"
    | "program"
    | "erase"
    | "checkContacts"
    | "logicTest"
    | "readConfig"
    | "writeConfig";
export type ConnectionMethod = "zif" | "icsp";
export type JobPhase =
    | "preflight"
    | "contacts"
    | "chipId"
    | "erase"
    | "transfer"
    | "verification"
    | "cleanup";

/** Code memory, an MCU's EEPROM, or a PLD's fuse map. */
export type MemoryRegion = "code" | "data" | "fuses";

export interface JobRequest {
    operation: JobOperation;
    chipName: string;
    connection: ConnectionMethod;
    /** Over ICSP, power the target from the programmer's VCC. */
    icspPower?: boolean;
    region: MemoryRegion;
    image: BufferReference | null;
    confirmed: boolean;
    /** Set for a stable read: the number of passes that must agree. */
    passes?: number;
    /** The steps of a Program job; all of them when not set. */
    program?: ProgramOptions;
    /** The values of a Write Config job. */
    config?: ConfigWrite;
    /** The serial number a Program job writes into its image. */
    serial?: SerialPatch;
}

/** Binary in `width` bytes, or decimal ASCII or BCD in `width` digits. */
export type SerialFormat = "bin" | "ascii" | "bcd";
export type SerialChecksum = "none" | "xor" | "crc8";

export interface SerialPatch {
    value: number;
    /** The offset in the region's image. */
    address: number;
    width: number;
    format: SerialFormat;
    littleEndian: boolean;
    checksum: SerialChecksum;
}

export type ConfigSection = "fuse" | "userId" | "lock";
/** Why changing a configuration word can leave the chip unprogrammable. */
export type ConfigRisk = "lockBits" | "programmingAccess" | "clockSource";

/** A configuration word of an MCU, by its catalog name. */
export interface ConfigField {
    name: string;
    section: ConfigSection;
    /** The bits of the word the chip uses. */
    mask: number;
    default: number | null;
    /** Hex digits: 2 for a byte, 4 for a PIC word. */
    digits: number;
    /** The worst risk of the word; for named bits, that of its bits. */
    risk: ConfigRisk | null;
    /** The named bits of the word, bit 7 first; empty where unknown. */
    bits: ConfigBit[];
}

/** A named field of a configuration word: one bit or several (CKSEL). */
export interface ConfigBit {
    name: string;
    mask: number;
    risk: ConfigRisk | null;
}

export interface ConfigValue {
    name: string;
    value: number;
}

export interface ConfigWrite {
    /** The values the user saw; the chip must still hold them. */
    observed: ConfigValue[];
    /** The words to change. */
    proposed: ConfigValue[];
    accessRiskConfirmed: boolean;
}

/** The words the chip returned; after a write, what was written and what did not take. */
export interface ConfigReport {
    values: ConfigValue[];
    written: string[];
    unset: { name: string; expected: number; actual: number }[];
}

/** The steps around the write of a Program job, in the order they run. */
export interface ProgramOptions {
    checkContacts: boolean;
    checkId: boolean;
    erase: boolean;
    blankCheck: boolean;
    /** Do not write blocks that only hold the blank value. */
    skipBlank: boolean;
    verify: boolean;
}

export interface JobProgress {
    jobId: string;
    phase: JobPhase;
    bytesDone: number | null;
    bytesTotal: number | null;
    /** The one-based pass of a stable read, and the pass count. */
    pass?: number;
    passCount?: number;
}

/** Where the passes of a stable read disagreed with pass 1. */
export interface UnstableReport {
    passes: number;
    differingPasses: number[];
    differingBytes: number;
    runCount: number;
    /** The first runs only; runCount covers all of them. */
    runs: { start: number; length: number }[];
    lastAddress: number | null;
}

/** What a pin contact check measured. "notAvailable" is never a pass. */
export type ContactOutcome =
    | "contact"
    | "noContact"
    | "emptySocket"
    | "notAvailable";

export interface ContactReport {
    outcome: ContactOutcome;
    /** Chip pins without contact, ascending. */
    badPins: number[];
    /** The ZIF socket positions of badPins, in the same order. */
    badSocketPins: number[];
    /** The chip pins the check measured. */
    testedPins: number[];
}

/** The output level a logic test vector expects on a pin. */
export type LogicExpected = "low" | "high" | "highZ";
/**
 * What a pin read with the pull-ups and with the pull-downs: low or high in
 * both, "floating" (high, then low: nothing drives it), or "inverted".
 */
export type LogicObserved = "low" | "high" | "floating" | "inverted";

export interface LogicPinMismatch {
    pin: number;
    socketPin: number | null;
    expected: LogicExpected;
    observed: LogicObserved;
}

export interface LogicFailingVector {
    /** Zero-based, in catalog order. */
    vector: number;
    /** The vector in catalog notation, pin 1 first. */
    pattern: string;
    pins: LogicPinMismatch[];
}

export interface LogicReport {
    passed: boolean;
    pinCount: number;
    vectorCount: number;
    mismatchCount: number;
    failingVectors: LogicFailingVector[];
    failingPins: number[];
    checkedPins: number[];
}

export interface AutoFindReport {
    pinCount: number;
    /** The supply every candidate ran at; null for catalog voltages. */
    supply: string | null;
    candidates: number;
    tested: number;
    cancelled: boolean;
    matches: ChipIdentity[];
    errors: { name: string; message: string }[];
}

export interface AutoFindRequest {
    pinCount: number;
    supply: string | null;
    confirmed: boolean;
}

export interface AutoFindOptions {
    reason: string | null;
    pinCounts: {
        pins: number;
        candidates: number;
        catalogSupplies: string[];
        powerLayouts: {
            supplyPins: number[];
            groundPins: number[];
            candidates: number;
        }[];
    }[];
    /** The library's logic voltage table. */
    supplies: string[];
}

export interface SpiDetectRequest {
    pins: number;
    confirmed: boolean;
}

export interface SpiDetectReport {
    pins: number;
    /** Manufacturer byte, then the two device bytes. */
    jedecId: number;
    /** False when the ID reads all zeros or all ones: no chip answered. */
    responded: boolean;
    matches: ChipIdentity[];
}

export interface SpiDetectOptions {
    reason: string | null;
    pinCounts: number[];
    /** Where an 8-pin chip, or its SOIC-8 adapter, sits. */
    placement: ZifPlacement;
}

/** A programmer self-test group, in the order the test runs them. */
export type SelfTestGroup = "vpp" | "vcc" | "gnd" | "logic0" | "logic1";

/** A pin driver: ZIF pins 1-40 or ICSP connector pins J1-J16. */
export interface DriverPin {
    driver: number;
    zif: number | null;
    icsp: number | null;
}

export interface SelfTestGroupReport {
    group: SelfTestGroup;
    tested: number;
    failures: {
        pin: DriverPin;
        /** The driver did not read back the level it was switched to. */
        wrongLevel: boolean;
        /** Other drivers that read that level too: possible shorts. */
        followers: DriverPin[];
    }[];
}

export interface SelfTestReport {
    passed: boolean;
    /** Every group and both protection checks ran. */
    completed: boolean;
    groups: SelfTestGroupReport[];
    overcurrentTrip: { group: SelfTestGroup; pin: DriverPin } | null;
    vppProtection: boolean | null;
    vccProtection: boolean | null;
    errorCount: number;
    failingZifPins: number[];
    failingIcspPins: number[];
}

export type JobResult =
    | { kind: "readComplete"; buffer: BufferMetadata }
    | { kind: "chipId"; expected: number; observed: number; matches: boolean }
    | {
          kind: "blankCheck";
          blankValue: number;
          firstNonBlankAddress: number | null;
      }
    | ({ kind: "pinContact" } & ContactReport)
    | { kind: "success"; message: string }
    | ({ kind: "unstableRead" } & UnstableReport)
    | ({ kind: "logicTest" } & LogicReport)
    | ({ kind: "logicAutoFind" } & AutoFindReport)
    | ({ kind: "spiDetect" } & SpiDetectReport)
    | ({ kind: "selfTest" } & SelfTestReport)
    | ({ kind: "configuration" } & ConfigReport)
    | {
          kind: "verificationMismatch";
          address: number | null;
          expected: number | null;
          actual: number | null;
      }
    | {
          kind: "operationError";
          message: string;
          targetMayHaveChanged: boolean;
          requiresReconnect: boolean;
          checkPlacement: boolean;
      };

export type JobStatus =
    | { state: "running"; progress: JobProgress }
    | { state: "finished"; result: JobResult };

export type JobRejection =
    | { reason: "busy" }
    | { reason: "invalidRequest"; message: string }
    | { reason: "unavailable"; message: string };

export interface ChipIdentity {
    name: string;
    manufacturer: string;
}

export type ChipCategory =
    | "parallelRom"
    | "serialEeprom"
    | "spi"
    | "norFlash"
    | "nand"
    | "mcu"
    | "pld"
    | "sram"
    | "logic"
    | "other";

export interface SupportSummary {
    /** Why no operation can run on this entry; null where one can. */
    reason: string | null;
}

export interface CatalogEntry extends ChipIdentity {
    category: ChipCategory;
    support: SupportSummary;
}

export interface ActionAvailability {
    available: boolean;
    reason: string;
}

export interface ZifPlacement {
    socketPins: number;
    chipPinToSocket: number[];
    /** The lever is at the top of the socket (T56, T76), not the bottom. */
    leverTop?: boolean;
}

export type PackageFamily =
    | "dip"
    | "smallOutline"
    | "tsop"
    | "plcc"
    | "leadless"
    | "qfp"
    | "bga"
    | "inSystem"
    | "unknown";

/** What the catalog name says about a package. */
export interface PackageInfo {
    /** The suffix as the catalog writes it; empty without one. */
    catalog: string;
    family: PackageFamily;
    /** The family as the catalog spells it, when known. */
    name: string | null;
    pins: number | null;
    widthMil: number | null;
    note: string | null;
}

export interface AdapterGuide {
    package: PackageInfo;
    /** The catalog's adapter code; its meaning is not documented. */
    adapterCode: number;
    /**
     * The DIP version of the part that the socket drives identically, and
     * where the adapter's DIP side sits; placement is null where the chip
     * has no enabled operation.
     */
    dipEquivalent: {
        name: string;
        pins: number;
        placement: ZifPlacement | null;
    } | null;
}

export interface IcspGuide {
    /** The wiring class, in the library's English wording. */
    title: string;
    /** The catalog entry is programmed in circuit only. */
    inCircuitOnly: boolean;
    /** The connections, by header pin. */
    wires: IcspConnection[];
    notes: string[];
}

export interface IcspConnection {
    headerPin: number;
    signal: string;
    /** The chip pin, for a fixed 8-pin pinout in an 8-pin package. */
    chipPin: number | null;
    /** The chip side: a pin name, or a signal and port on an MCU. */
    chipSignal: string;
}

export type AdditionalRegion =
    | "dataMemory"
    | "dataMemory2"
    | "configuration"
    | "lockBits";

export interface ChipDetail extends ChipIdentity {
    programmerModel: string;
    codeMemoryBytes: number;
    /** The EEPROM of an MCU that can be read. */
    dataMemoryBytes: number | null;
    /** The value of an erased byte. */
    blankValue: number;
    fuseCount: number | null;
    standardFuseCount: number | null;
    omittedSignature: { fullFuseCount: number; profile: string } | null;
    additionalRegions: AdditionalRegion[];
    pinCount: number;
    adapterCode: number;
    /** The catalog package of a chip that needs an adapter. */
    adapterPackage: string | null;
    /** The package and adapter guidance of a chip that needs an adapter. */
    adapter: AdapterGuide | null;
    expectedId: number | null;
    /** Program and Erase clear the chip's write protection first. */
    clearsWriteProtection: boolean;
    /** Erase clears the whole MCU: code, EEPROM, and lock bits. */
    erasesWholeChip: boolean;
    placement: ZifPlacement | null;
    /** Over ICSP, where the chip has ICSP wiring on this model. */
    icspCapabilities: ChipCapabilities | null;
    /** The ICSP wiring on this model, where the chip can be programmed in circuit. */
    icsp: IcspGuide | null;
    support: SupportSummary;
    /** In the socket, or over ICSP for an in-circuit-only entry. */
    capabilities: ChipCapabilities;
    /** The test vectors and power pins of a logic IC. */
    logic: LogicDetail | null;
    /** The configuration words of an MCU that can be read. */
    configuration: ConfigField[] | null;
}

export interface ChipCapabilities {
    read: ActionAvailability;
    readId: ActionAvailability;
    blankCheck: ActionAvailability;
    program: ActionAvailability;
    erase: ActionAvailability;
    verify: ActionAvailability;
    checkContacts: ActionAvailability;
    logicTest: ActionAvailability;
    readConfig: ActionAvailability;
    writeConfig: ActionAvailability;
}

export interface LogicDetail {
    vectorCount: number;
    /** Each vector in catalog notation, pin 1 first. */
    vectors: string[];
    supply: string | null;
    supplyPins: number[];
    groundPins: number[];
}

export interface BufferReference {
    id: string;
    revision: number;
}

export type ImageFormat = "bin" | "intelHex" | "sRecord" | "jedec";

export interface AddressRange {
    start: number;
    end: number;
}

/** Address facts for an image read from Intel HEX or S-Record. */
export interface ImageLayout {
    lowestAddress: number;
    highestAddress: number;
    /** The file address that maps to buffer offset 0. */
    baseAddress: number;
    dataBytes: number;
    rangeCount: number;
    /** The first ranges only; rangeCount covers all of them. */
    ranges: AddressRange[];
    gapCount: number;
    gapBytes: number;
    leadingFill: number;
    fill: number;
    startAddress: number | null;
    endRecord: boolean;
    duplicateBytes: number;
}

export interface BufferMetadata extends BufferReference {
    id: "image" | "dump";
    source: string;
    size: number;
    crc32: string;
    chipName: string | null;
    region: MemoryRegion;
    /** The file format the image was read from; null for a chip dump. */
    format: ImageFormat | null;
    layout: ImageLayout | null;
    /** For a dump from a stable read, the number of passes that agreed. */
    stablePasses?: number;
}

export interface ImportPreview {
    token: number;
    source: string;
    format: ImageFormat;
    layout: ImageLayout;
}

export type OpenOutcome =
    | { kind: "loaded"; buffer: BufferMetadata }
    | { kind: "preview"; preview: ImportPreview };

export interface BufferList {
    image: BufferMetadata | null;
    dump: BufferMetadata | null;
}

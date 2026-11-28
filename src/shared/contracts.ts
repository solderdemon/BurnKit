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
    | "erase";
export type ConnectionMethod = "zif" | "icsp";
export type JobPhase =
    | "preflight"
    | "erase"
    | "transfer"
    | "verification"
    | "cleanup";

export interface JobRequest {
    operation: JobOperation;
    chipName: string;
    connection: ConnectionMethod;
    region: string;
    image: BufferReference | null;
    confirmed: boolean;
}

export interface JobProgress {
    jobId: string;
    phase: JobPhase;
    bytesDone: number | null;
    bytesTotal: number | null;
}

export type JobResult =
    | { kind: "readComplete"; buffer: BufferMetadata }
    | { kind: "chipId"; expected: number; observed: number; matches: boolean }
    | {
          kind: "blankCheck";
          blankValue: number;
          firstNonBlankAddress: number | null;
      }
    | { kind: "pinContact"; badPins: number[] }
    | { kind: "success"; message: string }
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

export type SupportTier = "verified" | "experimental" | "unavailable";

// The hardware record behind a Verified tier.
export interface SupportEvidence {
    firmware: string;
    part: string;
    package: string;
    adapter: string;
    date: string;
    record: string;
}

export interface SupportSummary {
    tier: SupportTier;
    evidence: SupportEvidence | null;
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
}

export type AdditionalRegion =
    | "dataMemory"
    | "dataMemory2"
    | "configuration"
    | "lockBits";

export interface ChipDetail extends ChipIdentity {
    programmerModel: string;
    codeMemoryBytes: number;
    fuseCount: number | null;
    standardFuseCount: number | null;
    omittedSignature: { fullFuseCount: number; profile: string } | null;
    additionalRegions: AdditionalRegion[];
    pinCount: number;
    adapterCode: number;
    expectedId: number | null;
    placement: ZifPlacement | null;
    support: SupportSummary;
    capabilities: {
        read: ActionAvailability;
        readId: ActionAvailability;
        blankCheck: ActionAvailability;
        program: ActionAvailability;
        erase: ActionAvailability;
        verify: ActionAvailability;
    };
}

export interface BufferReference {
    id: string;
    revision: number;
}

export interface BufferMetadata extends BufferReference {
    id: "image" | "dump";
    source: string;
    size: number;
    crc32: string;
    chipName: string | null;
    region: string;
}

export interface BufferList {
    image: BufferMetadata | null;
    dump: BufferMetadata | null;
}

export interface ProgrammerStatus {
    model: string;
    firmware: string;
    supported: boolean;
}

export interface CatalogEntry {
    name: string;
    manufacturer: string;
}

export interface ActionAvailability {
    available: boolean;
    reason: string;
}

export interface ChipDetail extends CatalogEntry {
    codeMemoryBytes: number;
    pinCount: number;
    adapterCode: number;
    expectedId: number | null;
    capabilities: {
        read: ActionAvailability;
        program: ActionAvailability;
        erase: ActionAvailability;
        verify: ActionAvailability;
    };
}

export interface SramReport {
    firmware: string;
    bytes: number;
    patterns: Array<{
        name: string;
        mismatch: { address: number; expected: number; actual: number } | null;
    }>;
}

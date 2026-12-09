import type {
    JobOperation,
    JobProgress,
    MemoryRegion,
} from "../../shared/contracts";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** The activity line before a job reports its first phase. */
export function preflightDetail(operation: JobOperation, t: Translate) {
    return t(
        operation === "checkContacts"
            ? "operations.checkingPinContacts"
            : "operations.checkingProgrammerAndChip",
    );
}

/** The activity line for a job's current phase on `region`. */
export function phaseDetail(
    operation: JobOperation,
    { phase, bytesTotal, pass, passCount }: JobProgress,
    t: Translate,
    region: MemoryRegion = "code",
) {
    const eeprom = region === "data";
    switch (phase) {
        case "preflight":
            return preflightDetail(operation, t);
        case "contacts":
            return t("operations.checkingPinContacts");
        case "chipId":
            return t("operations.checkingChipId");
        case "erase":
            return t("operations.erasingCodeMemory");
        case "transfer":
            if (operation === "program")
                return t(
                    eeprom
                        ? "operations.writingEeprom"
                        : "operations.writingCodeMemory",
                );
            if (operation === "blankCheck")
                return t("operations.checkingForProgrammedBytes");
            if (operation === "logicTest") return t("logic.applyingVectors");
            if (operation === "readConfig" || operation === "writeConfig")
                return t("config.readingConfiguration");
            return pass && passCount
                ? t("operations.readingPass", { pass, count: passCount })
                : t(
                      eeprom
                          ? "operations.readingEeprom"
                          : "operations.readingCodeMemory",
                  );
        case "verification":
            if (operation === "writeConfig") return t("config.readingBack");
            // Without a byte count, verification is the blank check after an erase.
            return bytesTotal === null
                ? t("operations.checkingErasedCodeMemory")
                : t(
                      eeprom
                          ? "operations.verifyingEeprom"
                          : "operations.verifyingBuffer",
                  );
        case "cleanup":
            return t("operations.endingProgrammerTransaction");
    }
}

import type { JobOperation, JobProgress } from "../../shared/contracts";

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

/** The activity line for a job's current phase. */
export function phaseDetail(
    operation: JobOperation,
    { phase, bytesTotal, pass, passCount }: JobProgress,
    t: Translate,
) {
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
                return t("operations.writingCodeMemory");
            if (operation === "blankCheck")
                return t("operations.checkingForProgrammedBytes");
            if (operation === "logicTest") return t("logic.applyingVectors");
            return pass && passCount
                ? t("operations.readingPass", { pass, count: passCount })
                : t("operations.readingCodeMemory");
        case "verification":
            // Without a byte count, verification is the blank check after an erase.
            return bytesTotal === null
                ? t("operations.checkingErasedCodeMemory")
                : t("operations.verifyingBuffer");
        case "cleanup":
            return t("operations.endingProgrammerTransaction");
    }
}

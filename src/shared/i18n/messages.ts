type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

type Pattern = {
    expression: RegExp;
    key: string;
    fields: string[];
    /** Fields that hold another message to translate. */
    nested?: string[];
};

const address = "(0x[0-9A-F]+)";

// The hardware library currently returns formatted messages. Keep this adapter at
// the boundary so localized UI code does not depend on English error wording.
const patterns: Pattern[] = [
    {
        expression: /^Could not read the file as (Intel HEX|S-Record)\. (.+)$/,
        key: "errors.imageReadAs",
        fields: ["format", "detail"],
        nested: ["detail"],
    },
    {
        expression: /^Line (\d+): (.+)$/,
        key: "errors.imageLine",
        fields: ["line", "detail"],
        nested: ["detail"],
    },
    {
        expression: new RegExp(
            `^The record checksum is ${address}, but its content requires ${address}\\.$`,
        ),
        key: "errors.recordChecksum",
        fields: ["actual", "expected"],
    },
    {
        expression: /^Unsupported record type (\S+)\.$/,
        key: "errors.recordType",
        fields: ["type"],
    },
    {
        expression: new RegExp(
            `^Data at ${address} conflicts with an earlier record \\(${address} here, ${address} before\\)\\.$`,
        ),
        key: "errors.recordConflict",
        fields: ["address", "actual", "expected"],
    },
    {
        expression: new RegExp(
            `^The data spans more than 128 MiB from the lowest address ${address}\\.$`,
        ),
        key: "errors.recordSpan",
        fields: ["address"],
    },
    {
        expression: new RegExp(
            `^The address ${address} is beyond the 32-bit address space\\.$`,
        ),
        key: "errors.recordBeyond32Bit",
        fields: ["address"],
    },
    {
        expression:
            /^The record count is (\d+), but the file has (\d+) data records\.$/,
        key: "errors.recordCount",
        fields: ["expected", "actual"],
    },
    {
        expression: new RegExp(
            `^Data at ${address} is below the base address ${address}\\.$`,
        ),
        key: "errors.importBelowBase",
        fields: ["lowest", "base"],
    },
    {
        expression: new RegExp(
            `^With base address ${address}, the image would be (\\d+) bytes\\. The limit is 128 MiB\\.$`,
        ),
        key: "errors.importTooLarge",
        fields: ["base", "size"],
    },
    {
        expression: /^Expected a T48\. Found (.+)\.$/,
        key: "errors.expectedT48",
        fields: ["model"],
    },
    {
        expression: /^Expected a T48; found (.+)\.$/,
        key: "errors.expectedT48Sram",
        fields: ["model"],
    },
    {
        expression: /^Unexpected settings for the (.+) SRAM profile\.$/,
        key: "errors.sramProfile",
        fields: ["part"],
    },
    {
        expression:
            /^Buffer has (\d+) bytes\. The selected chip requires (\d+) bytes for this region\.$/,
        key: "errors.bufferSize",
        fields: ["actual", "expected"],
    },
    {
        expression:
            /^The image has (\d+) bytes\. The selected chip holds (\d+) bytes for this region\.$/,
        key: "errors.imageSize",
        fields: ["actual", "expected"],
    },
    {
        expression:
            /^The JEDEC map contains (\d+) fuses\. (.+) requires (\d+)\.$/,
        key: "errors.pldFuseCount",
        fields: ["actual", "chip", "expected"],
    },
    {
        expression: /^Overcurrent detected at address (\S+)$/,
        key: "errors.overcurrent",
        fields: ["address"],
    },
    {
        expression: /^Write failed at (\S+) \(programmer status (\S+)\)$/,
        key: "errors.writeFailed",
        fields: ["address", "status"],
    },
    {
        expression: /^Verify failed at (\S+): expected (\S+), got (\S+)$/,
        key: "errors.verifyFailed",
        fields: ["address", "expected", "actual"],
    },
    {
        expression: /^Chip is not blank at (\S+)$/,
        key: "errors.notBlank",
        fields: ["address"],
    },
    {
        expression: /^Response too short: expected (\d+) bytes, got (\d+)$/,
        key: "errors.responseTooShort",
        fields: ["expected", "actual"],
    },
    {
        expression:
            /^Programmer firmware too old: got (\S+), minimum required (\S+)$/,
        key: "errors.firmwareOld",
        fields: ["actual", "expected"],
    },
    {
        expression:
            /^Chip ID mismatch: expected (\S+) \(from database\), got (\S+) \(from chip\)$/,
        key: "errors.chipIdMismatch",
        fields: ["expected", "actual"],
    },
    {
        expression: /^Programmed and verified all (\d+) fuses\.$/,
        key: "operations.programmedFuses",
        fields: ["count"],
    },
    {
        expression: /^Programmed all (\d+) bytes\. Not verified\.$/,
        key: "operations.writtenBytes",
        fields: ["count"],
    },
    {
        expression: /^Programmed all (\d+) fuses\. Not verified\.$/,
        key: "operations.writtenFuses",
        fields: ["count"],
    },
    {
        expression: /^Verified all (\d+) fuses\.$/,
        key: "operations.verifiedFuses",
        fields: ["count"],
    },
    // Projects.
    {
        expression:
            /^The (\S+) image in the project does not match its checksum\.$/,
        key: "project.checksum",
        fields: ["region"],
    },
    {
        expression:
            /^The (\S+) catalog has no (.+), the chip of this project\.$/,
        key: "project.noChip",
        fields: ["model", "chip"],
    },
    {
        expression:
            /^The project holds a (\S+) image, which (.+) does not have\.$/,
        key: "project.extraRegion",
        fields: ["region", "chip"],
    },
    {
        expression: /^Could not save the project\. (.+)$/,
        key: "project.couldNotSave",
        fields: ["detail"],
    },
    {
        expression: /^Could not open the project\. (.+)$/,
        key: "project.couldNotOpen",
        fields: ["detail"],
    },
    // Operation history details.
    {
        expression: /^(\d+) bytes, CRC-32 ([0-9A-F]+)$/,
        key: "history.readBytes",
        fields: ["bytes", "crc"],
    },
    {
        expression: /^ID (0x[0-9A-F]+)$/,
        key: "history.chipId",
        fields: ["id"],
    },
    {
        expression: /^ID (0x[0-9A-F]+), expected (0x[0-9A-F]+)$/,
        key: "history.chipIdMismatch",
        fields: ["actual", "expected"],
    },
    {
        expression: /^Not blank at (0x[0-9A-F]+)$/,
        key: "history.notBlankAt",
        fields: ["address"],
    },
    {
        expression: /^Contact on (\d+) pins$/,
        key: "history.contactOn",
        fields: ["count"],
    },
    {
        expression: /^No contact on pins (.+)$/,
        key: "history.noContactOn",
        fields: ["pins"],
    },
    {
        expression: /^(\d+) bytes differ across (\d+) passes$/,
        key: "history.unstable",
        fields: ["bytes", "passes"],
    },
    {
        expression: /^(\d+) vectors$/,
        key: "history.vectors",
        fields: ["count"],
    },
    {
        expression: /^(\d+) of (\d+) vectors failed, pins (.*)$/,
        key: "history.vectorsFailed",
        fields: ["failed", "count", "pins"],
    },
    {
        expression: /^No match, (\d+) of (\d+) tested$/,
        key: "history.noMatch",
        fields: ["tested", "count"],
    },
    {
        expression:
            /^Mismatch at (0x[0-9A-F]+): expected ([0-9A-F]+), read ([0-9A-F]+)$/,
        key: "history.mismatchAt",
        fields: ["address", "expected", "actual"],
    },
    {
        expression: /^Did not take: (.+)$/,
        key: "history.didNotTake",
        fields: ["words"],
    },
    {
        expression: /^(\d+) errors$/,
        key: "history.errors",
        fields: ["count"],
    },
    {
        expression: /^Stopped, (\d+) errors$/,
        key: "history.stoppedErrors",
        fields: ["count"],
    },
    {
        expression: /^Failed: (.+)$/,
        key: "history.sramFailed",
        fields: ["tests"],
    },
];

const prefixes: Array<[string, string]> = [
    ["Could not load the SRAM test profiles: ", "errors.sramProfilesLoad"],
    ["SRAM worker failed: ", "errors.sramWorkerFailed"],
    ["USB error: ", "errors.usbError"],
    ["IO error: ", "errors.ioError"],
    ["Protocol error: ", "errors.protocolError"],
    ["XML database parse error: ", "errors.xmlError"],
    ["File format error: ", "errors.fileFormatError"],
    ["Algorithm decompression error: ", "errors.algorithmError"],
    ["Download error: ", "errors.downloadError"],
];

export function translateMessage(
    message: string,
    translate: Translate,
): string | null {
    const cleanup =
        /^Could not finish the programmer transaction: (.+)\. Reconnect the programmer before retrying\.$/.exec(
            message,
        );
    if (cleanup)
        return translate("errors.transactionCleanup", {
            detail:
                translateMessage(cleanup[1], translate) ??
                translate(cleanup[1]),
        });
    const reconnect =
        /^(.+) Disconnect and reconnect the programmer, then check the connection before retrying\.$/.exec(
            message,
        );
    if (reconnect)
        return translate("errors.reconnectAfterError", {
            detail:
                translateMessage(reconnect[1], translate) ??
                translate(reconnect[1]),
        });
    for (const { expression, key, fields, nested = [] } of patterns) {
        const match = expression.exec(message);
        if (match) {
            return translate(
                key,
                Object.fromEntries(
                    fields.map((field, index) => {
                        const value = match[index + 1];
                        return [
                            field,
                            nested.includes(field)
                                ? (translateMessage(value, translate) ??
                                  translate(value))
                                : value,
                        ];
                    }),
                ),
            );
        }
    }
    for (const [prefix, key] of prefixes) {
        if (message.startsWith(prefix)) {
            const detail = message.slice(prefix.length);
            return translate(key, {
                detail:
                    translateMessage(detail, translate) ?? translate(detail),
            });
        }
    }
    return null;
}

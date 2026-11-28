type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

type Pattern = { expression: RegExp; key: string; fields: string[] };

// The hardware library currently returns formatted messages. Keep this adapter at
// the boundary so localized UI code does not depend on English error wording.
const patterns: Pattern[] = [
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
        expression: /^Verified all (\d+) fuses\.$/,
        key: "operations.verifiedFuses",
        fields: ["count"],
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
    for (const { expression, key, fields } of patterns) {
        const match = expression.exec(message);
        if (match) {
            return translate(
                key,
                Object.fromEntries(
                    fields.map((field, index) => [field, match[index + 1]]),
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

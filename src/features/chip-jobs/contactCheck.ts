import type { ContactReport, ZifPlacement } from "../../shared/contracts";
import type { DemoResponse } from "./chipJobs";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** How a pin contact result is reported in the activity panel. */
export interface ContactSummary {
    detail: string;
    state: "success" | "error";
    /** Set when the placement dialog should open with this issue. */
    placement?: { message: string; hint: string; badPins: number[] };
}

export function contactSummary(
    report: ContactReport,
    t: Translate,
): ContactSummary {
    switch (report.outcome) {
        case "contact":
            return {
                detail: t("operations.contactsPass", {
                    count: report.testedPins.length,
                }),
                state: "success",
            };
        case "notAvailable":
            return {
                detail: t("operations.contactsNotAvailable"),
                state: "error",
            };
        case "emptySocket": {
            const message = t("operations.emptySocket");
            const hint = t("operations.emptySocketHint");
            return {
                detail: `${message} ${hint}`,
                state: "error",
                // Every pin is open, so marking them all would say nothing.
                placement: { message, hint, badPins: [] },
            };
        }
        case "noContact": {
            const message = t("operations.noContact", {
                count: report.badPins.length,
                pins: report.badPins.join(", "),
                sockets: report.badSocketPins.join(", "),
            });
            const hint = t("operations.contactHint");
            return {
                detail: `${message} ${hint}`,
                state: "error",
                placement: { message, hint, badPins: report.badPins },
            };
        }
    }
}

/** The SST39SF040 in the demo: every pin is tested except GND (pin 16). */
const demoTestedPins = Array.from(
    { length: 32 },
    (_, index) => index + 1,
).filter((pin) => pin !== 16);
const demoPlacement: ZifPlacement = {
    socketPins: 40,
    chipPinToSocket: Array.from(
        { length: 32 },
        (_, index) => index + (index < 16 ? 1 : 9),
    ),
};

/**
 * The demo contact check: "badContact" leaves three pins open, "emptySocket"
 * leaves every tested pin open, and anything else passes.
 */
export function demoContactReport(scenario: DemoResponse): ContactReport {
    const badPins =
        scenario === "badContact"
            ? [3, 14, 28]
            : scenario === "emptySocket"
              ? demoTestedPins
              : [];
    return {
        outcome:
            badPins.length === 0
                ? "contact"
                : badPins.length === demoTestedPins.length
                  ? "emptySocket"
                  : "noContact",
        badPins,
        badSocketPins: badPins.map(
            (pin) => demoPlacement.chipPinToSocket[pin - 1],
        ),
        testedPins: demoTestedPins,
    };
}

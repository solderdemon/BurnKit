import type {
    DriverPin,
    JobProgress,
    JobRejection,
    JobResult,
    ProgrammerStatus,
    SelfTestGroup,
    SelfTestReport,
} from "../../shared/contracts";
import { type DemoResponse, runJob } from "../chip-jobs/chipJobs";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** The model whose self-test BurnKit runs, and its tested firmware. */
export const selfTestModel = "T48";
export const testedFirmware = "00.1.39";

export const groupLabels: Record<SelfTestGroup, string> = {
    vpp: "selfTest.groupVpp",
    vcc: "selfTest.groupVcc",
    gnd: "selfTest.groupGnd",
    logic0: "selfTest.groupLogic0",
    logic1: "selfTest.groupLogic1",
};

/** Why the self-test cannot run on this programmer, if it cannot. */
export function unavailableReason(programmer: ProgrammerStatus | null) {
    if (!programmer) return "selfTest.connectFirst";
    if (programmer.model !== selfTestModel) return "selfTest.onlyT48";
    return null;
}

/** "ZIF 5" or "ICSP J6". */
export function pinName(pin: DriverPin, t: Translate) {
    return pin.zif !== null
        ? t("selfTest.zifPin", { pin: pin.zif })
        : t("selfTest.icspPin", { pin: pin.icsp ?? pin.driver });
}

/** The activity line for a finished self-test. */
export function selfTestSummary(report: SelfTestReport, t: Translate) {
    if (report.passed) return t("selfTest.summaryPassed");
    const pins = [
        ...report.failingZifPins.map((pin) => t("selfTest.zifPin", { pin })),
        ...report.failingIcspPins.map((pin) => t("selfTest.icspPin", { pin })),
    ];
    return t("selfTest.summaryFailed", {
        count: report.errorCount,
        pins: pins.join(", ") || "—",
    });
}

function delay(ms: number) {
    return new Promise<void>((resolve) => window.setTimeout(resolve, ms));
}

const zif = (pin: number): DriverPin => ({ driver: pin, zif: pin, icsp: null });

/** What one group found, grouped by pin for display. */
export function groupFindings(group: SelfTestReport["groups"][number]) {
    const wrongLevel = group.failures
        .filter((failure) => failure.wrongLevel)
        .map((failure) => failure.pin);
    const followers = new Map<number, { pin: DriverPin; drivers: number }>();
    for (const failure of group.failures)
        for (const pin of failure.followers) {
            const entry = followers.get(pin.driver) ?? { pin, drivers: 0 };
            entry.drivers += 1;
            followers.set(pin.driver, entry);
        }
    return {
        wrongLevel,
        followers: [...followers.values()].sort(
            (a, b) => a.pin.driver - b.pin.driver,
        ),
    };
}

// The library's GND driver table, for the demo's short to ground.
const gndDrivers = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 25, 27, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 46, 48, 56,
];
// Every I/O driver: all but the unconnected ICSP pins 52, 54, and 56.
const ioDrivers = Array.from({ length: 56 }, (_, index) => index + 1).filter(
    (pin) => ![52, 54, 56].includes(pin),
);
const driverPin = (pin: number): DriverPin =>
    pin > 40 ? { driver: pin, zif: null, icsp: pin - 40 } : zif(pin);

/**
 * The demo self-test: "selfTestFail" has ZIF pin 5 shorted to ground and
 * a dead VPP driver on ZIF pin 9; every other scenario passes.
 */
export function demoSelfTestReport(scenario: DemoResponse): SelfTestReport {
    const failing = scenario === "selfTestFail";
    // Pin 5 reads low whenever another driver sets low: it follows them.
    const followedBy5 = (drivers: number[]) =>
        drivers
            .filter((pin) => pin !== 5)
            .map((pin) => ({
                pin: driverPin(pin),
                wrongLevel: false,
                followers: [zif(5)],
            }));
    const wrong = (pin: number) => [
        { pin: zif(pin), wrongLevel: true, followers: [] },
    ];
    const groups: SelfTestReport["groups"] = [
        { group: "vpp", tested: 17, failures: failing ? wrong(9) : [] },
        { group: "vcc", tested: 34, failures: failing ? wrong(5) : [] },
        {
            group: "gnd",
            tested: gndDrivers.length,
            failures: failing ? followedBy5(gndDrivers) : [],
        },
        {
            group: "logic0",
            tested: ioDrivers.length,
            failures: failing ? followedBy5(ioDrivers) : [],
        },
        {
            group: "logic1",
            tested: ioDrivers.length,
            failures: failing ? wrong(5) : [],
        },
    ];
    return {
        passed: !failing,
        completed: true,
        groups,
        overcurrentTrip: null,
        vppProtection: true,
        vccProtection: true,
        errorCount: groups.reduce(
            (count, group) =>
                count +
                group.failures.reduce(
                    (sum, failure) =>
                        sum +
                        Number(failure.wrongLevel) +
                        failure.followers.length,
                    0,
                ),
            0,
        ),
        failingZifPins: failing ? [5, 9] : [],
        failingIcspPins: [],
    };
}

/** Runs the self-test; the request carries the empty-socket confirmation. */
export async function runSelfTest(
    demo: boolean,
    scenario: DemoResponse,
    socketEmptyConfirmed: boolean,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    if (!demo)
        return runJob(
            "start_self_test",
            { request: { socketEmptyConfirmed } },
            onProgress,
        );
    // The backend refuses an unconfirmed request; so does the demo.
    if (!socketEmptyConfirmed)
        throw {
            reason: "invalidRequest",
            message:
                "Confirm that the ZIF socket and the ICSP connector are empty before starting the self-test.",
        } satisfies JobRejection;
    const jobId = "demo-self-test";
    onProgress({
        jobId,
        phase: "transfer",
        bytesDone: null,
        bytesTotal: null,
    });
    await delay(900);
    if (scenario === "disconnect")
        return {
            kind: "operationError",
            message: "Programmer disconnected during transfer.",
            targetMayHaveChanged: false,
            requiresReconnect: true,
            checkPlacement: false,
        };
    return { kind: "selfTest", ...demoSelfTestReport(scenario) };
}

import { invoke } from "@tauri-apps/api/core";
import type {
    AutoFindOptions,
    AutoFindReport,
    AutoFindRequest,
    JobProgress,
    JobResult,
    LogicExpected,
    LogicObserved,
    LogicReport,
} from "../../shared/contracts";
import { type DemoResponse, runJob } from "../chip-jobs/chipJobs";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** How the socket diagram names the pins that failed a logic test. */
export const failingPinsLabel = "logic.pinsThatFailed";

export const expectedLabels: Record<LogicExpected, string> = {
    low: "logic.levelLow",
    high: "logic.levelHigh",
    highZ: "logic.levelHighZ",
};

export const observedLabels: Record<LogicObserved, string> = {
    low: "logic.levelLow",
    high: "logic.levelHigh",
    floating: "logic.observedFloating",
    inverted: "logic.observedInverted",
};

/** The activity line for a finished logic test. */
export function logicSummary(report: LogicReport, t: Translate) {
    return report.passed
        ? t("logic.summaryPassed", {
              vectors: report.vectorCount,
              pins: report.checkedPins.length,
          })
        : t("logic.summaryFailed", {
              failed: report.failingVectors.length,
              vectors: report.vectorCount,
              pins: report.failingPins.join(", "),
          });
}

/** The activity line for a finished auto-find scan. */
export function autoFindSummary(report: AutoFindReport, t: Translate) {
    const key = report.cancelled
        ? "logic.autoFindCancelledSummary"
        : report.matches.length
          ? "logic.autoFindMatchesSummary"
          : "logic.autoFindNoMatchSummary";
    return t(key, {
        tested: report.tested,
        total: report.candidates,
        count: report.matches.length,
        names: report.matches.map(({ name }) => name).join(", "),
    });
}

// The demo's 7400, with the catalog's vectors.
const demoPatterns = [
    "0 0 H 0 0 H G H 0 0 H 0 0 V",
    "1 0 H 1 0 H G H 1 0 H 1 0 V",
    "0 1 H 0 1 H G H 0 1 H 0 1 V",
    "1 1 L 1 1 L G L 1 1 L 1 1 V",
];

/**
 * The demo logic test: "logicFail" leaves pin 3 stuck high and pin 8 open,
 * and every other scenario passes.
 */
export function demoLogicReport(scenario: DemoResponse): LogicReport {
    const failing = scenario === "logicFail";
    const failingVectors = failing
        ? demoPatterns.map((pattern, vector) => {
              const last = vector === demoPatterns.length - 1;
              return {
                  vector,
                  pattern,
                  pins: [
                      ...(last
                          ? [
                                {
                                    pin: 3,
                                    socketPin: 3,
                                    expected: "low" as const,
                                    observed: "high" as const,
                                },
                            ]
                          : []),
                      {
                          pin: 8,
                          socketPin: 34,
                          expected: last ? ("low" as const) : ("high" as const),
                          observed: "floating" as const,
                      },
                  ],
              };
          })
        : [];
    return {
        passed: !failing,
        pinCount: 14,
        vectorCount: demoPatterns.length,
        mismatchCount: failingVectors.reduce(
            (count, vector) => count + vector.pins.length,
            0,
        ),
        failingVectors,
        failingPins: failing ? [3, 8] : [],
        checkedPins: [3, 6, 8, 11],
    };
}

// The bundled catalog's logic ICs on the T48, as the backend lists them.
const demoOptions: AutoFindOptions = {
    reason: null,
    supplies: ["5", "3.3", "2.5", "1.8"],
    pinCounts: [
        [8, 2, [[[], [], 2]]],
        [
            14,
            110,
            [
                [[14], [7], 105],
                [[5], [10], 3],
                [[4], [11], 1],
                [[3], [12], 1],
            ],
        ],
        [
            16,
            132,
            [
                [[16], [8], 121],
                [[16], [7, 8], 4],
                [[1, 16], [8], 2],
                [[1], [8], 2],
                [[5], [12], 2],
                [[5], [13], 1],
            ],
        ],
        [20, 31, [[[20], [10], 31]]],
        [24, 11, [[[24], [12], 11]]],
        [28, 1, [[[28], [14], 1]]],
        [
            40,
            2,
            [
                [[20], [1], 1],
                [[26], [7], 1],
            ],
        ],
    ].map(([pins, candidates, layouts]) => ({
        pins: pins as number,
        candidates: candidates as number,
        catalogSupplies: ["5"],
        powerLayouts: (layouts as [number[], number[], number][]).map(
            ([supplyPins, groundPins, count]) => ({
                supplyPins,
                groundPins,
                candidates: count,
            }),
        ),
    })),
};

export async function loadAutoFindOptions(demo: boolean) {
    return demo
        ? demoOptions
        : invoke<AutoFindOptions>("logic_auto_find_options");
}

const demoCancelled = new Set<string>();

export async function cancelJob(demo: boolean, id: string) {
    if (demo) demoCancelled.add(id);
    else await invoke("cancel_job", { id });
}

/** Runs auto-find; `onStarted` receives the job ID for cancelling it. */
export async function runAutoFind(
    demo: boolean,
    request: AutoFindRequest,
    onProgress: (progress: JobProgress) => void,
    onStarted: (id: string) => void,
): Promise<JobResult> {
    if (!demo)
        return runJob(
            "start_logic_auto_find",
            { request },
            onProgress,
            onStarted,
        );
    const jobId = `demo-auto-find-${Date.now()}`;
    onStarted(jobId);
    const total =
        demoOptions.pinCounts.find(({ pins }) => pins === request.pinCount)
            ?.candidates ?? 0;
    let tested = 0;
    // The demo socket holds a 7400; its catalog aliases pass with it.
    const passing = ["7400", "7437", "74132", "7424"];
    for (; tested < total; tested += 5) {
        if (demoCancelled.has(jobId)) break;
        onProgress({
            jobId,
            phase: "transfer",
            bytesDone: tested,
            bytesTotal: total,
        });
        await new Promise((resolve) => window.setTimeout(resolve, 60));
    }
    const cancelled = demoCancelled.delete(jobId);
    tested = Math.min(tested, total);
    return {
        kind: "logicAutoFind",
        pinCount: request.pinCount,
        supply: request.supply,
        candidates: total,
        tested,
        cancelled,
        matches:
            request.pinCount === 14 && (!cancelled || tested >= total / 2)
                ? passing.map((name) => ({ name, manufacturer: "Logic Ic" }))
                : [],
        errors: [],
    };
}

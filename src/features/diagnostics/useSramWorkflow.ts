import { useTranslation } from "../../shared/i18n";
import type { Activity } from "../activity/StatusBar";
import type { DemoResponse } from "../chip-jobs/chipJobs";
import {
    runSramTest,
    type SramProfile,
    type SramTest,
    SramTestError,
} from "./sramTest";

export function useSramWorkflow(
    demo: boolean,
    scenario: DemoResponse,
    setBusy: (value: boolean) => void,
    setProgress: (value: number | null) => void,
    record: (title: string, detail: string, state: Activity["state"]) => void,
    resetConnection: () => void,
) {
    const t = useTranslation();
    return async function testSram(
        profile: SramProfile,
        tests: SramTest[],
        onProgress: (percent: number | null) => void,
    ) {
        const started = performance.now();
        setBusy(true);
        setProgress(0);
        record(
            t("diagnostics.sramTest"),
            t("diagnostics.runningSelectedTests", { part: profile.part }),
            "running",
        );
        try {
            const result = await runSramTest(
                profile,
                tests,
                (percent) => {
                    setProgress(percent);
                    onProgress(percent);
                },
                demo ? scenario : undefined,
            );
            const passed = result.tests.filter(
                (test) => !test.failures.length,
            ).length;
            const seconds = ((performance.now() - started) / 1000).toFixed(1);
            record(
                t("diagnostics.sramTestComplete"),
                t(
                    "{{part}} · {{passed}} / {{total}} tests passed · {{seconds}} s · T48 firmware {{firmware}}",
                    {
                        part: profile.part,
                        passed,
                        total: result.tests.length,
                        seconds,
                        firmware: result.firmware,
                    },
                ),
                passed === result.tests.length ? "success" : "error",
            );
            return result;
        } catch (reason) {
            if (reason instanceof SramTestError && reason.requiresReconnect) {
                resetConnection();
            }
            record(
                t("diagnostics.sramTestInterrupted"),
                t("diagnostics.message", {
                    part: profile.part,
                    error: t(
                        reason instanceof Error
                            ? reason.message
                            : String(reason),
                    ),
                }),
                "error",
            );
            throw reason;
        } finally {
            setBusy(false);
            setProgress(null);
        }
    };
}

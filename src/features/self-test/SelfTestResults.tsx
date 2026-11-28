import { useTranslation } from "../../shared/i18n";
import type { SelfTestReport } from "../../shared/contracts";
import SocketDiagram from "../chips/SocketDiagram";
import { groupFindings, groupLabels, pinName } from "./selfTest";

const emptySocket = { socketPins: 40, chipPinToSocket: [] };

function protection(value: boolean | null) {
    return value === null
        ? "selfTest.protectionNotRun"
        : value
          ? "selfTest.protectionTripped"
          : "selfTest.protectionDidNotTrip";
}

/** The verdict, the findings per group and pin, and the failing contacts. */
export default function SelfTestResults({
    report,
}: {
    report: SelfTestReport;
}) {
    const t = useTranslation();
    const trip = report.overcurrentTrip;
    return (
        <div className="self-test-result" aria-live="polite">
            <p className="self-test-verdict" data-passed={report.passed}>
                <strong>
                    {report.passed
                        ? t("selfTest.passed")
                        : t("selfTest.failed")}
                </strong>{" "}
                {trip
                    ? t("selfTest.trippedDetail", {
                          group: t(groupLabels[trip.group]),
                          pin: pinName(trip.pin, t),
                      })
                    : report.passed
                      ? t("selfTest.passedDetail")
                      : t("selfTest.failedDetail", {
                            count: report.errorCount,
                        })}
            </p>
            <table className="self-test-table">
                <caption>{t("selfTest.tableCaption")}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t("selfTest.test")}</th>
                        <th scope="col">{t("selfTest.drivers")}</th>
                        <th scope="col">{t("selfTest.result")}</th>
                    </tr>
                </thead>
                <tbody>
                    {report.groups.map((group) => {
                        const { wrongLevel, followers } = groupFindings(group);
                        const stopped = trip?.group === group.group;
                        return (
                            <tr key={group.group}>
                                <th scope="row">
                                    {t(groupLabels[group.group])}
                                </th>
                                <td>{group.tested}</td>
                                <td
                                    data-failed={
                                        wrongLevel.length > 0 ||
                                        followers.length > 0 ||
                                        stopped ||
                                        undefined
                                    }
                                >
                                    {!wrongLevel.length &&
                                        !followers.length &&
                                        !stopped &&
                                        t("selfTest.groupOk")}
                                    {wrongLevel.length > 0 && (
                                        <span>
                                            {t("selfTest.wrongLevel", {
                                                pins: wrongLevel
                                                    .map((pin) =>
                                                        pinName(pin, t),
                                                    )
                                                    .join(", "),
                                            })}
                                        </span>
                                    )}
                                    {followers.map(({ pin, drivers }) => (
                                        <span key={pin.driver}>
                                            {t("selfTest.follower", {
                                                pin: pinName(pin, t),
                                                count: drivers,
                                            })}
                                        </span>
                                    ))}
                                    {stopped && trip && (
                                        <span>
                                            {t("selfTest.stoppedAt", {
                                                pin: pinName(trip.pin, t),
                                            })}
                                        </span>
                                    )}
                                </td>
                            </tr>
                        );
                    })}
                    {(
                        [
                            ["selfTest.vppProtection", report.vppProtection],
                            ["selfTest.vccProtection", report.vccProtection],
                        ] as const
                    ).map(([label, value]) => (
                        <tr key={label}>
                            <th scope="row">{t(label)}</th>
                            <td>—</td>
                            <td data-failed={value === false || undefined}>
                                {t(protection(value))}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
            {!report.passed && (
                <p className="self-test-note">{t("selfTest.failureHint")}</p>
            )}
            {report.failingIcspPins.length > 0 && (
                <p className="self-test-note">
                    {t("selfTest.failingIcsp", {
                        pins: report.failingIcspPins
                            .map((pin) => t("selfTest.icspPin", { pin }))
                            .join(", "),
                    })}
                </p>
            )}
            {report.failingZifPins.length > 0 && (
                <SocketDiagram
                    placement={emptySocket}
                    badPins={report.failingZifPins}
                    badPinsLabel="selfTest.failingZif"
                    note={t("selfTest.diagramNote")}
                />
            )}
        </div>
    );
}

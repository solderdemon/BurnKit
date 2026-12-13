import { Fragment, useState } from "react";
import { useTranslation } from "../../shared/i18n";
import type {
    ChipDetail,
    ConfigField,
    ConfigReport,
    ConfigValue,
    ConfigWrite,
} from "../../shared/contracts";
import RegionSwitch, { type MemoryView } from "../buffers/RegionSwitch";
import ConfigBits from "./ConfigBits";
import ConfigWriteDialog from "./ConfigWriteDialog";
import {
    changedWords,
    formatWord,
    parseWord,
    riskLabels,
    sectionLabels,
    wordValue,
} from "./mcuConfig";
import "./ConfigWorkspace.css";

/**
 * An MCU's configuration words: the values read from the chip beside the
 * proposed ones, which Write Config writes after a confirmation.
 */
export default function ConfigWorkspace({
    chip,
    fields,
    report,
    planned,
    onPlan,
    running,
    readBlocked,
    writeBlocked,
    onView,
    onRead,
    onWrite,
}: {
    chip: ChipDetail;
    fields: ConfigField[];
    /** The chip's last read or written configuration, if any. */
    report: ConfigReport | null;
    /** The values a project proposes, shown in place of the read ones. */
    planned: ConfigValue[] | null;
    /** Receives the proposed values after each edit, for a project. */
    onPlan: (values: ConfigValue[]) => void;
    running: boolean;
    readBlocked: string | null;
    writeBlocked: string | null;
    onView: (view: MemoryView) => void;
    onRead: () => void;
    onWrite: (write: ConfigWrite) => void;
}) {
    const t = useTranslation();
    const observed = report?.values ?? null;
    // Typed values, by word, for the values they were typed against.
    const [drafts, setDrafts] = useState<{
        observed: ConfigReport["values"] | null;
        text: Record<string, string>;
    }>({ observed: null, text: {} });
    const text = drafts.observed === observed ? drafts.text : {};
    const [writeOpen, setWriteOpen] = useState(false);
    const initial = (field: ConfigField) => {
        const current =
            (planned && wordValue(planned, field.name)) ??
            (observed && wordValue(observed, field.name));
        return current === null ? "" : formatWord(current, field.digits);
    };
    const typed = (field: ConfigField) => text[field.name] ?? initial(field);
    const proposed = Object.fromEntries(
        fields.map((field) => [field.name, parseWord(typed(field), field)]),
    );
    const invalid = fields.some((field) => proposed[field.name] === null);
    const changes = observed ? changedWords(fields, observed, proposed) : [];
    const setText = (next: Record<string, string>) => {
        setDrafts({ observed, text: next });
        onPlan(
            fields.flatMap((field) => {
                const value = parseWord(
                    next[field.name] ?? initial(field),
                    field,
                );
                return value === null ? [] : [{ name: field.name, value }];
            }),
        );
    };

    return (
        <section className="config" aria-labelledby="config-title">
            <div className="buffer-toolbar">
                <div className="buffer-toolbar-start">
                    <RegionSwitch
                        chip={chip}
                        view="config"
                        disabled={running}
                        onView={onView}
                    />
                    <h2 id="config-title" className="config-title selectable">
                        {chip.name}
                    </h2>
                </div>
                <div className="file-actions">
                    <button
                        type="button"
                        className="secondary"
                        disabled={running || readBlocked !== null}
                        title={readBlocked ?? undefined}
                        onClick={onRead}
                    >
                        {t("config.read")}
                    </button>
                    <button
                        type="button"
                        className="secondary"
                        disabled={running || !observed}
                        onClick={() =>
                            setText(
                                Object.fromEntries(
                                    fields.flatMap((field) =>
                                        field.default === null
                                            ? []
                                            : [
                                                  [
                                                      field.name,
                                                      formatWord(
                                                          field.default,
                                                          field.digits,
                                                      ),
                                                  ],
                                              ],
                                    ),
                                ),
                            )
                        }
                    >
                        {t("config.defaults")}
                    </button>
                    <button
                        type="button"
                        className="primary"
                        disabled={
                            running ||
                            invalid ||
                            changes.length === 0 ||
                            writeBlocked !== null
                        }
                        title={writeBlocked ?? undefined}
                        onClick={() => setWriteOpen(true)}
                    >
                        {t("config.write")}
                    </button>
                </div>
            </div>
            <p className="config-status" role="status">
                {running
                    ? t("config.working")
                    : !observed
                      ? t(readBlocked ?? "config.notRead")
                      : report && report.unset.length > 0
                        ? t("config.unsetDetail", {
                              words: report.unset
                                  .map(({ name }) => name)
                                  .join(", "),
                          })
                        : changes.length > 0
                          ? t("config.changeCount", { count: changes.length })
                          : t("config.matchesChip")}
            </p>
            <div className="config-scroll">
                <table className="config-table">
                    <thead>
                        <tr>
                            <th scope="col">{t("config.word")}</th>
                            <th scope="col">{t("config.mask")}</th>
                            <th scope="col">{t("config.default")}</th>
                            <th scope="col">{t("config.onChip")}</th>
                            <th scope="col">{t("config.proposed")}</th>
                            <th scope="col">
                                <span className="config-hidden">
                                    {t("config.risk")}
                                </span>
                            </th>
                        </tr>
                    </thead>
                    <tbody>
                        {fields.map((field) => {
                            const current =
                                observed && wordValue(observed, field.name);
                            const change = changes.find(
                                (change) => change.field.name === field.name,
                            );
                            const changed = change !== undefined;
                            // Named bits carry their own risk; the word shows
                            // that of its pending change.
                            const risk =
                                field.bits.length > 0
                                    ? (change?.risk ?? null)
                                    : field.risk;
                            const value = proposed[field.name];
                            const unset = report?.unset.some(
                                ({ name }) => name === field.name,
                            );
                            const word = (value: number | null | undefined) =>
                                value === null || value === undefined
                                    ? "—"
                                    : `0x${formatWord(value, field.digits)}`;
                            return (
                                <Fragment key={field.name}>
                                    <tr
                                        data-changed={changed}
                                        data-unset={unset}
                                        data-bits={field.bits.length > 0}
                                    >
                                        <th scope="row">
                                            <span className="config-name">
                                                {field.name}
                                            </span>
                                            <span className="config-section">
                                                {t(
                                                    sectionLabels[
                                                        field.section
                                                    ],
                                                )}
                                            </span>
                                        </th>
                                        <td className="config-muted">
                                            {word(field.mask)}
                                        </td>
                                        <td className="config-muted">
                                            {word(field.default)}
                                        </td>
                                        <td>{word(current)}</td>
                                        <td>
                                            <span className="config-field">
                                                <span aria-hidden="true">
                                                    0x
                                                </span>
                                                <input
                                                    aria-label={t(
                                                        "config.proposedFor",
                                                        { word: field.name },
                                                    )}
                                                    value={typed(field)}
                                                    disabled={
                                                        !observed || running
                                                    }
                                                    spellCheck={false}
                                                    autoComplete="off"
                                                    maxLength={field.digits + 2}
                                                    style={{
                                                        width: `${field.digits + 1}ch`,
                                                    }}
                                                    aria-invalid={
                                                        observed !== null &&
                                                        proposed[field.name] ===
                                                            null
                                                    }
                                                    onChange={(event) =>
                                                        setText({
                                                            ...text,
                                                            [field.name]:
                                                                event.target
                                                                    .value,
                                                        })
                                                    }
                                                />
                                            </span>
                                        </td>
                                        <td>
                                            {unset ? (
                                                <span className="config-badge">
                                                    {t("config.notSet")}
                                                </span>
                                            ) : (
                                                risk && (
                                                    <span
                                                        className="config-badge"
                                                        data-risk={risk}
                                                    >
                                                        {t(riskLabels[risk])}
                                                    </span>
                                                )
                                            )}
                                        </td>
                                    </tr>
                                    {field.bits.length > 0 && (
                                        <tr className="config-bits-row">
                                            <td colSpan={6}>
                                                <ConfigBits
                                                    field={field}
                                                    observed={current ?? null}
                                                    proposed={
                                                        observed
                                                            ? (value ?? null)
                                                            : null
                                                    }
                                                    disabled={
                                                        !observed || running
                                                    }
                                                    onToggle={(mask) =>
                                                        value != null &&
                                                        setText({
                                                            ...text,
                                                            [field.name]:
                                                                formatWord(
                                                                    value ^
                                                                        mask,
                                                                    field.digits,
                                                                ),
                                                        })
                                                    }
                                                />
                                            </td>
                                        </tr>
                                    )}
                                </Fragment>
                            );
                        })}
                    </tbody>
                </table>
            </div>
            {writeOpen && observed && (
                <ConfigWriteDialog
                    chip={chip}
                    changes={changes}
                    onClose={() => setWriteOpen(false)}
                    onWrite={(accessRiskConfirmed) => {
                        setWriteOpen(false);
                        onWrite({
                            observed,
                            proposed: changes.map(({ field, to }) => ({
                                name: field.name,
                                value: to,
                            })),
                            accessRiskConfirmed,
                        });
                    }}
                />
            )}
        </section>
    );
}

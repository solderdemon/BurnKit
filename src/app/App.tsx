import { useTranslation } from "../shared/i18n";
import { useCallback, useEffect, useRef, useState } from "react";
import ActivityPanel from "../features/activity/ActivityPanel";
import StatusBar, { type Activity } from "../features/activity/StatusBar";
import type { DemoImage } from "../features/buffers/bufferClient";
import BufferWorkspace from "../features/buffers/BufferWorkspace";
import ByteInspector from "../features/buffers/inspector/ByteInspector";
import ConfirmationDialog from "../features/chip-jobs/ConfirmationDialog";
import StableReadDialog from "../features/chip-jobs/StableReadDialog";
import type { DemoResponse } from "../features/chip-jobs/chipJobs";
import { useChipJobWorkflow } from "../features/chip-jobs/useChipJobWorkflow";
import ProgramDialog from "../features/chip-jobs/ProgramDialog";
import ChipInspector from "../features/chips/ChipInspector";
import ChipPicker from "../features/chips/ChipPicker";
import PlacementDialog from "../features/chips/PlacementDialog";
import { useModelChipRefresh } from "../features/chips/useModelChipRefresh";
import {
    type SramEntry,
    sramEntries,
} from "../features/diagnostics/sramCatalog";
import SramWorkspace from "../features/diagnostics/SramWorkspace";
import AutoFindDialog from "../features/logic-test/AutoFindDialog";
import LogicWorkspace from "../features/logic-test/LogicWorkspace";
import { useAutoFind } from "../features/logic-test/useAutoFind";
import { useProgrammerConnection } from "../features/programmer/useProgrammerConnection";
import { useSramWorkflow } from "../features/diagnostics/useSramWorkflow";
import type { BufferList, ChipDetail, JobResult } from "../shared/contracts";
import { defaultModel } from "../shared/supportTiers";
import DemoControls, { type DemoState } from "./DemoControls";
import Toolbar from "./Toolbar";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";
const activityLimit = 200;

function App() {
    const t = useTranslation();
    const [busy, setBusy] = useState(false);
    const [pickerOpen, setPickerOpen] = useState(false);
    const [chip, setChip] = useState<ChipDetail | null>(null);
    const [sram, setSram] = useState<SramEntry | null>(null);
    const [inspectorOpen, setInspectorOpen] = useState(true);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [activityLog, setActivityLog] = useState<Activity[]>([]);
    const activity = activityLog[activityLog.length - 1] ?? null;
    const nextActivityId = useRef(0);
    const [progress, setProgress] = useState<number | null>(null);
    const [buffers, setBuffers] = useState<BufferList>({
        image: null,
        dump: null,
    });
    const [activeBuffer, setActiveBuffer] = useState<keyof BufferList>("image");
    const buffer = buffers[activeBuffer] ?? buffers.image ?? buffers.dump;
    const [selection, setSelection] = useState<number | null>(null);
    const [observedId, setObservedId] = useState<Extract<
        JobResult,
        { kind: "chipId" }
    > | null>(null);
    const [scenario, setScenario] = useState<DemoResponse>("normal");
    const [demoImage, setDemoImage] = useState<DemoImage>("bin");
    const clearObservedId = useCallback(() => setObservedId(null), []);
    const {
        programmer,
        setProgrammer,
        connectionMessage,
        setConnectionMessage,
        resetConnection,
    } = useProgrammerConnection(demo, busy, setBusy, clearObservedId);
    const programmerModel = programmer?.model ?? null;
    const pinnedSram = sramEntries(programmerModel ?? defaultModel);
    useModelChipRefresh(demo, programmerModel, chip, setChip);

    function record(title: string, detail: string, state: Activity["state"]) {
        const entry: Activity = {
            id: nextActivityId.current++,
            title,
            detail,
            state,
            time: new Date().toLocaleTimeString(),
        };
        // A finished job replaces its own "running" entry.
        setActivityLog((log) =>
            [
                ...(log[log.length - 1]?.state === "running"
                    ? log.slice(0, -1)
                    : log),
                entry,
            ].slice(-activityLimit),
        );
    }
    const testSram = useSramWorkflow(
        demo,
        scenario,
        setBusy,
        setProgress,
        record,
        resetConnection,
    );
    const {
        eraseOpen,
        setEraseOpen,
        stableReadOpen,
        setStableReadOpen,
        destructiveConfirmed,
        setDestructiveConfirmed,
        placementOpen,
        setPlacementOpen,
        placementIssue,
        setPlacementIssue,
        chipJobActive,
        programDialog,
        setProgramDialog,
        programLog,
        programCount,
        setProgramCount,
        logicReport,
        setLogicReport,
        operationBlock,
        runOperation,
        startOperation,
    } = useChipJobWorkflow({
        chip,
        buffer,
        busy,
        programmer,
        demo,
        scenario,
        setBusy,
        setProgress,
        setActivityLog,
        setDrawerOpen,
        setBuffers,
        setActiveBuffer,
        setObservedId,
        resetConnection,
        record,
    });

    function selectChip(detail: ChipDetail) {
        if (detail.name !== chip?.name) setProgramCount(0);
        setSram(null);
        setChip(detail);
        setObservedId(null);
        setPlacementIssue(undefined);
        setLogicReport(null);
        setInspectorOpen(true);
    }
    const { autoFindOpen, openAutoFind, autoFindProps } = useAutoFind({
        demo,
        busy,
        programmer,
        setBusy,
        setDrawerOpen,
        record,
        resetConnection,
        onChip: selectChip,
    });

    useEffect(() => {
        function shortcuts(event: KeyboardEvent) {
            if (
                (event.metaKey || event.ctrlKey) &&
                event.key.toLowerCase() === "f"
            ) {
                event.preventDefault();
                if (
                    !placementOpen &&
                    !eraseOpen &&
                    !stableReadOpen &&
                    !programDialog &&
                    !autoFindOpen &&
                    !busy
                )
                    setPickerOpen(true);
            }
        }
        window.addEventListener("keydown", shortcuts);
        return () => window.removeEventListener("keydown", shortcuts);
    }, [
        placementOpen,
        eraseOpen,
        stableReadOpen,
        programDialog,
        autoFindOpen,
        busy,
    ]);

    function simulateDemoState(state: DemoState) {
        const connected = state === "ready" || state === "running";
        setProgrammer(
            connected
                ? {
                      model: "T48",
                      firmware: "demo",
                      supported: true,
                      socketPins: 40,
                  }
                : null,
        );
        if (!connected) setObservedId(null);
        setConnectionMessage(connected ? "Connected" : "Not connected");
        setBusy(state === "running");
        if (state === "running") setProgress(42);
        if (state !== "ready") setDrawerOpen(true);
        const [title, detail, result] = (
            {
                disconnected: [
                    "Connection lost",
                    "Simulated disconnection.",
                    "error",
                ],
                ready: ["Connection check", t("app.demoFirmware"), "success"],
                running: ["Simulated read", t("app.demoTransfer"), "running"],
                failed: [
                    "Simulated read failed",
                    "Programmer disconnected during transfer.",
                    "error",
                ],
            } as const
        )[state];
        record(t(title), t(detail), result);
    }

    return (
        <main className="app">
            <Toolbar
                chipName={chip?.name ?? sram?.name ?? null}
                mode={sram ? "test" : chip?.logic ? "logic" : "program"}
                busy={busy}
                inspectorOpen={inspectorOpen}
                blockedReason={(operation) => operationBlock(operation, buffer)}
                onPickChip={() => setPickerOpen(true)}
                onOperation={startOperation}
                onStableRead={() => setStableReadOpen(true)}
                onToggleInspector={() => setInspectorOpen(!inspectorOpen)}
            />
            {demo && (
                <DemoControls
                    disabled={chipJobActive}
                    scenario={scenario}
                    image={demoImage}
                    onState={simulateDemoState}
                    onScenario={setScenario}
                    onImage={setDemoImage}
                />
            )}
            <div className="workspace">
                {sram ? (
                    <SramWorkspace
                        key={sram.name}
                        profile={sram.profile}
                        busy={busy}
                        firmware={demo ? "demo" : programmer?.firmware}
                        connectionMessage={
                            demo || programmer?.supported
                                ? null
                                : "Connect a T48 to run tests."
                        }
                        onTest={testSram}
                    />
                ) : chip?.logic ? (
                    <LogicWorkspace
                        key={chip.name}
                        chip={chip}
                        logic={chip.logic}
                        report={logicReport}
                        running={chipJobActive}
                        blockedReason={operationBlock("logicTest", null)}
                        onRun={() => void runOperation("logicTest", null)}
                        onAutoFind={openAutoFind}
                        onShowPins={() => setPlacementOpen(true)}
                    />
                ) : (
                    <BufferWorkspace
                        chip={chip}
                        demo={demo}
                        demoImage={demoImage}
                        modalOpen={
                            pickerOpen ||
                            placementOpen ||
                            eraseOpen ||
                            stableReadOpen ||
                            programDialog !== null
                        }
                        buffers={buffers}
                        setBuffers={setBuffers}
                        buffer={buffer}
                        setActive={setActiveBuffer}
                        selection={selection}
                        setSelection={setSelection}
                    />
                )}
                {inspectorOpen && !sram && (
                    <ChipInspector
                        chip={chip}
                        observedId={observedId}
                        onPlacement={() => setPlacementOpen(true)}
                    >
                        {buffer && (
                            <ByteInspector
                                demo={demo}
                                buffer={buffer}
                                address={selection}
                            />
                        )}
                    </ChipInspector>
                )}
            </div>
            {drawerOpen && (
                <ActivityPanel
                    entries={activityLog}
                    progress={progress}
                    demo={demo}
                    onClear={() => setActivityLog([])}
                    onClose={() => setDrawerOpen(false)}
                />
            )}
            <StatusBar
                programmer={programmer}
                connectionMessage={connectionMessage}
                activity={activity}
                progress={progress}
                drawerOpen={drawerOpen}
                onToggleDrawer={() => setDrawerOpen(!drawerOpen)}
            />
            {placementOpen && chip?.placement && (
                <PlacementDialog
                    chip={{ ...chip, placement: chip.placement }}
                    placementIssue={placementIssue}
                    onClose={() => setPlacementOpen(false)}
                />
            )}
            <ChipPicker
                selectedName={chip?.name ?? sram?.name}
                open={pickerOpen}
                demo={demo}
                programmerModel={programmerModel}
                pinned={pinnedSram}
                onClose={() => setPickerOpen(false)}
                onSelectPinned={(entry) => {
                    const next = pinnedSram.find(
                        ({ name }) => name === entry.name,
                    );
                    if (!next) return;
                    setSram(next);
                    setChip(null);
                    setProgramCount(0);
                    setObservedId(null);
                    setPlacementIssue(undefined);
                    setLogicReport(null);
                }}
                onSelect={selectChip}
                onAutoFind={openAutoFind}
            />
            {autoFindOpen && <AutoFindDialog {...autoFindProps} />}
            {eraseOpen && chip && (
                <ConfirmationDialog
                    chip={chip}
                    destructiveConfirmed={destructiveConfirmed}
                    blocked={operationBlock("erase", null) !== null}
                    onClose={() => setEraseOpen(false)}
                    onConfirmedChange={setDestructiveConfirmed}
                    onRun={runOperation}
                />
            )}
            {stableReadOpen && chip && (
                <StableReadDialog
                    chip={chip}
                    blocked={operationBlock("read", null)}
                    onClose={() => setStableReadOpen(false)}
                    onRun={(passes) =>
                        void runOperation("read", null, { passes })
                    }
                />
            )}
            {programDialog && (
                <ProgramDialog
                    chip={programDialog.chip}
                    image={programDialog.image}
                    running={chipJobActive}
                    log={programLog}
                    state={programLog.length ? activity?.state : undefined}
                    demo={demo}
                    progress={progress}
                    badPins={placementIssue?.badPins}
                    count={programCount}
                    onClose={() => setProgramDialog(null)}
                    nextBlocked={operationBlock("program", programDialog.image)}
                    onNext={(acknowledged) =>
                        void runOperation("program", programDialog.image, {
                            confirmed: true,
                            acknowledged,
                        })
                    }
                />
            )}
        </main>
    );
}
export default App;

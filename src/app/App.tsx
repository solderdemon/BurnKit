import { useCallback, useEffect, useRef, useState } from "react";
import ActivityPanel from "../features/activity/ActivityPanel";
import StatusBar, { type Activity } from "../features/activity/StatusBar";
import type { DemoImage } from "../features/buffers/bufferClient";
import BufferWorkspace, {
    type BufferWorkspaceHandle,
} from "../features/buffers/BufferWorkspace";
import ByteInspector from "../features/buffers/inspector/ByteInspector";
import type { MemoryView } from "../features/buffers/RegionSwitch";
import ConfirmationDialog from "../features/chip-jobs/ConfirmationDialog";
import StableReadDialog from "../features/chip-jobs/StableReadDialog";
import type { DemoResponse } from "../features/chip-jobs/chipJobs";
import { useChipJobWorkflow } from "../features/chip-jobs/useChipJobWorkflow";
import ProgramDialog from "../features/chip-jobs/ProgramDialog";
import { noProgramCount } from "../features/chip-jobs/batch";
import ChipInspector from "../features/chips/ChipInspector";
import { useChipConnection } from "../features/chips/chipConnection";
import ChipPicker from "../features/chips/ChipPicker";
import PlacementDialog from "../features/chips/PlacementDialog";
import { pinnedKey } from "../features/chips/useFavoriteChips";
import { useModelChipRefresh } from "../features/chips/useModelChipRefresh";
import { rememberRecentChip } from "../features/chips/useRecentChips";
import {
    type SramEntry,
    sramEntries,
} from "../features/diagnostics/sramCatalog";
import SramInspector from "../features/diagnostics/SramInspector";
import SramWorkspace from "../features/diagnostics/SramWorkspace";
import HistoryDialog from "../features/history/HistoryDialog";
import AutoFindDialog from "../features/logic-test/AutoFindDialog";
import LogicWorkspace from "../features/logic-test/LogicWorkspace";
import ConfigWorkspace from "../features/mcu-config/ConfigWorkspace";
import { useAutoFind } from "../features/logic-test/useAutoFind";
import DiagnosticsDialog from "../features/self-test/DiagnosticsDialog";
import SpiDetectDialog from "../features/spi-detect/SpiDetectDialog";
import { useSpiDetect } from "../features/spi-detect/useSpiDetect";
import { useSelfTest } from "../features/self-test/useSelfTest";
import { useProjectFiles } from "../features/project/useProjectFiles";
import { useProgrammerConnection } from "../features/programmer/useProgrammerConnection";
import { useSramWorkflow } from "../features/diagnostics/useSramWorkflow";
import UpdateConsentDialog from "../features/updates/UpdateConsentDialog";
import UpdateDialog from "../features/updates/UpdateDialog";
import {
    closeUpdatePrompt,
    useUpdateState,
} from "../features/updates/updateStore";
import { useUpdatePrompts } from "../features/updates/useUpdatePrompts";
import FirstLaunchNotice from "../features/welcome/FirstLaunchNotice";
import {
    firstLaunchDismissed,
    rememberFirstLaunchDismissed,
} from "../features/welcome/firstLaunch";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    ConfigValue,
    JobOperation,
    JobResult,
    MemoryRegion,
} from "../shared/contracts";
import { defaultModel } from "../shared/supportTiers";
import DemoControls from "./DemoControls";
import Toolbar from "./Toolbar";
import { useDemoState } from "./useDemoState";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";
const activityLimit = 200;

function App() {
    const [busy, setBusy] = useState(false);
    const [pickerOpen, setPickerOpen] = useState(false);
    // Demo mode shows the notice only when its demo control asks for it.
    const [welcomeOpen, setWelcomeOpen] = useState(
        () => !demo && !firstLaunchDismissed(),
    );
    const updatePrompts = useUpdatePrompts(demo);
    const updates = useUpdateState();
    const [chip, setChip] = useState<ChipDetail | null>(null);
    const [chosenView, setView] = useState<MemoryView>("code");
    // The EEPROM and the configuration stay selected only while the chip has them.
    const view =
        (chosenView === "data" && chip?.dataMemoryBytes) ||
        (chosenView === "config" && chip?.configuration)
            ? chosenView
            : "code";
    const region: MemoryRegion = view === "data" ? "data" : "code";
    const [sram, setSram] = useState<SramEntry | null>(null);
    // The configuration words proposed for a chip, which a project saves.
    const [plannedConfig, setPlannedConfig] = useState<{
        chip: string;
        values: ConfigValue[];
    } | null>(null);
    const chipPlannedConfig =
        chip && plannedConfig?.chip === chip.name ? plannedConfig.values : null;
    const [sramTestOpen, setSramTestOpen] = useState(false);
    const [inspectorOpen, setInspectorOpen] = useState(true);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [historyOpen, setHistoryOpen] = useState(false);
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
    // Jobs see the chip over the chosen connection: the socket or ICSP.
    const { connection, activeChip, setMethod, setIcspPower } =
        useChipConnection(chip);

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
        programState,
        programCount,
        setProgramCount,
        logicReport,
        setLogicReport,
        configReport,
        chipBlock,
        operationBlock,
        runOperation,
        openProgram,
        startOperation,
    } = useChipJobWorkflow({
        chip: activeChip,
        connection,
        region,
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
        rememberRecentChip(detail.name);
        if (detail.name !== chip?.name) {
            setProgramCount(noProgramCount);
            setView("code");
        }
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

    const { spiDetectOpen, openSpiDetect, spiDetectProps } = useSpiDetect({
        demo,
        busy,
        programmer,
        setBusy,
        setDrawerOpen,
        record,
        resetConnection,
        onChip: selectChip,
    });

    useProjectFiles({
        demo,
        busy,
        chip,
        plannedConfig: chipPlannedConfig,
        record,
        onOpened: (detail, list, config) => {
            selectChip(detail);
            setView("code");
            setBuffers(list);
            setActiveBuffer("image");
            setSelection(null);
            setPlannedConfig(
                config ? { chip: detail.name, values: config } : null,
            );
        },
    });

    const { diagnosticsOpen, openDiagnostics, diagnosticsProps } = useSelfTest({
        demo,
        scenario,
        busy,
        programmer,
        setBusy,
        setDrawerOpen,
        record,
        resetConnection,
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
                    !sramTestOpen &&
                    !autoFindOpen &&
                    !diagnosticsOpen &&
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
        sramTestOpen,
        autoFindOpen,
        diagnosticsOpen,
        busy,
    ]);

    const modalOpen =
        pickerOpen ||
        placementOpen ||
        eraseOpen ||
        stableReadOpen ||
        sramTestOpen ||
        historyOpen ||
        programDialog !== null;
    const bufferWorkspace = useRef<BufferWorkspaceHandle>(null);
    // Choosing a file takes a while: the chip and dialogs may have changed
    // by the time the image loads, so the continuation reads the latest ones.
    const programOpened = useRef<(image: BufferMetadata, name: string) => void>(
        () => {},
    );
    useEffect(() => {
        programOpened.current = (image, name) => {
            if (
                chip?.name === name &&
                !modalOpen &&
                !autoFindOpen &&
                !diagnosticsOpen
            )
                openProgram(image);
        };
    });

    function handleOperation(operation: JobOperation) {
        if (operation === "program" && chip && !buffer) {
            bufferWorkspace.current?.openImage((image) =>
                programOpened.current(image, chip.name),
            );
        } else {
            startOperation(operation);
        }
    }

    const simulateDemoState = useDemoState({
        setProgrammer,
        clearObservedId,
        setConnectionMessage,
        setBusy,
        setProgress,
        setDrawerOpen,
        record,
    });

    return (
        <main className="app">
            <Toolbar
                demo={demo}
                chipName={chip?.name ?? sram?.name ?? null}
                mode={sram ? "test" : chip?.logic ? "logic" : "program"}
                busy={busy}
                inspectorOpen={inspectorOpen}
                blockedReason={(operation) =>
                    operation === "program" && !buffer
                        ? chipBlock(operation)
                        : operationBlock(operation, buffer)
                }
                onPickChip={() => setPickerOpen(true)}
                onOperation={handleOperation}
                onStableRead={() => setStableReadOpen(true)}
                onTest={() => setSramTestOpen(true)}
                onAutoFind={openAutoFind}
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
                    onWelcome={() => {
                        updatePrompts.showConsent();
                        setWelcomeOpen(true);
                    }}
                />
            )}
            <div className="workspace">
                {sram ? (
                    <SramWorkspace
                        key={sram.name}
                        sram={sram}
                        demo={demo}
                        busy={busy}
                        firmware={demo ? "demo" : programmer?.firmware}
                        connectionMessage={
                            demo || programmer?.supported
                                ? null
                                : "Connect a T48 to run tests."
                        }
                        testOpen={sramTestOpen}
                        onTest={testSram}
                        onCloseTest={() => setSramTestOpen(false)}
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
                    />
                ) : view === "config" && chip?.configuration ? (
                    <ConfigWorkspace
                        key={chip.name}
                        chip={chip}
                        fields={chip.configuration}
                        report={
                            configReport?.chipName === chip.name
                                ? configReport
                                : null
                        }
                        planned={chipPlannedConfig}
                        onPlan={(values) =>
                            setPlannedConfig({ chip: chip.name, values })
                        }
                        running={chipJobActive}
                        readBlocked={operationBlock("readConfig", null)}
                        writeBlocked={operationBlock("writeConfig", null)}
                        onView={setView}
                        onRead={() => void runOperation("readConfig", null)}
                        onWrite={(config) =>
                            void runOperation("writeConfig", null, {
                                confirmed: true,
                                config,
                            })
                        }
                    />
                ) : (
                    <BufferWorkspace
                        ref={bufferWorkspace}
                        chip={chip}
                        region={region}
                        onView={setView}
                        demo={demo}
                        demoImage={demoImage}
                        modalOpen={modalOpen}
                        buffers={buffers}
                        setBuffers={setBuffers}
                        buffer={buffer}
                        setActive={setActiveBuffer}
                        selection={selection}
                        setSelection={setSelection}
                    />
                )}
                {inspectorOpen && sram && <SramInspector sram={sram} />}
                {inspectorOpen && !sram && (
                    <ChipInspector
                        chip={activeChip}
                        control={{
                            connection,
                            locked: busy,
                            setMethod,
                            setIcspPower,
                        }}
                        observedId={observedId}
                        placementIssue={placementIssue}
                    >
                        {buffer && !chip?.logic && (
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
                    onHistory={() => setHistoryOpen(true)}
                />
            )}
            <StatusBar
                programmer={programmer}
                connectionMessage={connectionMessage}
                activity={activity}
                progress={progress}
                drawerOpen={drawerOpen}
                onToggleDrawer={() => setDrawerOpen(!drawerOpen)}
                onDiagnostics={openDiagnostics}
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
                    rememberRecentChip(pinnedKey(next.name));
                    setSram(next);
                    setChip(null);
                    setProgramCount(noProgramCount);
                    setObservedId(null);
                    setPlacementIssue(undefined);
                    setLogicReport(null);
                }}
                onSelect={selectChip}
                onAutoFind={openAutoFind}
                onSpiDetect={openSpiDetect}
            />
            {autoFindOpen && <AutoFindDialog {...autoFindProps} />}
            {spiDetectOpen && <SpiDetectDialog {...spiDetectProps} />}
            {diagnosticsOpen && <DiagnosticsDialog {...diagnosticsProps} />}
            {historyOpen && (
                <HistoryDialog
                    demo={demo}
                    onClose={() => setHistoryOpen(false)}
                />
            )}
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
                    overIcsp={connection.method === "icsp"}
                    image={programDialog.image}
                    running={chipJobActive}
                    log={programLog}
                    state={programState}
                    demo={demo}
                    progress={progress}
                    badPins={placementIssue?.badPins}
                    count={programCount}
                    onClose={() => setProgramDialog(null)}
                    nextBlocked={operationBlock("program", programDialog.image)}
                    onNext={(program, serial) =>
                        void runOperation("program", programDialog.image, {
                            confirmed: true,
                            program,
                            ...(serial ? { serial } : {}),
                        })
                    }
                />
            )}
            {updatePrompts.consentOpen && (
                <UpdateConsentDialog onAnswer={updatePrompts.answerConsent} />
            )}
            {welcomeOpen && !updatePrompts.consentOpen && (
                <FirstLaunchNotice
                    onDismiss={() => {
                        if (!demo) rememberFirstLaunchDismissed();
                        setWelcomeOpen(false);
                    }}
                />
            )}
            {updates.promptOpen &&
                updates.update &&
                !updatePrompts.consentOpen &&
                !welcomeOpen && (
                    <UpdateDialog
                        update={updates.update}
                        busy={busy}
                        onClose={closeUpdatePrompt}
                    />
                )}
        </main>
    );
}
export default App;

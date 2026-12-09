import { useTranslation } from "../shared/i18n";
import {
    CaretDown,
    Checks,
    Cpu,
    DotsThree,
    DownloadSimple,
    Eraser,
    Fingerprint,
    type Icon,
    Lightning,
    MagnifyingGlass,
    PlugsConnected,
    Pulse,
    Selection,
    SidebarSimple,
    SlidersHorizontal,
    Stack,
} from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import Settings from "../features/settings/Settings";
import burnKitLogo from "../../src-tauri/icons/128x128.png";
import { operationLabels } from "../features/chip-jobs/chipJobs";
import { chipNameParts } from "../features/chips/chipNames";
import type { JobOperation } from "../shared/contracts";

// The desktop window on macOS draws its controls over the toolbar.
const overlayTitlebar =
    "__TAURI_INTERNALS__" in window && navigator.userAgent.includes("Mac");

const operationIcons: Record<JobOperation, Icon> = {
    read: DownloadSimple,
    verify: Checks,
    program: Lightning,
    readId: Fingerprint,
    blankCheck: Selection,
    erase: Eraser,
    checkContacts: PlugsConnected,
    logicTest: Pulse,
    readConfig: SlidersHorizontal,
    writeConfig: SlidersHorizontal,
};

function isFullscreen() {
    return window.innerHeight >= window.screen.height;
}

export default function Toolbar({
    demo,
    chipName,
    mode,
    busy,
    inspectorOpen,
    blockedReason,
    onPickChip,
    onOperation,
    onStableRead,
    onTest,
    onAutoFind,
    onToggleInspector,
}: {
    demo: boolean;
    chipName: string | null;
    // SRAM and logic ICs have their test instead of programming operations.
    mode: "program" | "logic" | "test";
    busy: boolean;
    inspectorOpen: boolean;
    blockedReason: (operation: JobOperation) => string | null;
    onPickChip: () => void;
    onOperation: (operation: JobOperation) => void;
    onStableRead: () => void;
    onTest: () => void;
    onAutoFind: () => void;
    onToggleInspector: () => void;
}) {
    const t = useTranslation();
    const [menuOpen, setMenuOpen] = useState(false);
    const [fullscreen, setFullscreen] = useState(isFullscreen);
    const menu = useRef<HTMLDivElement>(null);
    const menuButton = useRef<HTMLButtonElement>(null);
    const chip = chipName ? chipNameParts(chipName) : null;

    useEffect(() => {
        if (!overlayTitlebar) return;
        const update = () => setFullscreen(isFullscreen());
        window.addEventListener("resize", update);
        return () => window.removeEventListener("resize", update);
    }, []);

    useEffect(() => {
        if (!menuOpen) return;
        function dismiss(event: PointerEvent) {
            if (!menu.current?.contains(event.target as Node))
                setMenuOpen(false);
        }
        function closeOnEscape(event: KeyboardEvent) {
            if (event.key !== "Escape") return;
            setMenuOpen(false);
            menuButton.current?.focus();
        }
        const close = () => setMenuOpen(false);
        document.addEventListener("pointerdown", dismiss);
        document.addEventListener("keydown", closeOnEscape);
        window.addEventListener("blur", close);
        return () => {
            document.removeEventListener("pointerdown", dismiss);
            document.removeEventListener("keydown", closeOnEscape);
            window.removeEventListener("blur", close);
        };
    }, [menuOpen]);

    function operationButton(
        operation: JobOperation,
        className: string,
        stable = false,
    ) {
        const label = stable
            ? t("operations.stableReadMenu")
            : t(operationLabels[operation]);
        const reason = blockedReason(operation);
        const OperationIcon = stable ? Stack : operationIcons[operation];
        const inMenu = className === "menu-item";
        return (
            <span
                data-tooltip={
                    reason ??
                    (inMenu
                        ? undefined
                        : operation === "logicTest"
                          ? `${label} (${t("logic.space")})`
                          : label)
                }
            >
                <button
                    type="button"
                    className={className}
                    role={inMenu ? "menuitem" : undefined}
                    disabled={reason !== null}
                    aria-label={reason ? `${label}: ${reason}` : label}
                    onClick={() => {
                        setMenuOpen(false);
                        if (stable) onStableRead();
                        else onOperation(operation);
                    }}
                >
                    <OperationIcon size={16} aria-hidden="true" />
                    <span className="tool-label">{label}</span>
                </button>
            </span>
        );
    }

    return (
        <header
            className="topbar"
            data-tauri-drag-region
            data-window-controls={(overlayTitlebar && !fullscreen) || undefined}
        >
            {!overlayTitlebar && (
                <img
                    className="app-logo"
                    src={burnKitLogo}
                    alt="BurnKit"
                    width={26}
                    height={26}
                />
            )}
            <div
                className="toolbar"
                role="toolbar"
                aria-label={t("app.chipOperations")}
                data-tauri-drag-region
            >
                <span
                    className="tooltip-anchor"
                    data-tooltip={
                        chipName
                            ? `${chipName} — ${t("app.changeChipF")}`
                            : t("app.selectAChipF")
                    }
                >
                    <button
                        className="chip-button"
                        type="button"
                        disabled={busy}
                        data-yields-space={mode === "logic" || undefined}
                        onClick={onPickChip}
                        aria-haspopup="dialog"
                    >
                        <Cpu size={16} aria-hidden="true" />
                        <span
                            className="chip-button-label"
                            data-empty={!chip || undefined}
                        >
                            {chip ? chip.partNumber : t("app.selectAChip")}
                            {chip?.packageName && (
                                <small>{chip.packageName}</small>
                            )}
                        </span>
                        <CaretDown size={12} aria-hidden="true" />
                    </button>
                </span>
                <span className="toolbar-spacer" data-tauri-drag-region />
                {mode === "program" && (
                    <>
                        {operationButton("read", "tool-button")}
                        {operationButton("verify", "tool-button")}
                        {operationButton("program", "tool-button accent")}
                    </>
                )}
                {mode === "logic" &&
                    operationButton("logicTest", "tool-button accent")}
                {mode !== "test" && (
                    <div className="menu" ref={menu}>
                        <button
                            ref={menuButton}
                            type="button"
                            className="tool-button icon-only"
                            data-yields-space={mode === "logic" || undefined}
                            aria-label={t("app.moreOperations")}
                            aria-haspopup="menu"
                            aria-expanded={menuOpen}
                            data-tooltip={t("app.moreOperations")}
                            onClick={() => setMenuOpen(!menuOpen)}
                        >
                            <DotsThree
                                size={18}
                                weight="bold"
                                aria-hidden="true"
                            />
                        </button>
                        {menuOpen && (
                            <div className="menu-popover" role="menu">
                                {mode === "logic" ? (
                                    <button
                                        type="button"
                                        className="menu-item"
                                        role="menuitem"
                                        disabled={busy}
                                        onClick={() => {
                                            setMenuOpen(false);
                                            onAutoFind();
                                        }}
                                    >
                                        <MagnifyingGlass
                                            size={16}
                                            aria-hidden="true"
                                        />
                                        <span className="tool-label">
                                            {t("logic.identifyUnmarked")}
                                        </span>
                                    </button>
                                ) : (
                                    <>
                                        {operationButton("readId", "menu-item")}
                                        {operationButton(
                                            "blankCheck",
                                            "menu-item",
                                        )}
                                        {operationButton(
                                            "read",
                                            "menu-item",
                                            true,
                                        )}
                                        {operationButton(
                                            "checkContacts",
                                            "menu-item",
                                        )}
                                        <div className="menu-separator" />
                                        {operationButton("erase", "menu-item")}
                                    </>
                                )}
                            </div>
                        )}
                    </div>
                )}
                {mode === "test" && (
                    <span
                        className="tooltip-anchor"
                        data-tooltip={t("diagnostics.sramTest")}
                    >
                        <button
                            type="button"
                            className="tool-button accent"
                            disabled={busy}
                            aria-label={t("diagnostics.sramTest")}
                            onClick={onTest}
                        >
                            <Pulse size={16} aria-hidden="true" />
                            <span className="tool-label">
                                {t("diagnostics.test")}
                            </span>
                        </button>
                    </span>
                )}
                <button
                    type="button"
                    className="tool-button icon-only"
                    aria-label={t("app.chipInspector")}
                    aria-pressed={inspectorOpen}
                    data-tooltip={
                        inspectorOpen
                            ? t("app.hideInspector")
                            : t("app.showInspector")
                    }
                    onClick={onToggleInspector}
                >
                    <SidebarSimple
                        size={17}
                        mirrored
                        weight={inspectorOpen ? "fill" : "regular"}
                        aria-hidden="true"
                    />
                </button>
                <Settings demo={demo} />
            </div>
        </header>
    );
}

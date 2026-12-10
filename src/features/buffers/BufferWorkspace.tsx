import { useTranslation } from "../../shared/i18n";
import {
    FileArrowDown,
    FileDashed,
    FloppyDisk,
    FolderOpen,
    Info,
    Warning,
} from "@phosphor-icons/react";
import {
    type Dispatch,
    type Ref,
    type SetStateAction,
    useEffect,
    useImperativeHandle,
    useRef,
    useState,
} from "react";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    MemoryRegion,
} from "../../shared/contracts";
import {
    bufferCompatibility,
    bufferPadding,
    regionBytes,
} from "../chip-jobs/chipJobs";
import BufferHeader from "./BufferHeader";
import {
    type DemoImage,
    listBuffers,
    listenFileActions,
    showRegionImage,
} from "./bufferClient";
import CompareBar, { CompareButton } from "./compare/CompareBar";
import { useComparison } from "./compare/useComparison";
import BlankField, { hasBlankField } from "./hex/BlankField";
import HexView from "./hex/HexView";
import ImportPreviewDialog from "./ImportPreviewDialog";
import SaveImageDialog from "./SaveImageDialog";
import RegionSwitch, { type MemoryView } from "./RegionSwitch";
import { useBufferNavigation } from "./useBufferNavigation";
import { useImageDrop } from "./useImageDrop";
import { useImageFiles } from "./useImageFiles";
import "./buffers.css";

export interface BufferWorkspaceHandle {
    /** Asks for an image file; `onLoaded` runs unless the user cancels. */
    openImage: (onLoaded: (image: BufferMetadata) => void) => void;
}

export default function BufferWorkspace({
    ref,
    chip,
    region,
    onView,
    demo,
    demoImage,
    modalOpen,
    buffers,
    setBuffers,
    buffer,
    setActive,
    selection,
    setSelection,
}: {
    ref?: Ref<BufferWorkspaceHandle>;
    chip: ChipDetail | null;
    /** The code memory or, on a chip that has one, the EEPROM. */
    region: MemoryRegion;
    onView: (view: MemoryView) => void;
    demo: boolean;
    demoImage: DemoImage;
    modalOpen: boolean;
    buffers: BufferList;
    setBuffers: Dispatch<SetStateAction<BufferList>>;
    buffer: BufferMetadata | null;
    setActive: (active: keyof BufferList) => void;
    /** The selected address, kept when flipping between buffers. */
    selection: number | null;
    setSelection: (address: number | null) => void;
}) {
    const t = useTranslation();
    const [ready, setReady] = useState(demo);
    const {
        pending,
        status,
        setStatus,
        preview,
        previewError,
        saving,
        openImage,
        openDropped,
        confirmPreview,
        cancelPreview,
        startSave,
        saveImage,
    } = useImageFiles({
        demo: demo ? demoImage : null,
        chip,
        region,
        setBuffers,
        setActive,
    });
    const openButton = useRef<HTMLButtonElement>(null);
    const saveButton = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        if (demo) return;
        let current = true;
        listBuffers()
            .then((list) => {
                if (current)
                    setBuffers((existing) => ({
                        ...list,
                        dump: existing.dump ?? list.dump,
                    }));
            })
            .catch((reason) => {
                if (current)
                    setStatus({ error: true, message: String(reason) });
            })
            .finally(() => {
                if (current) setReady(true);
            });

        const unlisten = listenFileActions((payload) => {
            if (payload === "open-image") openButton.current?.click();
            if (payload === "save-image") saveButton.current?.click();
        });
        unlisten.catch((reason) => {
            if (current) setStatus({ error: true, message: String(reason) });
        });
        return () => {
            current = false;
            void unlisten.then(
                (dispose) => dispose(),
                () => {},
            );
        };
    }, [demo, setBuffers, setStatus]);

    // Each region keeps its last image: switching between the code memory
    // and the EEPROM shows it again.
    const shownRegion = useRef(region);
    useEffect(() => {
        if (demo || !ready || shownRegion.current === region) return;
        shownRegion.current = region;
        let current = true;
        showRegionImage(region)
            .then((image) => {
                if (current && image)
                    setBuffers((existing) =>
                        existing.image?.id === image.id &&
                        existing.image.revision === image.revision
                            ? existing
                            : { ...existing, image },
                    );
            })
            .catch((reason) => {
                if (current)
                    setStatus({ error: true, message: String(reason) });
            });
        return () => {
            current = false;
        };
    }, [demo, ready, region, setBuffers, setStatus]);

    const blocked =
        !ready || pending || modalOpen || preview !== null || saving !== null;
    const dragging = useImageDrop({
        demo,
        blocked,
        onDrop: openDropped,
        onError: (message) => setStatus({ error: true, message }),
    });
    useImperativeHandle(ref, () => ({
        openImage: (onLoaded) => {
            if (!blocked) openImage(onLoaded);
        },
    }));
    const comparing = useComparison(demo, buffers, chip);
    const comparison = comparing.comparison;
    const navigation = useBufferNavigation({
        buffers,
        buffer,
        setActive,
        selection,
        setSelection,
        shortcutsEnabled:
            comparison !== null && comparison.runs > 0 && !blocked,
        jump: comparing.jump,
    });
    const fuses = buffer?.region === "fuses";
    const compatibility =
        buffer && chip ? bufferCompatibility(buffer, chip, t, region) : null;
    const padding = buffer && chip ? bufferPadding(buffer, chip, t) : null;

    return (
        <section className="buffer" aria-label={t("buffers.memoryBuffer")}>
            <div className="buffer-toolbar">
                <div className="buffer-toolbar-start">
                    <fieldset
                        className="buffer-switch"
                        aria-label={t("buffers.buffer")}
                    >
                        <button
                            type="button"
                            aria-pressed={buffer?.id === "image"}
                            disabled={!buffers.image}
                            onClick={() => navigation.flip("image")}
                        >
                            {t("buffers.image")}
                        </button>
                        <button
                            type="button"
                            aria-pressed={buffer?.id === "dump"}
                            disabled={!buffers.dump}
                            onClick={() => navigation.flip("dump")}
                        >
                            {t("buffers.chipDump")}
                        </button>
                    </fieldset>
                    {chip && (
                        <RegionSwitch
                            chip={chip}
                            view={region === "data" ? "data" : "code"}
                            disabled={blocked}
                            onView={onView}
                        />
                    )}
                    <CompareButton
                        blockedReason={comparing.blockedReason}
                        disabled={blocked}
                        running={comparing.running}
                        onCompare={() => void comparing.compare()}
                    />
                </div>
                <div className="file-actions">
                    <span
                        className="tooltip-anchor"
                        data-tooltip={t("buffers.openImageShortcut")}
                    >
                        <button
                            type="button"
                            className="secondary"
                            ref={openButton}
                            disabled={blocked}
                            onClick={() => openImage()}
                        >
                            <FolderOpen size={15} aria-hidden="true" />
                            {t("buffers.openImage")}
                        </button>
                    </span>
                    <span
                        className="tooltip-anchor"
                        data-tooltip={
                            demo
                                ? t("buffers.saveIsAvailableInThe")
                                : !buffer
                                  ? t("buffers.openAnImageFirst")
                                  : fuses
                                    ? t("buffers.fuseMapsCannotBeSaved")
                                    : t("buffers.saveTheBufferAsA")
                        }
                    >
                        <button
                            type="button"
                            className="secondary"
                            ref={saveButton}
                            disabled={blocked || demo || !buffer || fuses}
                            onClick={() => buffer && startSave(buffer)}
                        >
                            <FloppyDisk size={15} aria-hidden="true" />
                            {t("buffers.saveAs")}
                        </button>
                    </span>
                </div>
            </div>
            {status && (
                <p
                    className={
                        status.error ? "buffer-warning" : "buffer-message"
                    }
                    role={status.error ? "alert" : "status"}
                >
                    {status.error ? (
                        <Warning size={14} aria-hidden="true" />
                    ) : (
                        <Info size={14} aria-hidden="true" />
                    )}
                    {t(status.message)}
                </p>
            )}
            {comparing.error && (
                <p className="buffer-warning" role="alert">
                    <Warning size={14} aria-hidden="true" />
                    {t(comparing.error)}
                </p>
            )}
            {comparing.stale && (
                <p className="buffer-message" role="status">
                    <Info size={14} aria-hidden="true" />
                    {t("buffers.compareStale")}
                </p>
            )}
            {buffer ? (
                <>
                    <BufferHeader buffer={buffer} />
                    {compatibility && (
                        <p className="buffer-warning" role="status">
                            <Warning size={14} aria-hidden="true" />
                            {compatibility}
                        </p>
                    )}
                    {!compatibility && padding && (
                        <p className="buffer-message" role="status">
                            <Info size={14} aria-hidden="true" />
                            {padding}
                        </p>
                    )}
                    {comparison && (
                        <CompareBar
                            demo={demo}
                            buffer={buffer}
                            summary={comparison}
                            selection={selection}
                            notice={comparing.notice}
                            onJump={(forward) => void navigation.step(forward)}
                        />
                    )}
                    <HexView
                        key={`${buffer.id}-${buffer.revision}`}
                        buffer={buffer}
                        demo={demo}
                        comparison={comparison}
                        selection={selection}
                        reveal={navigation.reveal}
                        onSelect={navigation.select}
                        onTopAddress={navigation.onTopAddress}
                    />
                </>
            ) : ready && hasBlankField(chip) ? (
                <BlankField
                    key={`${chip.name}-${region}`}
                    size={regionBytes(chip, region)}
                    value={chip.blankValue}
                    title={t("buffers.noImageLoaded")}
                    detail={t(
                        region === "data" ? "buffers.eeprom" : "buffers.code",
                    )}
                    demo={demo}
                    selection={selection}
                    reveal={navigation.reveal}
                    onSelect={navigation.select}
                    onTopAddress={navigation.onTopAddress}
                />
            ) : (
                <div className="empty-state">
                    {ready ? (
                        <>
                            <FileDashed
                                size={40}
                                weight="thin"
                                aria-hidden="true"
                            />
                            <strong>{t("buffers.noImageLoaded")}</strong>
                            <p>{t("buffers.openABinOrJedec")}</p>
                            <button
                                type="button"
                                className="secondary"
                                disabled={blocked}
                                onClick={() => openImage()}
                            >
                                {t("buffers.openImage")}
                            </button>
                        </>
                    ) : (
                        <p>{t("buffers.loadingBuffers")}</p>
                    )}
                </div>
            )}
            {dragging && (
                <div className="drop-overlay" aria-hidden="true">
                    <FileArrowDown size={36} weight="thin" />
                    <strong>{t("buffers.dropToOpen")}</strong>
                </div>
            )}
            {preview && (
                <ImportPreviewDialog
                    key={preview.token}
                    preview={preview}
                    chip={chip}
                    region={preview.region}
                    pending={pending}
                    error={previewError}
                    onCancel={cancelPreview}
                    onConfirm={confirmPreview}
                />
            )}
            {saving && (
                <SaveImageDialog
                    buffer={saving}
                    onClose={() => startSave(null)}
                    onSave={saveImage}
                />
            )}
        </section>
    );
}

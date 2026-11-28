import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import BlankField from "../buffers/hex/BlankField";
import type { Reveal } from "../buffers/hex/HexPage";
import SramTestDialog from "./SramTestDialog";
import type { SramEntry } from "./sramCatalog";
import { type RunSramTest, useSramTest } from "./useSramTest";

/** An SRAM as an unread hex field, and the dialog that tests it. */
export default function SramWorkspace({
    sram,
    demo,
    busy,
    connectionMessage,
    firmware,
    testOpen,
    onTest,
    onCloseTest,
}: {
    sram: SramEntry;
    demo: boolean;
    busy: boolean;
    connectionMessage: string | null;
    firmware: string | undefined;
    testOpen: boolean;
    onTest: RunSramTest;
    onCloseTest: () => void;
}) {
    const t = useTranslation();
    const { profile } = sram;
    const test = useSramTest(profile, firmware, onTest);
    const [selection, setSelection] = useState<number | null>(null);
    const [reveal, setReveal] = useState<Reveal | null>(null);

    return (
        <section className="buffer" aria-label={t("buffers.memoryBuffer")}>
            <BlankField
                size={profile.bytes}
                value={0xff}
                title="SRAM"
                detail={t("diagnostics.notRead")}
                demo={demo}
                selection={selection}
                reveal={reveal}
                onSelect={(address, align) => {
                    setSelection(address);
                    if (align)
                        setReveal((last) => ({
                            address,
                            align,
                            nonce: (last?.nonce ?? 0) + 1,
                        }));
                }}
                onTopAddress={() => {}}
            />
            {testOpen && (
                <SramTestDialog
                    profile={profile}
                    test={test}
                    demo={demo}
                    busy={busy}
                    connectionMessage={connectionMessage}
                    onClose={onCloseTest}
                />
            )}
        </section>
    );
}

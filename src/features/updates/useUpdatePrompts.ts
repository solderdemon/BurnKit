import { useEffect, useState } from "react";
import { canUpdate } from "./updateClient";
import {
    checkForUpdates,
    setChecksEnabled,
    useUpdateState,
} from "./updateStore";

// A launch check waits for the window to settle; a long session checks again.
const launchDelay = 3_000;
const recheckInterval = 12 * 60 * 60 * 1000;

/**
 * Asks whether to check for updates on the first launch, then checks at
 * launch and twice a day while the user keeps that on.
 */
export function useUpdatePrompts(demo: boolean) {
    const { checksEnabled } = useUpdateState();
    const [consentOpen, setConsentOpen] = useState(
        () => !demo && canUpdate(demo) && checksEnabled === null,
    );
    const checking = !demo && canUpdate(demo) && checksEnabled === true;

    useEffect(() => {
        if (!checking) return;
        const first = setTimeout(
            () => void checkForUpdates(demo, false),
            launchDelay,
        );
        const repeat = setInterval(
            () => void checkForUpdates(demo, false),
            recheckInterval,
        );
        return () => {
            clearTimeout(first);
            clearInterval(repeat);
        };
    }, [demo, checking]);

    return {
        consentOpen,
        /** Demo mode shows the question only when its control asks for it. */
        showConsent: () => setConsentOpen(true),
        answerConsent(enabled: boolean) {
            setChecksEnabled(enabled, demo);
            setConsentOpen(false);
            if (enabled && demo) void checkForUpdates(demo, false);
        },
    };
}

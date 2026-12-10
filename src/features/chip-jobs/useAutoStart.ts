import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { ContactOutcome } from "../../shared/contracts";

/** Between polls of the socket. */
const pollMillis = 400;
/** Polls in a row with every pin in contact before a chip counts as seated. */
const seatedPolls = 2;

/** Waiting for the chip to come out, or for the next one to go in. */
export type AutoStartPhase = "remove" | "insert";

function probeSocket(chipName: string) {
    return invoke<ContactOutcome>("probe_socket", { chipName });
}

/**
 * Starts the next Program job when a chip is inserted. After each job, and
 * when turned on, it waits for an empty socket first, so a chip is never
 * programmed twice. A chip counts as inserted once every pin has contact
 * on two polls in a row.
 */
export function useAutoStart({
    enabled,
    chipName,
    running,
    canStart,
    onInsert,
}: {
    enabled: boolean;
    chipName: string;
    /** A job runs: the socket is not polled meanwhile. */
    running: boolean;
    canStart: boolean;
    onInsert: () => void;
}) {
    const [phase, setPhase] = useState<AutoStartPhase>("remove");
    const [error, setError] = useState<string | null>(null);
    const latest = useRef({ canStart, onInsert });
    latest.current = { canStart, onInsert };

    // Every job, started here or by hand, is followed by a removal.
    useEffect(() => {
        if (running) setPhase("remove");
    }, [running]);

    useEffect(() => {
        if (!enabled || running) return;
        setError(null);
        let active = true;
        let current: AutoStartPhase = "remove";
        let seated = 0;
        let timer: number | undefined;
        setPhase(current);

        async function poll() {
            let outcome: ContactOutcome;
            try {
                outcome = await probeSocket(chipName);
            } catch (reason) {
                if (!active) return;
                // Another job holds the programmer: try again later.
                if (String(reason) !== "The programmer is busy.") {
                    setError(String(reason));
                    return;
                }
                timer = window.setTimeout(poll, pollMillis);
                return;
            }
            if (!active) return;
            if (outcome === "notAvailable") {
                setError("operations.autoStartUnavailable");
                return;
            }
            if (current === "remove") {
                if (outcome === "emptySocket") {
                    current = "insert";
                    seated = 0;
                    setPhase(current);
                }
            } else if (outcome === "contact") {
                seated += 1;
                if (seated >= seatedPolls && latest.current.canStart) {
                    current = "remove";
                    setPhase(current);
                    latest.current.onInsert();
                }
            } else {
                seated = 0;
            }
            timer = window.setTimeout(poll, pollMillis);
        }

        void poll();
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [enabled, running, chipName]);

    return { phase, error };
}

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { ProgrammerStatus } from "../../shared/contracts";

export function useProgrammerConnection(
    demo: boolean,
    busy: boolean,
    setBusy: (busy: boolean) => void,
    clearObservedId: () => void,
) {
    const [programmer, setProgrammer] = useState<ProgrammerStatus | null>(null);
    const [connectionMessage, setConnectionMessage] = useState("Not connected");
    const awaitingReconnect = useRef(false);
    const firstPoll = useRef(true);

    useEffect(() => {
        if (demo || busy) return;
        let active = true;
        let timer: number;
        async function poll() {
            try {
                const present = await invoke<boolean>("programmer_present");
                if (!active) return;
                if (!present) {
                    awaitingReconnect.current = false;
                    setProgrammer(null);
                    setConnectionMessage("Not connected");
                    clearObservedId();
                } else if (!programmer && !awaitingReconnect.current) {
                    setBusy(true);
                    try {
                        const result =
                            await invoke<ProgrammerStatus>("check_programmer");
                        setProgrammer(result);
                        setConnectionMessage(
                            result.supported
                                ? "Connected"
                                : "Unsupported programmer",
                        );
                    } catch {
                        setConnectionMessage("Programmer not responding");
                    } finally {
                        setBusy(false);
                    }
                }
            } catch {
                // USB enumeration errors do not imply that a connected device vanished.
            }
            if (active) timer = window.setTimeout(poll, 2000);
        }
        timer = window.setTimeout(poll, firstPoll.current ? 0 : 2000);
        firstPoll.current = false;
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [demo, busy, programmer, setBusy, clearObservedId]);

    function resetConnection() {
        awaitingReconnect.current = true;
        setProgrammer(null);
        clearObservedId();
        setConnectionMessage("Connection lost — reconnect the programmer");
    }

    return {
        programmer,
        setProgrammer,
        connectionMessage,
        setConnectionMessage,
        resetConnection,
    };
}

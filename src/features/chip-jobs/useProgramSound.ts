import { useEffect, useRef, useState } from "react";

const preference = "burnkit.programBeep";

export function useProgramSound(state?: "running" | "success" | "error") {
    const [enabled, setEnabled] = useState(
        () => window.localStorage.getItem(preference) === "true",
    );
    const audio = useRef<AudioContext | null>(null);
    const previousState = useRef(state);

    useEffect(() => {
        window.localStorage.setItem(preference, String(enabled));
    }, [enabled]);

    useEffect(() => {
        return () => {
            if (audio.current) void audio.current.close().catch(() => {});
        };
    }, []);

    useEffect(() => {
        const changed = previousState.current !== state;
        previousState.current = state;
        if (!changed || (state !== "success" && state !== "error")) return;
        const context = audio.current;
        if (!enabled || context?.state !== "running") return;
        const start = context.currentTime;
        const tone = context.createOscillator();
        const volume = context.createGain();
        tone.frequency.value = state === "success" ? 880 : 330;
        volume.gain.setValueAtTime(0.09, start);
        volume.gain.exponentialRampToValueAtTime(0.001, start + 0.22);
        tone.connect(volume).connect(context.destination);
        tone.start(start);
        tone.stop(start + 0.22);
        tone.onended = () => {
            tone.disconnect();
            volume.disconnect();
        };
    }, [enabled, state]);

    function prepareSound() {
        if (!enabled || typeof AudioContext === "undefined") return;
        try {
            audio.current ??= new AudioContext();
            void audio.current.resume().catch(() => {});
        } catch {
            // Sound must not prevent programming.
        }
    }

    return { enabled, setEnabled, prepareSound };
}

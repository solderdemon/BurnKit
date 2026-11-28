import type { ZifPlacement } from "../../shared/contracts";
import { partSupport } from "../../shared/supportTiers";
import profiles from "./sramProfiles.json";
import type { SramProfile } from "./sramTest";

// Whether each test profile runs on the given programmer model.
export function sramEntries(model: string) {
    return profiles.map((profile) => ({
        name: `${profile.part}@DIP-${profile.pins}`,
        manufacturer: profile.manufacturer,
        category: "sram" as const,
        badge: "SRAM test",
        support: partSupport(model, profile.profile, "sramTest"),
        profile,
    }));
}

export type SramEntry = ReturnType<typeof sramEntries>[number];

const socketPins = 40;

// DIP SRAM sits directly in the socket with pin 1 at the USB end.
export function sramPlacement(profile: SramProfile): ZifPlacement {
    return {
        socketPins,
        chipPinToSocket: Array.from({ length: profile.pins }, (_, index) =>
            index < profile.pins / 2
                ? index + 1
                : index + 1 + socketPins - profile.pins,
        ),
    };
}

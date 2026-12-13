import type { IcspGuide } from "../../shared/contracts";

// The T48 tables of the library, as the backend returns them.

export const demoI2cEeprom: IcspGuide = {
    title: "24xx I2C EEPROM",
    inCircuitOnly: false,
    wires: [
        { headerPin: 1, signal: "SDA", chipPin: 5, chipSignal: "SDA" },
        { headerPin: 3, signal: "SCL", chipPin: 6, chipSignal: "SCL" },
        { headerPin: 5, signal: "WP", chipPin: 7, chipSignal: "WP" },
        { headerPin: 13, signal: "VCC", chipPin: 8, chipSignal: "VCC" },
        { headerPin: 16, signal: "GND", chipPin: 4, chipSignal: "VSS" },
    ],
    notes: [
        "A0–A2 (pins 1–3) are not driven — set the slave address on the target board.",
    ],
};

export const demoAvr: IcspGuide = {
    title: "AVR SPI ISP (PB3/4/5)",
    inCircuitOnly: false,
    wires: [
        { headerPin: 1, signal: "/RST", chipPin: null, chipSignal: "RST/nRST" },
        { headerPin: 3, signal: "SCK", chipPin: null, chipSignal: "SCK (PB5)" },
        {
            headerPin: 5,
            signal: "MOSI",
            chipPin: null,
            chipSignal: "MOSI (PB3)",
        },
        {
            headerPin: 7,
            signal: "MISO",
            chipPin: null,
            chipSignal: "MISO (PB4)",
        },
        { headerPin: 13, signal: "VCC", chipPin: null, chipSignal: "VCC" },
        { headerPin: 16, signal: "GND", chipPin: null, chipSignal: "GND" },
    ],
    notes: [
        "Generic MCU target — connect by signal name; pin numbers vary by device and package.",
        "No pull resistor on RST or SCK, no clamping diode on MOSI, no decoupling capacitor on MISO.",
    ],
};

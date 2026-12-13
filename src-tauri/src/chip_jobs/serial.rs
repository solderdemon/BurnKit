//! Serial numbers written into the image of each programmed chip.

use minipro_core::batch::{SerialChecksum, SerialConfig, SerialEndian, SerialFormat, patch_serial};
use serde::{Deserialize, Serialize};

use crate::jobs::{JobOperation, JobRequest, MemoryRegion};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// The value as binary, `width` bytes.
    Bin,
    /// Zero-padded decimal ASCII, `width` digits and a NUL.
    Ascii,
    /// Packed decimal, `width` digits.
    Bcd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Checksum {
    None,
    Xor,
    Crc8,
}

/// The serial number of one Program job and where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPatch {
    pub value: u64,
    /// The offset in the region's image.
    pub address: usize,
    /// Bytes for `bin`, decimal digits for `ascii` and `bcd`.
    pub width: usize,
    pub format: Format,
    /// Byte order of `bin`.
    pub little_endian: bool,
    pub checksum: Checksum,
}

impl SerialPatch {
    fn config(&self) -> SerialConfig {
        SerialConfig {
            start: self.value,
            address: self.address,
            width: self.width,
            format: match self.format {
                Format::Bin => SerialFormat::Bin,
                Format::Ascii => SerialFormat::Ascii,
                Format::Bcd => SerialFormat::Bcd,
            },
            endian: if self.little_endian {
                SerialEndian::Little
            } else {
                SerialEndian::Big
            },
            step: 1,
            checksum: match self.checksum {
                Checksum::None => SerialChecksum::None,
                Checksum::Xor => SerialChecksum::Xor,
                Checksum::Crc8 => SerialChecksum::Crc8,
            },
        }
    }

    /// The serial as the result and the history show it.
    pub fn label(&self) -> String {
        match self.format {
            Format::Bin => format!("0x{:0width$X}", self.value, width = self.width * 2),
            Format::Ascii | Format::Bcd => {
                format!("{:0width$}", self.value, width = self.width)
            }
        }
    }
}

/// A serial number goes only with Program, into a code or EEPROM image,
/// and must fit its width: a decimal one is never cut short.
pub fn validate(request: &JobRequest) -> Result<(), &'static str> {
    let Some(serial) = &request.serial else {
        return Ok(());
    };
    if request.operation != JobOperation::Program {
        return Err("A serial number only applies to programming.");
    }
    if request.region == MemoryRegion::Fuses {
        return Err("A fuse map cannot hold a serial number.");
    }
    let fits = match serial.format {
        Format::Bin => {
            matches!(serial.width, 1 | 2 | 4 | 8) && serial.value <= serial.config().max_value()
        }
        Format::Ascii | Format::Bcd => {
            (1..=19).contains(&serial.width) && serial.value < 10u64.pow(serial.width as u32)
        }
    };
    if !fits {
        return Err("The serial number does not fit its width.");
    }
    Ok(())
}

/// The image with `serial` written into a copy of it.
pub fn patch(image: &[u8], serial: &SerialPatch) -> Result<Vec<u8>, String> {
    let mut bytes = image.to_vec();
    patch_serial(&mut bytes, &serial.config(), 1).map_err(|_| {
        format!(
            "The serial number at 0x{:X} does not fit in the image.",
            serial.address
        )
    })?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serial(format: Format, width: usize, value: u64) -> SerialPatch {
        SerialPatch {
            value,
            address: 2,
            width,
            format,
            little_endian: true,
            checksum: Checksum::None,
        }
    }

    #[test]
    fn serials_are_written_into_a_copy() {
        let image = [0xFF; 8];
        assert_eq!(
            patch(&image, &serial(Format::Bin, 2, 0x1234)).unwrap(),
            [0xFF, 0xFF, 0x34, 0x12, 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            patch(&image, &serial(Format::Ascii, 3, 7)).unwrap(),
            [0xFF, 0xFF, b'0', b'0', b'7', 0, 0xFF, 0xFF]
        );
        let xor = SerialPatch {
            checksum: Checksum::Xor,
            little_endian: false,
            ..serial(Format::Bin, 2, 0x1234)
        };
        assert_eq!(
            patch(&image, &xor).unwrap()[2..5],
            [0x12, 0x34, 0x12 ^ 0x34]
        );
        assert_eq!(
            patch(&image, &serial(Format::Bin, 8, 1)).unwrap_err(),
            "The serial number at 0x2 does not fit in the image."
        );
    }

    #[test]
    fn requests_with_a_serial_must_program_a_memory_and_fit_its_width() {
        let request = |operation, region, serial| JobRequest {
            operation,
            chip_name: "SST39SF040".into(),
            connection: crate::jobs::ConnectionMethod::Zif,
            icsp_power: false,
            region,
            image: None,
            confirmed: true,
            passes: None,
            program: None,
            config: None,
            serial: Some(serial),
        };
        let code = MemoryRegion::Code;
        assert_eq!(
            validate(&request(
                JobOperation::Program,
                code,
                serial(Format::Bin, 2, 0xFFFF)
            )),
            Ok(())
        );
        assert_eq!(
            validate(&request(
                JobOperation::Verify,
                code,
                serial(Format::Bin, 2, 1)
            )),
            Err("A serial number only applies to programming.")
        );
        assert_eq!(
            validate(&request(
                JobOperation::Program,
                MemoryRegion::Fuses,
                serial(Format::Bin, 2, 1)
            )),
            Err("A fuse map cannot hold a serial number.")
        );
        for wide in [
            serial(Format::Bin, 2, 0x1_0000),
            serial(Format::Bin, 3, 1),
            serial(Format::Ascii, 3, 1000),
        ] {
            assert_eq!(
                validate(&request(JobOperation::Program, code, wide)),
                Err("The serial number does not fit its width.")
            );
        }
    }

    #[test]
    fn labels_follow_the_format() {
        assert_eq!(serial(Format::Bin, 2, 0x1A).label(), "0x001A");
        assert_eq!(serial(Format::Bcd, 5, 42).label(), "00042");
    }
}

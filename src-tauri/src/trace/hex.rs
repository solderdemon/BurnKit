//! Hex text forms of the byte fields in a trace.

use std::fmt::Write;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// Lowercase hex, two digits per byte, no separators.
pub fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub fn decode(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) {
        return Err(format!("odd-length hex string \"{text}\""));
    }
    (0..text.len())
        .step_by(2)
        .map(|at| {
            text.get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .ok_or_else(|| format!("invalid hex string \"{text}\""))
        })
        .collect()
}

/// Bytes written as a lowercase hex string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hex(pub Vec<u8>);

impl Serialize for Hex {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode(&text).map(Hex).map_err(D::Error::custom)
    }
}

/// A USB endpoint address written as `"0x81"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint(pub u8);

impl Serialize for Endpoint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{:#04x}", self.0))
    }
}

impl<'de> Deserialize<'de> for Endpoint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.strip_prefix("0x")
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            .map(Endpoint)
            .ok_or_else(|| D::Error::custom(format!("invalid endpoint \"{text}\"")))
    }
}

/// A CRC-32 (IEEE, as `crc32fast` computes it) written as eight uppercase
/// hex digits, the form BurnKit shows for buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crc32(pub u32);

impl Crc32 {
    pub fn of(bytes: &[u8]) -> Self {
        Self(crc32fast::hash(bytes))
    }
}

impl Serialize for Crc32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{:08X}", self.0))
    }
}

impl<'de> Deserialize<'de> for Crc32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        u32::from_str_radix(&text, 16)
            .ok()
            .filter(|_| text.len() == 8)
            .map(Crc32)
            .ok_or_else(|| D::Error::custom(format!("invalid CRC-32 \"{text}\"")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_and_rejects_bad_input() {
        let bytes = vec![0x00, 0x0d, 0xa5, 0xff];
        assert_eq!(encode(&bytes), "000da5ff");
        assert_eq!(decode("000da5ff").unwrap(), bytes);
        assert_eq!(decode("").unwrap(), Vec::<u8>::new());
        assert!(decode("abc").is_err());
        assert!(decode("zz").is_err());
        assert_eq!(serde_json::to_string(&Endpoint(0x81)).unwrap(), "\"0x81\"");
        assert_eq!(serde_json::to_string(&Endpoint(0x01)).unwrap(), "\"0x01\"");
        assert_eq!(
            serde_json::from_str::<Endpoint>("\"0x82\"").unwrap(),
            Endpoint(0x82)
        );
        assert_eq!(
            serde_json::to_string(&Crc32(0xd743a794)).unwrap(),
            "\"D743A794\""
        );
    }
}

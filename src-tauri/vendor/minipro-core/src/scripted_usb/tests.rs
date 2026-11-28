//! End-to-end tests of the scripted transport against the real protocol
//! code. Every canned reply here is derived from reading the parsers in
//! `protocol/tl866iiplus.rs` (shared by the T48), not from hardware
//! captures.

use std::time::{Duration, Instant};

use super::*;
use crate::{
    device::{ProgrammerModel, ProgrammerStatus},
    usb::{Transfer, TransferKind, UsbDevice, UsbObserver, T76_PID, TL866II_PID},
    MiniproHandle,
};

const CMD_GET_INFO: u8 = 0x00;

/// A system-info reply in the layout `get_system_info` parses for the
/// T48/T56/T76: firmware minor at [4], major at [5], device type at [6],
/// device code at [24..32], serial number at [32..56].
fn system_info(device_type: u8, fw_major: u8, fw_minor: u8) -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[4] = fw_minor;
    reply[5] = fw_major;
    reply[6] = device_type;
    reply[24..32].copy_from_slice(b"SCRIPTED");
    reply[32..44].copy_from_slice(b"TEST-SERIAL1");
    reply
}

/// T48 (device type 7) on firmware 00.1.39, the version BurnKit is tested with.
fn t48_system_info() -> Vec<u8> {
    system_info(7, 1, 39)
}

fn open_t48(transport: &ScriptedTransport) -> MiniproHandle {
    transport.queue(EP_CMD_IN, t48_system_info());
    MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).expect("open scripted T48")
}

#[test]
fn t48_open_detects_model_and_firmware() {
    let transport = ScriptedTransport::new();
    let handle = open_t48(&transport);

    assert_eq!(handle.info.model, ProgrammerModel::T48);
    assert_eq!(handle.info.status, ProgrammerStatus::Normal);
    assert_eq!(handle.info.firmware, 0x0127);
    assert_eq!(handle.info.firmware_str, "00.1.39");
    assert_eq!(handle.info.device_code, "SCRIPTED");
    assert_eq!(handle.info.serial_number, "TEST-SERIAL1");
    assert!(handle.usb.is_scripted());

    assert_eq!(
        transport.sent(),
        vec![Packet {
            endpoint: EP_CMD_OUT,
            data: vec![CMD_GET_INFO, 0, 0, 0, 0],
        }]
    );
    assert_eq!(
        transport.reads(),
        vec![ReadRequest {
            endpoint: EP_CMD_IN,
            len: 80,
            probe: false,
        }]
    );
    assert!(transport.failures().is_empty());
}

#[test]
fn t56_and_t76_model_detection() {
    // Minimum firmware from MIN_FIRMWARE_T56 (1.73) and MIN_FIRMWARE_T76 (0.1.17).
    let t56 = ScriptedTransport::new();
    t56.queue(EP_CMD_IN, system_info(6, 1, 73));
    let handle = MiniproHandle::open_with_transport(t56.boxed(), TL866II_PID).unwrap();
    assert_eq!(handle.info.model, ProgrammerModel::T56);
    assert_eq!(handle.info.firmware, 0x0149);

    let t76 = ScriptedTransport::new();
    t76.queue(EP_CMD_IN, system_info(8, 1, 17));
    let handle = MiniproHandle::open_with_transport(t76.boxed(), T76_PID).unwrap();
    assert_eq!(handle.info.model, ProgrammerModel::T76);
    assert_eq!(handle.info.firmware, 0x0111);
    assert_eq!(handle.usb.pid(), T76_PID);

    // Firmware below the T56 floor is rejected exactly as on real USB.
    let old = ScriptedTransport::new();
    old.queue(EP_CMD_IN, system_info(6, 1, 72));
    assert!(matches!(
        MiniproHandle::open_with_transport(old.boxed(), TL866II_PID),
        Err(MiniproError::FirmwareTooOld {
            got: 0x0148,
            need: 0x0149
        })
    ));
}

#[test]
fn unanswered_read_fails_immediately() {
    let transport = ScriptedTransport::new();
    let start = Instant::now();
    let result = MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID);
    assert!(start.elapsed() < Duration::from_secs(1));
    let error = result
        .err()
        .expect("open must fail without a system-info reply");
    assert!(
        error
            .to_string()
            .contains("unexpected 80-byte read on EP 0x81"),
        "{error}"
    );
    assert_eq!(transport.failures().len(), 1);
}

#[test]
fn oversized_reply_is_rejected() {
    let transport = ScriptedTransport::new();
    transport.queue(EP_CMD_IN, vec![0u8; 81]);
    assert!(MiniproHandle::open_with_transport(transport.boxed(), TL866II_PID).is_err());
    assert!(transport.failures()[0].contains("overflows"));
}

#[test]
fn reconnect_refuses_scripted_handle() {
    let transport = ScriptedTransport::new();
    let mut handle = open_t48(&transport);
    transport.clear_log();
    let error = handle.reconnect(false).unwrap_err();
    assert!(error.to_string().contains("scripted transport"), "{error}");
    assert!(handle.usb.is_scripted());
    assert!(transport.sent().is_empty());
}

#[test]
fn probes_use_their_own_queue() {
    let transport = ScriptedTransport::new();
    let usb = UsbDevice::from_transport(transport.boxed(), TL866II_PID);
    transport.queue(EP_CMD_IN, vec![1, 2, 3]);
    assert!(usb.msg_recv_probe(64, Duration::from_millis(10)).is_empty());
    transport.queue_probe(EP_CMD_IN, vec![9]);
    assert_eq!(usb.msg_recv_probe(64, Duration::from_millis(10)), vec![9]);
    assert_eq!(usb.msg_recv(64).unwrap(), vec![1, 2, 3]);
    assert!(transport.failures().is_empty());
}

#[test]
fn payload_routing_matches_endpoint_layout() {
    let data: Vec<u8> = (0..=255).collect();

    // TL866II+: payloads over 64 bytes alternate 64-byte blocks on EP2/EP3.
    let transport = ScriptedTransport::new();
    let usb = UsbDevice::from_transport(transport.boxed(), TL866II_PID);
    usb.write_payload(&data[..128]).unwrap();
    assert_eq!(transport.sent_on(EP_DATA2_OUT), vec![data[..64].to_vec()]);
    assert_eq!(
        transport.sent_on(EP_DATA3_OUT),
        vec![data[64..128].to_vec()]
    );
    let even: Vec<u8> = [&data[0..64], &data[128..192]].concat();
    let odd: Vec<u8> = [&data[64..128], &data[192..256]].concat();
    transport.queue(EP_DATA2_IN, even).queue(EP_DATA3_IN, odd);
    assert_eq!(usb.read_payload(256).unwrap(), data);

    // limit 0 (T48): a single EP2 transfer in each direction.
    usb.write_payload_limit(&data, 0).unwrap();
    assert_eq!(transport.sent_on(EP_DATA2_OUT).last().unwrap(), &data);
    transport.queue(EP_DATA2_IN, data.clone());
    assert_eq!(usb.read_payload_limit(256, 0).unwrap(), data);

    // T76: writes on EP 0x05, reads on EP 0x82, drain probes EP 0x82.
    let transport = ScriptedTransport::new();
    let usb = UsbDevice::from_transport(transport.boxed(), T76_PID);
    usb.write_payload(&data).unwrap();
    assert_eq!(transport.sent_on(EP_T76_DATA_OUT), vec![data.clone()]);
    transport.queue_probe(EP_DATA2_IN, vec![0xAA; 16]);
    usb.drain_read_pipe();
    assert_eq!(transport.pending(), 0);
    transport.queue(EP_DATA2_IN, data.clone());
    assert_eq!(usb.read_payload(256).unwrap(), data);
    assert!(transport.failures().is_empty());
}

/// Collects what a [`UsbObserver`] sees as (endpoint, kind, data, failed).
#[derive(Default)]
struct Collector(std::sync::Mutex<Vec<(u8, TransferKind, Vec<u8>, bool)>>);

impl UsbObserver for Collector {
    fn transfer(&self, transfer: &Transfer<'_>) {
        self.0.lock().unwrap().push((
            transfer.endpoint,
            transfer.kind,
            transfer.data.to_vec(),
            transfer.error.is_some(),
        ));
    }
}

#[test]
fn observer_sees_every_scripted_transfer() {
    let transport = ScriptedTransport::new();
    let collector = std::sync::Arc::new(Collector::default());
    let mut usb = UsbDevice::from_transport(transport.boxed(), TL866II_PID);
    usb.set_observer(Some(collector.clone()));
    transport.queue(EP_CMD_IN, t48_system_info());
    let handle = MiniproHandle::open_with_device(usb).unwrap();
    assert_eq!(handle.info.model, ProgrammerModel::T48);

    let data: Vec<u8> = (0..=255).collect();
    handle.usb.write_payload(&data[..128]).unwrap();
    transport.queue_probe(EP_CMD_IN, vec![7]);
    assert_eq!(handle.usb.msg_recv_probe(64, Duration::from_millis(1)), vec![7]);
    assert!(handle.usb.msg_recv_probe(64, Duration::from_millis(1)).is_empty());
    assert!(handle.usb.read_payload_limit(256, 0).is_err());

    let out = TransferKind::Out;
    let probe = TransferKind::Probe { requested: 64 };
    assert_eq!(
        *collector.0.lock().unwrap(),
        vec![
            (EP_CMD_OUT, out, vec![CMD_GET_INFO, 0, 0, 0, 0], false),
            (EP_CMD_IN, TransferKind::In { requested: 80 }, t48_system_info(), false),
            (EP_DATA2_OUT, out, data[..64].to_vec(), false),
            (EP_DATA3_OUT, out, data[64..128].to_vec(), false),
            (EP_CMD_IN, probe, vec![7], false),
            (EP_CMD_IN, probe, vec![], false),
            (EP_DATA2_IN, TransferKind::In { requested: 256 }, vec![], true),
        ]
    );
}

/// Real operations on a catalog chip from the embedded database.
#[cfg(feature = "bundled-db")]
mod catalog {
    use std::sync::Arc;

    use super::*;
    use crate::{
        database::{find_device, DatabasePaths, DbSource},
        operations,
    };

    const CMD_BEGIN_TRANS: u8 = 0x03;
    const CMD_END_TRANS: u8 = 0x04;
    const CMD_READ_CHIP_ID: u8 = 0x05;
    const CMD_READ_CODE: u8 = 0x0D;
    const CMD_REQUEST_STATUS: u8 = 0x39;

    fn embedded_database() -> DatabasePaths {
        DatabasePaths {
            infoic: DbSource::Embedded(include_bytes!("../../embedded/infoic.xml.gz")),
            logicic: DbSource::Embedded(include_bytes!("../../embedded/logicic.xml.gz")),
            algorithms: None,
        }
    }

    fn le32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    fn le16_at(bytes: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
    }

    #[test]
    fn t48_reads_sst39sf040_through_real_operations() {
        let transport = ScriptedTransport::new();
        let mut handle = open_t48(&transport);
        transport.clear_log();

        let device = find_device(&embedded_database(), "SST39SF040", ProgrammerModel::T48).unwrap();
        assert_eq!(device.chip_id, 0xBFB7);
        let id_len = device.chip_id_bytes_count as usize;
        let size = device.code_memory_size as usize;
        let block = device.read_buffer_size as usize;
        let blocks = size / block;

        // Overcurrent status after begin_transaction: 32 zero bytes means no
        // error and no OVC (error=[0], ovc flag=[12]).
        transport.queue(EP_CMD_IN, vec![0u8; 32]);
        // Chip ID: id type at [0] (1 = big-endian path), ID bytes from [2].
        let mut id_reply = vec![0u8; 32];
        id_reply[0] = 1;
        id_reply[2..2 + id_len].copy_from_slice(&device.chip_id.to_be_bytes()[4 - id_len..]);
        transport.queue(EP_CMD_IN, id_reply);
        // Payload reads: fill each block from the address in the last read command.
        transport.respond_with(|request, sent| {
            if request.endpoint != EP_DATA2_IN {
                return None;
            }
            let command = &sent.iter().rev().find(|p| p.endpoint == EP_CMD_OUT)?.data;
            let address = le32_at(command, 4) as usize;
            Some(
                (0..request.len)
                    .map(|i| ((address + i) % 251) as u8)
                    .collect(),
            )
        });

        handle.begin_transaction(Arc::new(device.clone())).unwrap();
        operations::check_chip_id(&mut handle).unwrap();
        let image = operations::read_chip_buffer(&mut handle, 0x00, None).unwrap();
        handle.end_transaction().unwrap();

        assert_eq!(image.len(), size);
        assert!(image.iter().enumerate().all(|(i, &b)| b == (i % 251) as u8));

        let commands = transport.sent_on(EP_CMD_OUT);
        assert_eq!(commands.len(), 3 + blocks + 1);

        let begin = &commands[0];
        assert_eq!(begin.len(), 64);
        assert_eq!(begin[0], CMD_BEGIN_TRANS);
        assert_eq!(begin[1], device.protocol_id);
        assert_eq!(begin[2], (device.variant & 0xff) as u8);
        assert_eq!(begin[3], 0, "ZIF mode");
        assert_eq!(le32_at(begin, 16), device.code_memory_size);
        assert_eq!(le16_at(begin, 44), device.read_buffer_size);
        assert_eq!(le32_at(begin, 56), device.flags.raw);

        assert_eq!(commands[1], vec![CMD_REQUEST_STATUS, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(commands[2], vec![CMD_READ_CHIP_ID, 0, 0, 0, 0, 0, 0, 0]);
        for (n, command) in commands[3..3 + blocks].iter().enumerate() {
            assert_eq!(command.len(), 8);
            assert_eq!(command[0], CMD_READ_CODE);
            assert_eq!(le16_at(command, 2) as usize, block);
            assert_eq!(le32_at(command, 4) as usize, n * block);
        }
        assert_eq!(
            commands[3 + blocks],
            vec![CMD_END_TRANS, 0, 0, 0, 0, 0, 0, 0]
        );

        // The T48 reads every block over EP2-IN only and never writes payload.
        let reads = transport.reads();
        assert_eq!(
            reads.iter().filter(|r| r.endpoint == EP_DATA2_IN).count(),
            blocks
        );
        assert!(reads
            .iter()
            .filter(|r| r.endpoint == EP_DATA2_IN)
            .all(|r| r.len == block));
        assert!(reads.iter().all(|r| r.endpoint != EP_DATA3_IN));
        assert!(transport.sent_on(EP_DATA2_OUT).is_empty());
        assert!(transport.failures().is_empty());
        assert_eq!(transport.pending(), 0);
    }
}

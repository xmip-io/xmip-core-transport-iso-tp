//! The four ISO-TP protocol control information bytes, and the frames they
//! open.
//!
//! ISO 15765-2 lays a small state machine over CAN's eight-byte frame: a
//! single frame carries a whole short payload, a first frame opens a longer
//! one and consecutive frames continue it, and a flow-control frame is how the
//! receiver paces the sender. The first PCI nibble says which of the four a
//! frame is; the rest of the byte, and sometimes the next, says how long or
//! how far along.

use transport::error::{Result, TransportError, protocol_error};

/// The largest payload the twelve-bit length of a first frame can name.
pub const CLASSIC_CEILING: usize = 4095;

/// A single frame carries at most this, the seven bytes left beside its one
/// PCI byte.
pub const SINGLE_MAX: usize = 7;

/// A first frame carries this many payload bytes beside its two PCI bytes.
pub const FIRST_DATA: usize = 6;

/// A first frame with the length escape carries this many, the four bytes
/// of length having taken the rest.
pub const ESCAPE_DATA: usize = 2;

/// A consecutive frame carries this many payload bytes beside its one PCI byte.
pub const CONSECUTIVE_DATA: usize = 7;

/// What one classical CAN frame carries, and so the room a frame is built in.
const CAN_FRAME: usize = 8;

/// What the low nibble of a flow-control frame says about carrying on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowStatus {
    /// Clear to send: the sender may send the next block.
    Continue,
    /// Wait: the sender holds until another flow control arrives.
    Wait,
    /// The receiver has no room and the transfer is abandoned.
    Overflow,
}

impl FlowStatus {
    /// The low nibble that names this status.
    #[must_use]
    pub const fn nibble(self) -> u8 {
        match self {
            Self::Continue => 0,
            Self::Wait => 1,
            Self::Overflow => 2,
        }
    }
}

/// The status a low nibble names.
impl TryFrom<u8> for FlowStatus {
    type Error = TransportError;

    /// # Errors
    /// A nibble outside the three ISO 15765-2 defines.
    fn try_from(nibble: u8) -> Result<Self> {
        match nibble {
            0 => Ok(Self::Continue),
            1 => Ok(Self::Wait),
            2 => Ok(Self::Overflow),
            other => Err(protocol_error(format!("a flow status of {other}"))),
        }
    }
}

/// One frame read off the bus, told apart by its PCI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pci {
    /// A whole payload, this long.
    Single { data: Vec<u8> },
    /// The opening of a payload of `length` bytes, carrying its first six.
    First { length: usize, data: Vec<u8> },
    /// The `index`th continuation, carrying up to seven bytes.
    Consecutive { index: u8, data: Vec<u8> },
    /// The receiver's pacing: how many frames a block is, and the gap between.
    Flow {
        status: FlowStatus,
        block_size: u8,
        separation: u8,
    },
}

/// The single frame carrying `payload`.
///
/// # Errors
/// A payload over [`SINGLE_MAX`], which does not fit one frame.
pub fn single(payload: &[u8]) -> Result<Vec<u8>> {
    // High nibble 0, low nibble the length.
    let length = u8::try_from(payload.len())
        .ok()
        .filter(|length| usize::from(*length) <= SINGLE_MAX)
        .ok_or_else(|| protocol_error("a single frame carries at most seven bytes"))?;
    let mut frame = Vec::with_capacity(CAN_FRAME);
    frame.push(length);
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// The first frame of a payload of `total` bytes, carrying its opening six.
///
/// The twelve-bit length holds up to [`CLASSIC_CEILING`]; a longer payload
/// takes the 32-bit escape, where the length nibbles are zero and four bytes
/// follow. `escape` says the escape is permitted; without it a payload over
/// the ceiling is refused before a frame is built.
///
/// # Errors
/// A payload short enough for a single frame, one over the ceiling with no
/// escape allowed, or one past the four bytes the escape's length holds.
pub fn first(total: usize, opening: &[u8], escape: bool) -> Result<Vec<u8>> {
    if total <= SINGLE_MAX {
        return Err(protocol_error("a payload that fits a single frame"));
    }
    let mut frame = Vec::with_capacity(CAN_FRAME);
    match u16::try_from(total) {
        // High nibble 1, then the twelve-bit length.
        Ok(short) if usize::from(short) <= CLASSIC_CEILING => {
            frame.extend_from_slice(&(0x1000 | short).to_be_bytes());
        }
        _ if escape => {
            let Ok(long) = u32::try_from(total) else {
                return Err(protocol_error(format!(
                    "a payload of {total} bytes, past the four bytes of the length escape"
                )));
            };
            frame.extend_from_slice(&[0x10, 0x00]);
            frame.extend_from_slice(&long.to_be_bytes());
        }
        _ => {
            return Err(protocol_error(
                "a payload over 4095 bytes without the length escape",
            ));
        }
    }
    frame.extend_from_slice(opening);
    Ok(frame)
}

/// The `index`th consecutive frame carrying `chunk`.
///
/// # Errors
/// A chunk over [`CONSECUTIVE_DATA`], which does not fit one frame.
pub fn consecutive(index: u8, chunk: &[u8]) -> Result<Vec<u8>> {
    if chunk.len() > CONSECUTIVE_DATA {
        return Err(protocol_error(
            "a consecutive frame carries at most seven bytes",
        ));
    }
    let mut frame = Vec::with_capacity(CAN_FRAME);
    // High nibble 2, low nibble the sequence number, wrapping at sixteen.
    frame.push(0x20 | (index & 0x0f));
    frame.extend_from_slice(chunk);
    Ok(frame)
}

/// A flow-control frame.
#[must_use]
pub fn flow(status: FlowStatus, block_size: u8, separation: u8) -> Vec<u8> {
    vec![0x30 | status.nibble(), block_size, separation]
}

/// Read the PCI a frame's bytes open with.
///
/// # Errors
/// A frame too short for its own kind, a PCI type outside the four, or a
/// single or first length that overruns the bytes present.
pub fn parse(bytes: &[u8]) -> Result<Pci> {
    let (&first, rest) = bytes
        .split_first()
        .ok_or_else(|| protocol_error("an empty CAN frame is no ISO-TP frame"))?;
    match first >> 4 {
        0 => parse_single(first, rest),
        1 => parse_first(first, rest),
        2 => Ok(Pci::Consecutive {
            index: first & 0x0f,
            data: rest.to_vec(),
        }),
        3 => parse_flow(first, rest),
        other => Err(protocol_error(format!("a PCI type of {other}"))),
    }
}

/// A single frame: `rest` is what follows its PCI byte, `first`.
fn parse_single(first: u8, rest: &[u8]) -> Result<Pci> {
    let data = rest
        .get(..usize::from(first & 0x0f))
        .ok_or_else(|| protocol_error("a single frame shorter than its length"))?;
    Ok(Pci::Single {
        data: data.to_vec(),
    })
}

/// A first frame: the length's low byte and the opening data follow its
/// PCI byte, `first`, in `rest`.
fn parse_first(first: u8, rest: &[u8]) -> Result<Pci> {
    let (&low, rest) = rest
        .split_first()
        .ok_or_else(|| protocol_error("a first frame with no length"))?;
    let short = usize::from(u16::from_be_bytes([first & 0x0f, low]));
    if short != 0 {
        return Ok(Pci::First {
            length: short,
            data: rest.to_vec(),
        });
    }
    // The 32-bit escape: four length bytes, then the opening data.
    let (long, data) = rest
        .split_first_chunk()
        .ok_or_else(|| protocol_error("a first frame that promises an escape but is short"))?;
    let Ok(length) = usize::try_from(u32::from_be_bytes(*long)) else {
        return Err(protocol_error(
            "a first frame whose length this machine cannot address",
        ));
    };
    Ok(Pci::First {
        length,
        data: data.to_vec(),
    })
}

/// A flow-control frame: its block size and separation time follow its PCI
/// byte, `first`, in `rest`.
fn parse_flow(first: u8, rest: &[u8]) -> Result<Pci> {
    let (&block_size, rest) = rest
        .split_first()
        .ok_or_else(|| protocol_error("a flow-control frame with no block size"))?;
    let &separation = rest
        .first()
        .ok_or_else(|| protocol_error("a flow-control frame with no separation time"))?;
    Ok(Pci::Flow {
        status: FlowStatus::try_from(first & 0x0f)?,
        block_size,
        separation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_frame_carries_a_short_payload_and_parses_back() {
        let frame = single(&[1, 2, 3]).expect("single");
        assert_eq!(frame, [0x03, 1, 2, 3]);
        assert_eq!(
            parse(&frame).expect("pci"),
            Pci::Single {
                data: vec![1, 2, 3]
            }
        );
        assert!(single(&[0; 8]).is_err(), "eight bytes is too many");
    }

    #[test]
    fn a_first_frame_names_its_length_short_and_escaped() {
        let short = first(100, &[0xaa; FIRST_DATA], false).expect("first");
        assert!(short.starts_with(&[0x10, 100]), "{short:02x?}");
        assert_eq!(
            parse(&short).expect("pci"),
            Pci::First {
                length: 100,
                data: vec![0xaa; FIRST_DATA],
            }
        );
        let escaped = first(70_000, &[0xbb; FIRST_DATA], true).expect("escape");
        assert!(escaped.starts_with(&[0x10, 0x00]), "{escaped:02x?}");
        assert_eq!(
            parse(&escaped).expect("pci"),
            Pci::First {
                length: 70_000,
                data: vec![0xbb; FIRST_DATA],
            }
        );
        assert!(first(5, &[], false).is_err(), "fits a single frame");
        assert!(first(9000, &[], false).is_err(), "no escape allowed");
    }

    #[test]
    fn consecutive_and_flow_frames_round_trip() {
        let cf = consecutive(0x13, &[9, 9]).expect("cf");
        assert_eq!(cf.first(), Some(&0x23), "the sequence wraps into four bits");
        assert_eq!(
            parse(&cf).expect("pci"),
            Pci::Consecutive {
                index: 3,
                data: vec![9, 9],
            }
        );
        let fc = flow(FlowStatus::Continue, 8, 20);
        assert_eq!(fc, [0x30, 8, 20]);
        assert_eq!(
            parse(&fc).expect("pci"),
            Pci::Flow {
                status: FlowStatus::Continue,
                block_size: 8,
                separation: 20,
            }
        );
    }

    #[test]
    fn a_frame_of_an_unknown_type_is_refused() {
        assert!(parse(&[0x40]).is_err(), "type four does not exist");
        assert!(parse(&[]).is_err(), "an empty frame is nothing");
        assert!(parse(&[0x07, 1, 2]).is_err(), "a single frame that lies");
        assert!(parse(&[0x11]).is_err(), "a first frame with no length byte");
        assert!(FlowStatus::try_from(9).is_err(), "no such flow status");
    }
}

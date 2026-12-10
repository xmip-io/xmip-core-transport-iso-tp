//! The response framing every diagnostic service over ISO-TP shares, ISO
//! 14229-1 (UDS) and ISO 15031-5 (OBD-II) alike: a positive response echoes
//! the service identifier, an OBD-II mode included, with `0x40` added; a
//! negative one is `0x7f`, the identifier, and a code that says why. Both
//! ride on this crate, so the framing is placed here once.

/// What a positive response adds to the service identifier.
pub const POSITIVE: u8 = 0x40;
/// The first byte of every negative response.
pub const NEGATIVE: u8 = 0x7f;

/// The negative response codes an ECU answers with (ISO 14229-1, Annex
/// A.1); ISO 15031-5 uses the same numbers.
pub mod code {
    /// The service, or the OBD-II mode, is not one the ECU offers.
    pub const SERVICE_NOT_SUPPORTED: u8 = 0x11;
    /// The sub-function is not one the service offers.
    pub const SUB_FUNCTION_NOT_SUPPORTED: u8 = 0x12;
    /// The request is the wrong length or shape.
    pub const INCORRECT_MESSAGE_LENGTH: u8 = 0x13;
    /// The ECU is busy and did not carry the request out: the tester asks
    /// again. What a write whose receive cycle failed is answered with.
    pub const BUSY_REPEAT_REQUEST: u8 = 0x21;
    /// The request came out of order: a transfer with no download open.
    pub const REQUEST_SEQUENCE_ERROR: u8 = 0x24;
    /// A parameter the ECU does not have or take: an unknown identifier or
    /// OBD-II parameter, and what a write whose content the receive cycle
    /// refused is answered with; the tester does not ask again.
    pub const REQUEST_OUT_OF_RANGE: u8 = 0x31;
    /// The tester has not unlocked what it asks for: what a write from a
    /// tester not identified or not permitted is answered with; it does not
    /// ask again.
    pub const SECURITY_ACCESS_DENIED: u8 = 0x33;
    /// A block out of sequence.
    pub const WRONG_BLOCK_SEQUENCE_COUNTER: u8 = 0x73;
    /// The answer takes longer; the tester waits for another.
    pub const RESPONSE_PENDING: u8 = 0x78;
}

/// The negative response refusing `service` with `code`: the three bytes
/// on the wire.
#[must_use]
pub const fn negative(service: u8, code: u8) -> [u8; 3] {
    [NEGATIVE, service, code]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negative_response_is_the_marker_the_service_and_the_code() {
        assert_eq!(
            negative(0x22, code::REQUEST_OUT_OF_RANGE),
            [0x7f, 0x22, 0x31]
        );
    }
}

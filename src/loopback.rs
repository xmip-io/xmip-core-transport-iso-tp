//! Both ends of one ISO-TP session on this machine (ADR-0051): a tester and
//! an ECU, two nodes on a fresh simulated bus per round, the ECU on the far
//! end collecting one message. Apart from the transport since 2026-09-24, when
//! lib.rs outgrew the file gate, as the loopbacks of UDS, OBD-II and J1939
//! already are.
//!
//! The session is CAN's, [`can_bus::loopback::Session`]: its near node is
//! the tester and its far node the ECU, and UDS and OBD-II, which ride on
//! ISO-TP, stand the same pair up for their own rounds. It was this crate's
//! until 2026-09-25, when J1939 was found standing up the same pair under
//! other names; the sessions a loopback has stood up and not yet taken are
//! the capability's [`transport::standing::Standing`].

use std::sync::Arc;
use std::time::Duration;

use can_bus::loopback::Session;
use transport::ArrivalIdentity;
use transport::Configured;
use transport::error::Result;
use transport::loopback::{FarEnd, LOOPBACK_TIMEOUT, Loopback};

use crate::frame::FlowStatus;
use crate::{ECU_ID, IsoTpTransport, TESTER_ID};

impl IsoTpTransport {
    /// Both ends on this machine: a tester whose far end is an ECU, the two
    /// nodes on a fresh simulated bus per round, the loopback timeout on
    /// both. The bus this instance itself holds carries nothing;
    /// every round stands up its own.
    #[must_use]
    pub fn loopback() -> Self {
        Self::idle(TESTER_ID)
    }

    /// A node at `id` alone on a simulated bus, the loopback timeout on it:
    /// what a loopback instance holds while every round stands up its own
    /// pair, here and in the protocols riding on ISO-TP.
    #[must_use]
    pub fn idle(id: u32) -> Self {
        Self::on_node(can_bus::simulated("loopback"), id).timing_out_after(LOOPBACK_TIMEOUT)
    }

    /// The tester's end of the session at `address`.
    fn tester(&self, address: &str) -> Result<Self> {
        let session = self.standing.session(address)?;
        Ok(Self::on_node(session.near, TESTER_ID)
            .paced(self.pacing)
            .timing_out_after(self.timeout))
    }
}

impl Loopback for IsoTpTransport {
    fn arrival_identity(&self) -> ArrivalIdentity {
        ArrivalIdentity::Named(&[context::property::CAN_IDENTIFIER])
    }

    /// [`CLASSIC_CEILING`] unless the escape is allowed: the fact ISO 15765-2
    /// states about a first frame's twelve-bit length.
    ///
    /// [`CLASSIC_CEILING`]: crate::frame::CLASSIC_CEILING
    fn ceiling(&self) -> Option<usize> {
        Some(self.ceiling())
    }

    /// An ECU waiting to collect its one message. It owns the session: the
    /// address is forgotten once the message is taken.
    fn far_end(&self) -> Result<Box<dyn FarEnd>> {
        let session = Session::fresh();
        let ecu = Self::on_node(Arc::clone(&session.far), ECU_ID)
            .paced(self.pacing)
            .timing_out_after(self.timeout);
        let address = self.standing.stand("isotp", session);
        Ok(self.standing.far_end(address, move || ecu.collect()))
    }

    fn send_to(&self, address: &str, payload: &[u8]) -> Result<()> {
        self.tester(address)?.deliver(payload)
    }

    /// No socket to poke. A flow-control frame is what no session opens
    /// with, so an ECU whose tester was refused reads it and is judged now
    /// rather than at its deadline. A poke that fails changes nothing: the
    /// ECU is then judged at its deadline, as it would be without one.
    fn unblock(&self, address: &str) {
        if let Ok(tester) = self.tester(address) {
            drop(tester.transmit_flow(FlowStatus::Continue));
        }
    }
}

/// Two ends on one fresh simulated bus, on this thread: the near node at
/// `near_id`, the far one at `far_id`, each waiting `timeout`. What one
/// sends sits on the bus until the other reads it, so a test of a protocol
/// riding on ISO-TP asks and answers in turn with no second thread.
#[must_use]
pub fn pair(near_id: u32, far_id: u32, timeout: Duration) -> (IsoTpTransport, IsoTpTransport) {
    let Session { near, far } = Session::fresh();
    (
        IsoTpTransport::on_node(near, near_id).timing_out_after(timeout),
        IsoTpTransport::on_node(far, far_id).timing_out_after(timeout),
    )
}

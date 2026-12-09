//! How an ISO-TP end is configured: the CAN interface as the address, the
//! identifier and the pacing as its settings, which the declaration holds
//! (`declaration.rs`).

use std::sync::Arc;

use can_bus::Bus;
use transport::Configured;
use transport::error::{Result, protocol_error};
use xcore::settings::{Read, Settings};

use crate::{IsoTpTransport, Pacing, declaration};

impl Configured for IsoTpTransport {
    const SETTINGS: &'static Settings = declaration::SETTINGS;
    const SCHEMES: &'static [&'static str] = declaration::SCHEMES;

    fn timeout_kept(&mut self) -> Option<&mut dyn transport::configured::TimeoutKept> {
        Some(&mut self.timeout)
    }

    fn configured(address: &str, settings: &Read) -> Result<Self> {
        Self::on(can_bus::open_bus(address)?, settings)
    }
}

impl IsoTpTransport {
    /// This end on `bus`, both directions on the one node, as the settings
    /// read say.
    ///
    /// # Errors
    /// A setting outside the range its declaration holds it to.
    pub(crate) fn on(bus: Arc<dyn Bus>, settings: &Read) -> Result<Self> {
        let byte = |name: &str| -> Result<Option<u8>> {
            match settings.optional_integer(name).map(u8::try_from) {
                None => Ok(None),
                Some(Ok(byte)) => Ok(Some(byte)),
                // The conversion's error says no more than that it is out of
                // range.
                Some(Err(_)) => Err(protocol_error(format!("{name} is outside 0 to 255"))),
            }
        };
        let id = settings.integer("id");
        let Ok(id) = u32::try_from(id) else {
            return Err(protocol_error(format!("id {id} is out of range")));
        };
        let unpaced = Pacing::default();
        let pacing = Pacing {
            block_size: byte("block_size")?.unwrap_or(unpaced.block_size),
            separation: byte("separation")?.unwrap_or(unpaced.separation),
            escape: settings
                .optional_boolean("escape")
                .unwrap_or(unpaced.escape),
        };
        Ok(Self::on_node(bus, id).paced(pacing))
    }
}

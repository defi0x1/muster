//! The communicator is an agent session the broker hosts (ADR-003), not broker code. The broker
//! hands it chat lines through this trait; it answers with `Broker::post_message`.

use crate::Broker;

pub trait Communicator: Send + Sync + 'static {
    /// A line for the communicator: from the person (`from` = "You") or from a session.
    fn hear(&self, broker: Broker, from: String, text: String);
}

/// Used until the real communicator is added.
pub struct StubCommunicator;

impl Communicator for StubCommunicator {
    fn hear(&self, broker: Broker, from: String, _text: String) {
        tokio::spawn(async move {
            broker
                .post_message("communicator", &from, "The communicator is not running yet")
                .await;
        });
    }
}

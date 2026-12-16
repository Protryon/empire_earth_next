//! Gate placement uses the player in the order, so AI players need no borrowed slot.

use crate::netmsg::bodies::Record;
use crate::world::game_hooks::GameWorld;

pub(crate) fn build_gate(owner: &dyn GameWorld, _sender: u64, record: &Record<'_>) {
    record.gate_order().apply(owner);
}

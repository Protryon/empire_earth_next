//! The lobby protocol: every JSON body and event either side reads, and the relay's binary frames.

use ee_lobby_api as api;
use ee_lobby_api::relay::{Channel, Control, Frame};
use ee_lobby_api::Validate;
use serde::{de::DeserializeOwned, Serialize};

/// `data` as a `T`: what reads writes JSON that reads to the same.
fn trip<T: DeserializeOwned + Serialize + PartialEq>(data: &[u8]) -> Option<T> {
    let value: T = serde_json::from_slice(data).ok()?;
    let name = std::any::type_name::<T>();
    let text = serde_json::to_vec(&value).unwrap_or_else(|e| panic!("{name} does not write: {e}"));
    let again: T = serde_json::from_slice(&text).unwrap_or_else(|e| panic!("{name} does not read back: {e}"));
    assert!(again == value, "{name}: a second trip");
    Some(value)
}

/// The same for a request body, whose constraints must be checkable.
fn request<T: DeserializeOwned + Serialize + PartialEq + Validate>(data: &[u8]) {
    if let Some(value) = trip::<T>(data) {
        let _ = value.validate().map_err(|e| e.to_string());
    }
}

/// One JSON text as every type of the protocol.
pub fn json(data: &[u8]) {
    trip::<api::Event>(data);
    trip::<api::ServerInfo>(data);
    trip::<api::Problem>(data);
    trip::<api::Session>(data);
    trip::<api::SignIn>(data);
    trip::<api::Room>(data);
    trip::<api::JoinRoom>(data);
    trip::<api::GameSummary>(data);
    trip::<api::JoinGame>(data);
    trip::<api::Launch>(data);
    trip::<api::LanSession>(data);
    trip::<Control>(data);
    request::<api::CreateAccount>(data);
    request::<api::UpdateAccount>(data);
    request::<api::RequestPasswordReset>(data);
    request::<api::ResetPassword>(data);
    request::<api::CreateRoom>(data);
    request::<api::ChatText>(data);
    request::<api::Report>(data);
    request::<api::CreateGame>(data);
    request::<api::GameChatText>(data);
    request::<api::LanJoin>(data);
    if let (Some(mut staging), Some(patch)) = (trip::<api::Staging>(data), trip::<api::SlotPatch>(data)) {
        for slot in &mut staging.slots {
            patch.apply(slot);
        }
    }
    if let Some(config) = trip::<api::LobbyConfig>(data) {
        let _ = config.settings().map_err(|e| e.to_string());
    }
    // a merge patch over itself gives an object without nulls (RFC 7396)
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(data) {
        let mut target = serde_json::Value::Null;
        api::patch::merge_patch(&mut target, &value);
        let once = target.clone();
        api::patch::merge_patch(&mut target, &value);
        assert_eq!(target, once, "a merge patch twice");
    }
}

/// A relay frame: what decodes encodes to the same bytes.
pub fn relay_frame(data: &[u8]) {
    let Ok(frame) = Frame::decode(data) else { return };
    assert_eq!(frame.encode().as_deref(), Ok(data), "the same bytes");
    if let Ok(message) = frame.control_message() {
        assert_eq!(frame.channel, Channel::Control);
        assert_eq!(Frame::control(frame.peer, message).control_message(), Ok(message));
    }
}

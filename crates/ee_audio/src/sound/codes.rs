//! The original engine's error numbers, as the recorded sessions have them. The game itself has only the error types.

use crate::mixer::MixerRefusal;
use crate::sound::conductor::ConductorError;
use crate::sound::manager::SoundError;
use crate::sound::mixers::MixerError;

/// `kErrorOK`.
pub const OK: i32 = 0;
/// `kErrorBeyondEnd`: `GetMixer` past the last mixer (here a `None`).
pub const BEYOND_END: i32 = 10;
/// `kErrorNotFound`.
const NOT_FOUND: i32 = 3;
/// `kErrorBusy`.
const BUSY: i32 = 5;
/// `kErrorFailed`.
const FAILED: i32 = 9;

/// An error that had a number.
pub trait Code {
    fn code(self) -> i32;
}

impl Code for MixerRefusal {
    fn code(self) -> i32 {
        match self {
            Self::ChannelBusy => 2,
            Self::NoSample => 3,
            Self::ChannelPlaying => 5,
            Self::BadParameter => 10,
            Self::SampleOnOtherChannel => 13,
            Self::Recorded(code) => code,
        }
    }
}

impl Code for MixerError {
    fn code(self) -> i32 {
        match self {
            Self::NotFound | Self::ModuleWalk => NOT_FOUND,
            Self::Failed | Self::Invalid => FAILED,
        }
    }
}

impl Code for ConductorError {
    fn code(self) -> i32 {
        match self {
            Self::Music => 1,
            Self::NotFound => NOT_FOUND,
            Self::Busy => BUSY,
            Self::Secondary | Self::Invalid => FAILED,
        }
    }
}

impl Code for SoundError {
    fn code(self) -> i32 {
        match self {
            Self::Failed | Self::Invalid => FAILED,
            Self::NoCategory => -1,
            Self::Mixer(refusal) => refusal.code(),
        }
    }
}

/// A result as the engine's number.
pub fn result_code<T>(r: Result<T, impl Code>) -> i32 {
    r.map_or_else(Code::code, |_| OK)
}

/// The recorded mixer's answer to a call.
pub fn mixer_result(code: i32) -> Result<(), MixerRefusal> {
    match code {
        OK => Ok(()),
        code => Err(MixerRefusal::Recorded(code)),
    }
}

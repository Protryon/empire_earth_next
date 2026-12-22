//! Debug sound controls for the first selected unit. Form 22 adjusts ten
//! sound levels and shows each changed level beside its slider.
//! Numeric events are accepted for queued controls and replay.

pub const EE_SCREENS_DSU_ADJUST: u32 = 0x1601;
/// The last kind's event (`EE_SCREENS_DSU_ADJUST + 9`).
pub const EE_SCREENS_DSU_ADJUST_LAST: u32 = 0x160a;
/// The close button (`EEDSUIHideDebugSoundPanel`): the top form popped.
pub const EE_SCREENS_DSU_HIDE: u32 = 0x160b;

/// Slider order matches the ten controls of form 22.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    AcknowledgeOne,
    AcknowledgeTwo,
    Creation,
    Death,
    SelectionOne,
    SelectionTwo,
    FirstModelStart,
    SecondModelStart,
    FirstModelEnd,
    SecondModelEnd,
}

impl Slider {
    pub const ALL: [Self; 10] = [
        Self::AcknowledgeOne,
        Self::AcknowledgeTwo,
        Self::Creation,
        Self::Death,
        Self::SelectionOne,
        Self::SelectionTwo,
        Self::FirstModelStart,
        Self::SecondModelStart,
        Self::FirstModelEnd,
        Self::SecondModelEnd,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Adjust { slider: Slider, range: Option<i32> },
    Close,
}

impl Command {
    /// A queued control event can lack a slider source.
    pub fn decode(event: u32, range: Option<i32>) -> Option<Self> {
        match event {
            EE_SCREENS_DSU_HIDE => Some(Self::Close),
            EE_SCREENS_DSU_ADJUST..=EE_SCREENS_DSU_ADJUST_LAST => {
                Some(Self::Adjust { slider: Slider::ALL[(event - EE_SCREENS_DSU_ADJUST) as usize], range })
            }
            _ => None,
        }
    }
}

/// The numeric text labels of form 22, in slider order. Until a sound has been
/// adjusted its value label displays the same localized string as the name.
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub struct Values(pub [Option<u8>; 10]);

impl Values {
    pub fn set(&mut self, slider: Slider, value: i32) {
        self.0[slider as usize] = u8::try_from(value).ok();
    }
}

/// The calls of the debug sound panel.
pub trait DebugSoundHost {
    /// Keep the first selected unit's matching sound, if available.
    fn select_sound(&mut self, slider: Slider, sim_world: &mut ee_sim::World) -> bool;
    fn set_volume(&mut self, volume: f32, sim_world: &mut ee_sim::World);
    fn show_value(&mut self, slider: Slider, value: i32);
    fn close(&mut self, sim_world: &mut ee_sim::World);
}

/// The debug sound panel's event code for a control event id (107..116 the sliders, 117 the close button), 0 for
/// another form's.
pub fn event_for_control(id: u32) -> u32 {
    match id {
        107..=116 => EE_SCREENS_DSU_ADJUST + (id - 107),
        117 => EE_SCREENS_DSU_HIDE,
        _ => 0,
    }
}

/// Decode queued controls and preserve their ProcessEvent return values.
pub fn dispatch(h: &mut impl DebugSoundHost, event: u32, range: Option<i32>, world: &mut ee_sim::World) -> Option<i32> {
    let command = Command::decode(event, range)?;
    Some(if execute(h, command, world) { 0 } else { 3 })
}

/// The slider runs from loud (0) to quiet (100). A missing sound or slider
/// returns ProcessEvent failure without changing the value label.
pub fn execute(h: &mut impl DebugSoundHost, command: Command, sim_world: &mut ee_sim::World) -> bool {
    match command {
        Command::Close => h.close(sim_world),
        Command::Adjust { slider, range } => {
            if !h.select_sound(slider, sim_world) {
                return false;
            }
            let Some(range) = range else { return false };
            let value = 100i32.wrapping_sub(range);
            h.set_volume(value as f32 * 0.01, sim_world);
            h.show_value(slider, value);
        }
    }
    true
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert_eq!(event_for_control(107), EE_SCREENS_DSU_ADJUST);
        assert_eq!(event_for_control(116), EE_SCREENS_DSU_ADJUST_LAST);
        assert_eq!(event_for_control(117), EE_SCREENS_DSU_HIDE);
        assert_eq!(Command::decode(0, None), None);
        assert_eq!(Command::decode(EE_SCREENS_DSU_HIDE, Some(50)), Some(Command::Close));
        assert_eq!(event_for_control(106), 0);
        assert_eq!(event_for_control(118), 0);
    }
}

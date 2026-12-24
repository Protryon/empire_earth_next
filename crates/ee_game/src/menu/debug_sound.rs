//! Debug sound controls for the first selected unit. Form 22 adjusts ten
//! sound levels and shows each changed level beside its slider.

use ee_sim::ids::SoundObjectHandle;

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
    /// A numbered event has no slider value.
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        match number {
            0x1601..=0x160a => Some(Self::Adjust { slider: Slider::ALL[(number - 0x1601) as usize], range: None }),
            0x160b => Some(Self::Close),
            _ => None,
        }
    }

    /// Its number, for the recorded cases.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Adjust { slider, .. } => 0x1601 + slider as u32,
            Self::Close => 0x160b,
        }
    }

    /// The command of a row of `dbuicontrolevents`.
    #[cfg(test)]
    pub(crate) fn of_control(id: u32, range: Option<i32>) -> Option<Self> {
        match id {
            107..=116 => Some(Self::Adjust { slider: Slider::ALL[(id - 107) as usize], range }),
            117 => Some(Self::Close),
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
    /// The first selected unit's matching sound, if available.
    fn selected_sound(&mut self, slider: Slider, sim_world: &mut ee_sim::World) -> Option<SoundObjectHandle>;
    fn set_volume(&mut self, sound: SoundObjectHandle, volume: f32, sim_world: &mut ee_sim::World);
    fn show_value(&mut self, slider: Slider, value: i32);
    fn close(&mut self, sim_world: &mut ee_sim::World);
}

/// The slider runs from loud (0) to quiet (100). A missing sound or slider
/// returns false without changing the value label.
pub fn execute(h: &mut impl DebugSoundHost, command: Command, sim_world: &mut ee_sim::World) -> bool {
    match command {
        Command::Close => h.close(sim_world),
        Command::Adjust { slider, range } => {
            let Some(sound) = h.selected_sound(slider, sim_world) else { return false };
            let Some(range) = range else { return false };
            let value = 100i32.wrapping_sub(range);
            h.set_volume(sound, value as f32 * 0.01, sim_world);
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
        for (id, number) in [(107, 0x1601), (116, 0x160a), (117, 0x160b)] {
            let command = Command::of_control(id, None).unwrap();
            assert_eq!(command.number(), number);
            assert_eq!(Command::from_number(number), Some(command));
        }
        assert_eq!(Command::from_number(0), None);
        assert_eq!(Command::of_control(106, None), None);
        assert_eq!(Command::of_control(118, None), None);
    }
}

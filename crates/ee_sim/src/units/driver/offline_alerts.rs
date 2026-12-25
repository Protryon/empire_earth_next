//! A portable terrain checkpoint already includes each alert's sight.
//! Restore the timers that release it without activating any alert twice.
//! Channel handles belong to the destination. Event serials only identify
//! the current row within this list, so store its index instead.
use super::{flag, Player, Reader};
use crate::units::player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEvents};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeatAlerts {
    pub events: Vec<EeUnitsPlayerEvent>,
    pub current: Option<u32>,
    pub next_index: u32,
    pub ping: f32,
}

impl SeatAlerts {
    pub(super) fn capture(player: &Player) -> Result<Option<Self>, &'static str> {
        if player.events.deferred.is_some() {
            return Err("finish player alert delivery before saving");
        }
        let Some(list) = &player.events.events else { return Ok(None) };
        let current = list
            .current
            .map(|serial| {
                list.events
                    .iter()
                    .position(|&(id, _)| id == serial)
                    .and_then(|index| u32::try_from(index).ok())
                    .ok_or("missing current player alert")
            })
            .transpose()?;
        Ok(Some(Self {
            events: list.events.iter().map(|&(_, event)| event).collect(),
            current,
            next_index: list.next_index,
            ping: list.ping,
        }))
    }

    pub(super) fn validate(&self) -> Result<(), &'static str> {
        if !self.ping.is_finite()
            || self.next_index > 15
            || self.events.len() > u32::MAX as usize
            || self.current.is_some_and(|index| index as usize >= self.events.len())
            || self.events.iter().any(|e| !e.valid_saved())
        {
            return Err("invalid player alerts");
        }
        Ok(())
    }

    pub(super) fn install(&self, player: &mut Player) {
        let mut list = EeUnitsPlayerEvents::default();
        for &event in &self.events {
            list.push_loaded(event);
        }
        list.current = self.current.map(|index| list.events[index as usize].0);
        list.next_index = self.next_index;
        list.ping = self.ping;
        player.events.events = Some(Box::new(list));
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.ping.to_le_bytes());
        out.extend(self.next_index.to_le_bytes());
        out.extend(self.current.unwrap_or(u32::MAX).to_le_bytes());
        out.extend((self.events.len() as u32).to_le_bytes());
        for event in &self.events {
            for value in [event.source_x, event.source_y, event.x, event.y, event.kind, event.text] {
                out.extend(value.to_le_bytes());
            }
            out.extend(event.time.to_le_bytes());
            out.push(event.active.into());
        }
    }

    pub(super) fn read(input: &mut Reader<'_>) -> Result<Self, &'static str> {
        let ping = f32::from_le_bytes(input.read()?);
        let next_index = u32::from_le_bytes(input.read()?);
        let index = u32::from_le_bytes(input.read()?);
        let current = (index != u32::MAX).then_some(index);
        let count = u32::from_le_bytes(input.read()?) as usize;
        if count > input.0.len() / (7 * 4 + 1) {
            return Err("truncated player alerts");
        }
        let mut events = Vec::new();
        for _ in 0..count {
            events.push(EeUnitsPlayerEvent {
                source_x: i32::from_le_bytes(input.read()?),
                source_y: i32::from_le_bytes(input.read()?),
                x: i32::from_le_bytes(input.read()?),
                y: i32::from_le_bytes(input.read()?),
                kind: i32::from_le_bytes(input.read()?),
                text: i32::from_le_bytes(input.read()?),
                time: f32::from_le_bytes(input.read()?),
                active: flag(input)?,
            });
        }
        Ok(Self { events, current, next_index, ping })
    }
}

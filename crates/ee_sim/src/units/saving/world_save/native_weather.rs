//! Reconnect environment state to the independently decoded rain and snow
//! effects. The legacy manager omits its cap and enabled flag from disk.
use super::{super::NativeChunks, NativeSetup};
use crate::{app::storm::StormSchedule, ids::EnvironmentHandle, units::tick_driver::WeatherManager};

impl NativeSetup {
    /// Stage after the effect chunk, with the receiving session's weather
    /// preference. Multiplayer disables weather as on connected load.
    pub fn stage_weather(mut self, chunks: &NativeChunks, display_weather: bool) -> Result<Self, &'static str> {
        if self.weather.is_some() || self.version != chunks.header.version {
            return Err("invalid native weather stage");
        }
        // A standalone session owns a single manager. Its local identity
        // is independent of effect handles and never appears on disk.
        let manager = EnvironmentHandle::from_raw(1).expect("not zero");
        let footprints: Vec<_> = self.footprints.iter().map(|saved| saved.geometry()).collect();
        let enabled = display_weather && !chunks.header.options.is_multiplayer;
        let pending = StormSchedule::read_native(
            manager,
            enabled,
            StormSchedule::default().max_storms,
            &chunks.weather,
            &footprints,
        )
        .map_err(|_| "invalid native weather links")?;
        let schedule = pending.install(&mut self.world).map_err(|_| "invalid native storm state")?;
        self.footprints.clear();
        self.weather = Some(WeatherManager::Installed { manager, schedule });
        Ok(self)
    }

    pub fn weather(&self) -> Option<WeatherManager> {
        self.weather
    }
}

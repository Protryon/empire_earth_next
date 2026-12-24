//! The controls of the settings form by name. Each one's number is its place on form 5: the `mFormIndex` of its
//! `dbuicontrols` row, or the one `ui_runtime::ui_manager` gives a control the port adds. The model's rows and the live
//! tests' commands keep the numbers.

crate::menu::menu_event::screen_events! {
    /// Every control that a person can set, and the labels that the form shows, hides or writes.
    #[derive(PartialOrd, Ord, Hash)]
    pub enum SettingsId {
        VideoTab = 1,
        AudioTab = 2,
        InterfaceTab = 3,
        VideoCardLabel = 5,
        VideoCard = 6,
        RenderingLabel = 7,
        RenderingList = 8,
        ResolutionLabel = 9,
        ResolutionList = 10,
        AllowZoom = 12,
        ShowBlood = 13,
        GraphicsQualityLabel = 14,
        GraphicsQualitySlider = 15,
        BestPerformanceLabel1 = 16,
        BestPerformanceLabel2 = 17,
        Ok = 18,
        Cancel = 19,
        BestGraphicsLabel1 = 21,
        BestGraphicsLabel2 = 22,
        MusicVolume = 25,
        /// Music quality high.
        ReverbOn = 27,
        /// Music quality low.
        ReverbOff = 28,
        MusicOff = 29,
        SoundVolume = 35,
        MaxSounds = 39,
        SideScroll = 49,
        RightHanded = 53,
        LeftHanded = 54,
        MouseSensitivity = 56,
        RestoreDefaults = 60,
        GrabScroll = 62,
        TestSound = 65,
        AmbientSounds = 66,
        /// The quality radios, the presets 0 to 4 and Custom, and one that never shows.
        QualityLowest = 67,
        QualityLow = 68,
        QualityMiddle = 69,
        QualityHigh = 70,
        QualityHighest = 71,
        QualityCustom = 72,
        QualityStored = 73,
        ModelHigh = 75,
        ModelMedium = 76,
        ModelLow = 77,
        EffectsHigh = 79,
        EffectsMedium = 80,
        EffectsLow = 81,
        TrilinearFilter = 82,
        UnitLighting = 83,
        FullTextures = 84,
        WaitForVsync = 85,
        Shadows = 86,
        Clouds = 87,
        WeatherEffects = 88,
        AutosaveMinutes = 91,
        AutosaveMinutesLabel = 92,
        AutosaveCount = 94,
        AutosaveCountLabel = 95,
        AntiAliasing = 105,
        CantChangeWarning = 106,
        AdapterLabel = 107,
        AdapterSelectionLabel = 108,
        Adapter = 109,
        BattlefieldAmbients = 110,
        TextureResolution = 111,
        WindowMode = 112,
        UiScale = 113,
        RenderResolution = 114,
        FrameRate = 115,
        TextureFiltering = 116,
        Brightness = 117,
        ZoomOut = 118,
        MasterVolume = 120,
        OutputDevice = 121,
        MuteInBackground = 122,
        /// The port's quality combo box.
        Quality = 123,
    }
}

/// The form's tabs, by the group of their controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettingsTab {
    Video = 1,
    Audio = 2,
    Interface = 3,
}

impl SettingsTab {
    pub const ALL: [Self; 3] = [Self::Video, Self::Audio, Self::Interface];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::settings_model::{specs, Kind};

    /// The fixture's commands name a control by its number, and only a named one can be set.
    #[test]
    fn every_control_that_can_be_set_has_a_name() {
        let rows = specs(&crate::iced_ui::ui_db::UiDb::repo(), &mut |_| Vec::new());
        let set = rows.iter().filter(|row| row.kind != Kind::Other || !row.events.is_empty());
        let unnamed: Vec<u32> = set.map(|row| row.index).filter(|&i| SettingsId::from_number(i).is_none()).collect();
        assert_eq!(unnamed, [0; 0]);
    }
}

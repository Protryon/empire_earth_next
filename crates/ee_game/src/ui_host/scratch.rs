//! Named UI scratch slots. The string table owns each slot for the process.
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod geometry;
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod values;

#[allow(non_camel_case_types, clippy::enum_variant_names)]
#[derive(Clone, Copy)]
pub(crate) enum WideSlot {
    kScratchCBFormat,
    kScratchCBString,
    kScratchCEMFormat,
    kScratchCEMMessage,
    kScratchCFFormat,
    kScratchCFText,
    kScratchCampaignEditorKept,
    kScratchCampaignEditorTranslated,
    kScratchCampaignError,
    kScratchChatLogString,
    kScratchCivcName,
    kScratchLobbyMissing,
    kScratchMFFormat,
    kScratchPdcsName,
    kScratchPgsError,
    kScratchPgsFileName,
    kScratchSBSuffix,
    kScratchSBTString,
    kScratchShimMessage,
    kScratchTextFormat,
    kScratchTextOut,
}
impl WideSlot {
    pub(crate) const COUNT: usize = Self::kScratchTextOut as usize + 1;
}

#[cfg(not(test))]
#[allow(non_camel_case_types, clippy::enum_variant_names)]
#[derive(Clone, Copy)]
pub(crate) enum SpecSlot {
    kScratchCampaignEditorDirectory,
    kScratchTextDirectory,
    kScratchCEMDelete,
    kScratchScenario,
}
#[cfg(not(test))]
impl SpecSlot {
    pub(crate) const COUNT: usize = Self::kScratchScenario as usize + 1;
}

#[cfg(test)]
mod tests {
    use super::WideSlot::*;
    use crate::ui_host::str_direct::scratch;
    #[test]
    fn scratch_keys_are_distinct_and_stable() {
        assert_eq!(scratch(kScratchCBFormat), scratch(kScratchCBFormat));
        assert_ne!(scratch(kScratchCBFormat), scratch(kScratchCBString));
    }
}

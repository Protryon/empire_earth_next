//! The command images' identity: the key a loaded dbbuttons row gets and what the simulation reads through it. The
//! game owns the images ([`crate::tables::SimulationData`] holds weak references).

/// Each command image owns its renderer reference and immutable database metadata.
pub trait Button: Send + Sync {
    fn fields(&self) -> crate::tables::EeDataButtonFields;
    fn name(&self) -> &std::ffi::CStr;
}

crate::issued_keys! {
    pub ButtonKey = Button;
}

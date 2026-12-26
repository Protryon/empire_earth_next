/// The builder's two boxes for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NameField {
    /// The name dialog's (`CivBuilderGetTypedName`).
    Civilization,
    /// The save dialog's (`CivBuilderGetTypedFileName`).
    File,
}

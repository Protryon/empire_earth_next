use crate::iced_ui::ScreenId;

/// The builder's forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BuilderForm {
    Builder,
    Name,
    Save,
    Load,
}

impl BuilderForm {
    pub const fn screen(self) -> ScreenId {
        match self {
            Self::Builder => ScreenId::CivBuilder,
            Self::Name => ScreenId::CivName,
            Self::Save => ScreenId::CivSave,
            Self::Load => ScreenId::CivLoad,
        }
    }

    pub const fn of_screen(screen: ScreenId) -> Option<Self> {
        match screen {
            ScreenId::CivBuilder => Some(Self::Builder),
            ScreenId::CivName => Some(Self::Name),
            ScreenId::CivSave => Some(Self::Save),
            ScreenId::CivLoad => Some(Self::Load),
            _ => None,
        }
    }
}

/// The builder form's two upgrade lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UpgradeList {
    Available,
    Bought,
}

/// The dialogs with a list of the saved civilization files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileDialog {
    Save,
    Load,
}

impl FileDialog {
    pub const fn form(self) -> BuilderForm {
        match self {
            FileDialog::Save => BuilderForm::Save,
            FileDialog::Load => BuilderForm::Load,
        }
    }
}

/// The points on the builder's two labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShownPoints {
    pub spent: i32,
    pub left: i32,
}

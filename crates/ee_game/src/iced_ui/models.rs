//! The screens' models, for the code that fills and reads them.

use super::*;
use crate::menu::campaign_model::CampaignModel;

/// Borrow only for the entry update or the snapshot needed to build a screen.
#[cfg(not(test))]
pub(crate) fn with_built_in_campaigns<R>(f: impl FnOnce(&mut crate::menu::menus::CampaignCatalog) -> R) -> R {
    mailbox(|m| f(&mut m.built_in_campaigns))
}

/// Borrow the campaign selection for a local read or write. Copy out any
/// inputs before calling the host or performing file I/O.
#[cfg(not(test))]
pub(crate) fn with_campaign_manager<R>(f: impl FnOnce(&mut crate::menu::form_managers::CampaignManager) -> R) -> R {
    mailbox(|m| f(m.campaign_form.get_or_insert_with(crate::menu::form_managers::CampaignManager::new)))
}

/// Opening a scenario does not discard the campaign being edited. Keep the file
/// separate so an editor event can read or replace it through the normal file host.
pub(super) struct CampaignWorkspace {
    campaign: Option<crate::campaign::Campaign>,
    model: Option<CampaignModel>,
}

impl Default for CampaignWorkspace {
    fn default() -> Self {
        Self { campaign: None, model: Some(CampaignModel::default()) }
    }
}

/// Access the campaign for one read or write. File I/O runs on a copy after this returns.
pub(crate) fn with_editor_campaign<R>(f: impl FnOnce(&mut crate::campaign::Campaign) -> R) -> R {
    mailbox(|m| f(m.campaign_workspace.campaign.get_or_insert_with(crate::campaign::Campaign::new)))
}

/// The editor calls its file host and may open dialogs. Release the mailbox
/// for the whole event and put its state back even if the host unwinds.
pub(crate) fn with_campaign_editor<R>(f: impl FnOnce(&mut CampaignModel) -> R) -> R {
    struct Editing(CampaignModel);

    impl Drop for Editing {
        fn drop(&mut self) {
            mailbox(|m| m.campaign_workspace.model = Some(std::mem::take(&mut self.0)));
        }
    }

    let model = mailbox(|m| m.campaign_workspace.model.take()).expect("campaign editor already handling an event");
    let mut edit = Editing(model);
    f(&mut edit.0)
}

/// Borrow the scenario's introduction, made on its first use. Make no file or host call inside.
#[cfg(not(test))]
pub(crate) fn with_scenario_intro<R>(f: impl FnOnce(&mut crate::menu::scenario_intro::ScenarioIntro) -> R) -> R {
    mailbox(|m| f(m.intro_form.get_or_insert_default()))
}

/// The campaign selection and the scenario's introduction dropped with the UI manager, outside the mailbox's lock.
#[cfg(not(test))]
pub(crate) fn drop_form_managers() {
    drop(mailbox(|m| {
        m.nav_events.clear();
        (m.campaign_form.take(), m.intro_form.take())
    }));
}

/// The game lobby's form's model (`lobby::setup_model::LobbyControls`, the iced runtime's) for `f`, under the
/// mailbox's lock: `f` is a leaf (it must not reach the mailbox), so the fixture's poll may read the model too.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn with_lobby<R>(f: impl FnOnce(&mut crate::lobby::setup_model::LobbyControls) -> R) -> R {
    mailbox(|m| f(&mut m.lobby))
}

/// The game settings form's model (`menu::settings_model::SettingsControls`, the iced runtime's) for `f`, under
/// the mailbox's lock for the one leaf op (never across a host call), so the fixture's poll may read it too.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn with_settings<R>(f: impl FnOnce(&mut crate::menu::settings_model::SettingsControls) -> R) -> R {
    mailbox(|m| f(&mut m.settings))
}

/// The civilization builder's forms' model (`civilization::civ_builder_model::CivBuilderForms`, the iced runtime's) for
/// `f`: taken out of the mailbox for the call, so that `f` may reach the mailbox (the screen stack) itself.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn with_civ_builder<R>(
    f: impl FnOnce(&mut crate::civilization::civ_builder_model::CivBuilderForms) -> R,
) -> R {
    let mut model = mailbox(|m| std::mem::take(&mut m.civ_builder));
    let r = f(&mut model);
    mailbox(|m| m.civ_builder = model);
    r
}

/// The civilization being edited in the builder.
pub(crate) fn edited_civilization() -> Option<std::sync::Arc<crate::civilization::civ_edit::Editable>> {
    mailbox(|m| m.edited_civilization.clone())
}

/// Another civilization edited, or none.
pub(crate) fn set_edited_civilization(edit: Option<std::sync::Arc<crate::civilization::civ_edit::Editable>>) {
    let before = mailbox(|m| std::mem::replace(&mut m.edited_civilization, edit));
    // (outside the mailbox's lock)
    drop(before);
}

/// The civilization choice's model (`civilization::civ_choice::CivChoice`, the iced runtime's) for `f`: taken out of the
/// mailbox for the call, so that `f` may reach the mailbox (the screen stack) itself.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn with_civ_choice<R>(f: impl FnOnce(&mut crate::civilization::civ_choice::CivChoice) -> R) -> R {
    let mut model = mailbox(|m| std::mem::take(&mut m.civ_choice));
    let r = f(&mut model);
    mailbox(|m| m.civ_choice = model);
    r
}

/// HUD close queued the return. A summary installed by that swap must stay visible until Exit.
#[cfg(not(test))]
pub(crate) fn defer_lobby_return() -> bool {
    mailbox(|m| m.nav.defer_lobby_return(&m.world_forms))
}

#[cfg(test)]
mod campaign_tests {
    use super::*;

    #[test]
    fn the_file_host_can_use_the_mailbox_while_the_editor_keeps_its_changes() {
        let mut original = mailbox(|m| {
            std::mem::replace(
                &mut m.campaign_workspace,
                CampaignWorkspace { campaign: Some(crate::campaign::Campaign::default()), ..Default::default() },
            )
        });
        let outcome = std::panic::catch_unwind(|| {
            with_campaign_editor(|model| {
                model.password_entered = true;
                model.available.push(b"Island".to_vec());
                with_editor_campaign(|campaign| campaign.set_scenarios(vec![b"Fort".to_vec()]));
                // An event cannot replace the state under the active editor.
                with_campaign_editor(|_| {});
            });
        });
        let (edited, available, scenarios) = with_campaign_editor(|model| {
            (model.password_entered, model.available.clone(), with_editor_campaign(|c| c.scenarios().to_vec()))
        });
        mailbox(|m| std::mem::swap(&mut m.campaign_workspace, &mut original));
        assert!(outcome.is_err());
        assert!(edited);
        assert_eq!(available, [b"Island".to_vec()]);
        assert_eq!(scenarios, [b"Fort".to_vec()]);
    }
}

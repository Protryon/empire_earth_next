//! The editable name field stays in LoginCtrl. Its list may also be opened alongside
//! a help panel or the new-account form, never through Terms of Use or Credits.
use super::*;

impl LoginForm {
    pub(super) fn for_session(snapshot: &WonInternetSnapshot) -> Self {
        let names = &snapshot.login_names;
        let username = names.selected.and_then(|i| names.names.get(i)).unwrap_or(&snapshot.username);
        Self { username: username.clone(), ..Default::default() }
    }
}

impl WonRootScreen {
    pub(super) fn can_pick_login_name(&self) -> bool {
        !self.snapshot.is_logged_in
            && matches!(
                self.snapshot.sub_view,
                WonSubView::Login | WonSubView::LoginHelp | WonSubView::AccountHelp(_) | WonSubView::CreateAccount
            )
            && self.snapshot.connection_status != ConnectionStatus::Disconnected
            && !self.snapshot.login_names.names.is_empty()
    }

    pub(super) fn push_login_names<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        const KEYS: [&str; 6] = [
            "won_login_name_0",
            "won_login_name_1",
            "won_login_name_2",
            "won_login_name_3",
            "won_login_name_4",
            "won_login_name_5",
        ];
        let names = &self.snapshot.login_names.names;
        let bottom = 249.0 + 4.0 + names.len().min(KEYS.len()) as f32 * 23.0;
        let dismiss = button(Space::new().width(Length::Fill).height(Length::Fill))
            .padding(0)
            .style(|_, _| button::Style::default())
            .on_press(Message::DismissLoginNames);
        layers.push(dismiss.into());
        layers.push(place_design(
            [250.0, 249.0, 481.0, bottom],
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
        ));
        let mut rows = iced_widget::column![].width(Length::Fill);
        for (idx, name) in names.iter().enumerate() {
            let label = self.label(name, LobbyFontId::Default, sy, Color::WHITE);
            let row = button(container(label).height(Length::Fill).align_y(alignment::Vertical::Center))
                .padding([0.0, 5.0 * sx])
                .width(Length::Fill)
                .height(23.0 * sy)
                .style(row_button_style(name == &self.login_form.username, idx % 2 != 0))
                .on_press(Message::ChooseLoginName(name.clone()));
            rows = if let Some(&key) = KEYS.get(idx) {
                rows.push(ProbeWrap::new(key, name.clone(), row))
            } else {
                rows.push(row)
            };
        }
        layers.push(place_design(
            [252.0, 251.0, 479.0, bottom - 2.0],
            size,
            scrollable(rows).width(Length::Fill).height(Length::Fill),
        ));
    }
}

//! The login page, the page of a new account and the terms of use.

use super::*;
use iced_widget::column;

impl<'a> LobbyLoginView<'a> {
    pub(super) fn push_login_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;

        self.push_login_top_left_and_options(layers, size, sx, sy, probed);

        let title = &t.announcements;
        layers.push(place_design(ly.right_panel, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        layers.push(place_design(
            [ly.right_panel[0] + 5.0, ly.right_panel[1] + 5.0, ly.right_panel[2] - 5.0, ly.right_divider[1]],
            size,
            self.screen.label(title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        layers.push(place_design(
            ly.right_divider,
            size,
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(MOTD_LINE_COLOR.into()), ..Default::default() }),
        ));
        if !s.snapshot.motd.is_empty() || !s.snapshot.server_news.is_empty() {
            let motd_col = column![
                self.screen.label(&s.snapshot.motd, LobbyFontId::Bold, sy, MOTD_COLOR),
                Space::new().height(8.0 * sy),
                scrollable(self.screen.paragraph(
                    &s.snapshot.server_news,
                    LobbyFontId::Default,
                    sy,
                    Color::WHITE,
                    (ly.right_panel[2] - ly.right_panel[0] - 20.0) * sx,
                    false,
                ))
                .width(Length::Fill)
                .height(Length::Fill),
            ]
            .padding([6.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill);
            layers.push(place_design(
                [ly.right_panel[0] + 2.0, ly.right_divider[3] + 4.0, ly.right_panel[2] - 2.0, ly.right_panel[3] - 2.0],
                size,
                motd_col,
            ));
        }

        self.push_login_status_bar(layers, size, sx, sy, probed);
    }

    fn push_login_top_left_and_options<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let maybe_probe =
            |key: &'static str, label: String, inner: Element<'a, Message, R>| -> Element<'a, Message, R> {
                if probed {
                    ProbeWrap::new(key, label, inner).into()
                } else {
                    inner
                }
            };
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;
        let init_failed = s.snapshot.connection_status == ConnectionStatus::Disconnected;

        // 1. Top-left panel: `InitFailedCtrl` when init failed, else `LoginCtrl`
        layers.push(place_design(ly.top_left, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        if init_failed {
            layers.push(place_design(
                [ly.top_left[0] + 5.0, ly.top_left[1] + 5.0, ly.top_left[2] - 5.0, ly.top_left[1] + 24.0],
                size,
                self.screen.label(&t.init_failed_title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            ));
            // InitFailedCtrl's DescLabel: wrapped, each line centred, 10 in and 30 narrower than the panel, centred
            // on the panel's height (VertCenterLayout)
            let desc_width = ly.top_left[2] - ly.top_left[0] - 30.0;
            let desc = container(self.screen.paragraph(
                &t.init_failed_desc,
                LobbyFontId::Default,
                sy,
                Color::WHITE,
                desc_width * sx,
                true,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center);
            layers.push(place_design(
                [ly.top_left[0] + 10.0, ly.top_left[1], ly.top_left[0] + 10.0 + desc_width, ly.top_left[3]],
                size,
                desc,
            ));
            let retry_btn: Element<'a, Message, R> = self
                .screen
                .option_button(t.retry.as_str(), sx, sy)
                .translucent(true)
                .on_press(Message::RetryInit)
                .into();
            let [left, top, right, bottom] = ly.init_retry_btn;
            let mut retry = ly.init_retry_btn;
            if let Some(warning) = s.snapshot.init_warning {
                // Keep the original centered Retry for mandatory failures.
                let offset = (right - left + 10.0) / 2.0;
                retry = [left - offset, top, right - offset, bottom];
                let ignore = self
                    .screen
                    .option_button(&t.ignore_warning, sx, sy)
                    .translucent(true)
                    .on_press(Message::IgnoreInit(warning));
                layers.push(place_design(
                    [left + offset, top, right + offset, bottom],
                    size,
                    maybe_probe("lobby_login_ignore", t.ignore_warning.clone(), ignore.into()),
                ));
            }
            layers.push(place_design(retry, size, maybe_probe("lobby_login_retry", t.retry.clone(), retry_btn)));
        } else {
            let user_input = text_input("", &s.login_form.username)
                .on_input(Message::LoginUsernameChanged)
                .on_submit(Message::SubmitLogin)
                .size(body_px)
                .font(font_norm)
                .padding([3.0 * sy, 6.0 * sx])
                .style(transparent_input_style);
            let user_probed: Element<'a, Message, R> =
                maybe_probe("lobby_login_username", s.login_form.username.clone(), user_input.into());

            let pass_input = text_input("", &s.login_form.password)
                .secure(true)
                .on_input(Message::LoginPasswordChanged)
                .on_submit(Message::SubmitLogin)
                .size(body_px)
                .font(font_norm)
                .padding([3.0 * sy, 6.0 * sx])
                .style(transparent_input_style);
            let pass_probed: Element<'a, Message, R> =
                maybe_probe("lobby_login_password", "*".repeat(s.login_form.password.len()), pass_input.into());

            let remember_toggle: Element<'a, Message, R> = maybe_probe(
                "lobby_login_remember",
                t.remember_password.clone(),
                LobbyCheck::new(
                    skin.checkbox.clone(),
                    s.login_form.remember_password,
                    t.remember_password.as_str(),
                    body_px,
                    sx,
                    sy,
                )
                .lobby_font(&s.fonts, s.assets.fonts.get(LobbyFontId::Default), sy)
                .on_press_maybe(Some(Message::ToggleRememberPassword))
                .into(),
            );

            let create_btn: Element<'a, Message, R> = maybe_probe(
                "lobby_login_create",
                t.create_new_user.clone(),
                self.screen
                    .option_button(t.create_new_user.as_str(), sx, sy)
                    .translucent(true)
                    .on_press(Message::OpenCreateAccount)
                    .into(),
            );
            let can_login = s.snapshot.connection_status == ConnectionStatus::Connected
                && !s.login_form.username.trim().is_empty()
                && !s.login_form.password.is_empty();
            let login_btn: Element<'a, Message, R> = maybe_probe(
                "lobby_login_submit",
                t.login.clone(),
                self.screen
                    .option_button(t.login.as_str(), sx, sy)
                    .translucent(true)
                    .disabled(!can_login)
                    .on_press(Message::SubmitLogin)
                    .into(),
            );

            // Exact `LoginCtrl.cfg` layout inside `ly.top_left` (`[157, 194, 502, 379]`)
            layers.push(place_design(
                [ly.top_left[0] + 5.0, ly.top_left[1] + 5.0, ly.top_left[2] - 5.0, ly.top_left[1] + 24.0],
                size,
                self.screen.label(&t.login, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            ));
            layers.push(place_design(
                [167.0, 226.0, 248.0, 249.0],
                size,
                container(self.screen.label(&t.username, LobbyFontId::Default, sy, Color::WHITE))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
            ));
            layers.push(place_design(
                [250.0, 226.0, 463.0, 249.0],
                size,
                SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
            ));
            layers.push(place_design([252.0, 228.0, 461.0, 247.0], size, user_probed));
            layers.push(place_design(
                [167.0, 259.0, 248.0, 281.0],
                size,
                container(self.screen.label(&t.password, LobbyFontId::Default, sy, Color::WHITE))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
            ));
            layers.push(place_design(
                [250.0, 259.0, 482.0, 282.0],
                size,
                SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
            ));
            layers.push(place_design([252.0, 261.0, 480.0, 280.0], size, pass_probed));
            layers.push(place_design([250.0, 290.0, 482.0, 310.0], size, remember_toggle));
            if let Some(err) = s.login_form.error {
                layers.push(place_design(
                    [167.0, 312.0, 492.0, 328.0],
                    size,
                    self.screen.label(t.error(err), LobbyFontId::Bold, sy, ERROR_RED),
                ));
            }
            layers.push(place_design([180.0, 332.0, 324.0, 361.0], size, create_btn));
            layers.push(place_design([334.0, 332.0, 478.0, 361.0], size, login_btn));
        }

        // 2. Bottom-left panel: `GettingStartedCtrl` ("Options")
        layers.push(place_design(ly.bottom_left, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        layers.push(place_design(
            [ly.bottom_left[0] + 5.0, ly.bottom_left[1] + 5.0, ly.bottom_left[2] - 5.0, ly.bottom_left[1] + 24.0],
            size,
            self.screen.label(&t.options, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        layers.push(place_design(
            [
                ly.bottom_left[0] + 20.0,
                ly.bottom_left[1] + 30.0,
                ly.bottom_left[2] - 20.0,
                ly.btn_lost_password[1] - 4.0,
            ],
            size,
            self.screen.paragraph(
                &t.getting_started_desc,
                LobbyFontId::Default,
                sy,
                Color::WHITE,
                // DescLabel is 40 narrower than the panel (GettingStartedCtrl.cfg); the lobby breaks its lines a little
                // short of that (measured at 1024 x 768: "...play on the" / "LAN or connect directly..."; at 305 the
                // word wrap kept "LAN" on the first line, at 290 it moved "the" to the second)
                (ly.bottom_left[2] - ly.bottom_left[0] - 48.0) * sx,
                false,
            ),
        ));

        // This optional service action occupies the original, unused Lost
        // Username position. A blank username requests a generated nickname.
        if s.snapshot.guest_login && s.snapshot.connection_status == ConnectionStatus::Connected {
            let guest =
                self.screen.option_button(&t.play_as_guest, sx, sy).translucent(true).on_press(Message::SubmitGuest);
            layers.push(place_design(
                ly.btn_lost_username,
                size,
                maybe_probe("lobby_login_guest", t.play_as_guest.clone(), guest.into()),
            ));
        }

        // the announcements again (from the new account's form: the way back to the login)
        let motd_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.announcements.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::OpenRootOverview)
            .into();
        layers.push(place_design(
            ly.btn_announcements,
            size,
            maybe_probe("lobby_login_overview", t.announcements.clone(), motd_btn),
        ));
    }

    fn push_login_status_bar<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;
        let init_failed = s.snapshot.connection_status == ConnectionStatus::Disconnected;

        // 4. Bottom status bar: `LoginStatusCtrl` ("Status", status message, "Other Multiplayer", "Back")
        layers.push(place_design(ly.status_bar, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        let status_text = if init_failed {
            t.init_failed_status.clone()
        } else {
            t.connection(s.snapshot.connection_status, &s.snapshot.username)
        };
        let status_row = row![
            self.screen.label(&t.status, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            Space::new().width(10.0 * sx),
            self.screen.label(&status_text, LobbyFontId::Default, sy, Color::WHITE),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 5.0 * sx]);
        layers.push(place_design(
            [ly.status_bar[0], ly.status_bar[1], ly.btn_other_multiplayer[0] - 8.0, ly.status_bar[3]],
            size,
            container(status_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
        ));

        let lan_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.other_multiplayer.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::SelectRootTab(RootTab::Lan))
            .into();
        let lan_el: Element<'a, Message, R> =
            if probed { ProbeWrap::new("lobby_tab_lan", t.other_multiplayer.clone(), lan_btn).into() } else { lan_btn };
        layers.push(place_design(ly.btn_other_multiplayer, size, lan_el));

        let back_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.back.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::BackToMainMenu)
            .into();
        let back_el: Element<'a, Message, R> =
            if probed { ProbeWrap::new("lobby_bottom_back", t.back.clone(), back_btn).into() } else { back_btn };
        layers.push(place_design(ly.btn_back, size, back_el));
    }

    pub(super) fn push_create_account_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let f = &s.create_account_form;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;

        // Authentic `LoginScreen.cfg`: left panels (`LoginCtrl` + `GettingStartedCtrl`) and bottom `LoginStatusCtrl`
        // stay visible while `RightPanel` swaps `MOTDCtrl` for `CreateAccountCtrl`.
        self.push_login_top_left_and_options(layers, size, sx, sy, true);

        // Right panel: `CreateAccountCtrl` (`SunkenFrame3D` with translucent dark fill)
        layers.push(place_design(ly.right_panel, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));

        let mk_input =
            |val: &str, secure: bool, key: &'static str, on_input: fn(String) -> Message| -> Element<'a, Message, R> {
                let mut ti = text_input("", val)
                    .on_input(on_input)
                    .size(body_px)
                    .font(font_norm)
                    .padding([2.0 * sy, 5.0 * sx])
                    .style(transparent_input_style);
                if secure {
                    ti = ti.secure(true);
                }
                let probe_val = if secure { "*".repeat(val.len()) } else { val.to_owned() };
                Stack::with_children(vec![
                    Element::from(SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }),
                    container(ProbeWrap::new(key, probe_val, ti))
                        .padding([2.0 * sy, 2.0 * sx])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into(),
                ])
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };

        let newsletter_check: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_newsletter",
            t.newsletter.clone(),
            LobbyCheck::new(skin.checkbox.clone(), f.newsletter, t.newsletter.as_str(), body_px, sx, sy)
                .lobby_font(&self.screen.fonts, self.screen.assets.fonts.get(LobbyFontId::Default), sy)
                .on_press_maybe(Some(Message::ToggleNewsletter)),
        )
        .into();

        let can_create = validate_create_account(f).is_ok();
        let submit_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_submit",
            t.create.clone(),
            self.screen
                .option_button(t.create.as_str(), sx, sy)
                .translucent(true)
                .disabled(!can_create)
                .on_press(Message::SubmitCreateAccount),
        )
        .into();

        // Exact `CreateAccountCtrl.cfg` layout inside `ly.right_panel` (`[522, 194, 867, 584]`)
        layers.push(place_design(
            [527.0, 199.0, 862.0, 218.0],
            size,
            self.screen.lobby_text(&t.create_title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        // the labels in DefaultFont (mono at 1:1), centred on their 22-pixel rows; the descriptions from their tops
        let lbl = |s: &'a str| -> Element<'a, Message, R> {
            container(self.screen.lobby_text(s, LobbyFontId::Default, sy, Color::WHITE))
                .padding(iced_core::Padding { top: (3.0 * sy).round(), ..iced_core::Padding::ZERO })
                .into()
        };
        let desc = |s: &'a str| -> Element<'a, Message, R> {
            self.screen.lobby_text(s, LobbyFontId::Default, sy, Color::WHITE)
        };

        // Row 1: Username
        layers.push(place_design([537.0, 226.0, 665.0, 248.0], size, lbl(t.username.as_str())));
        layers.push(place_design(
            [671.0, 226.0, 847.0, 248.0],
            size,
            mk_input(&f.username, false, "lobby_create_user", Message::CreateUsernameChanged),
        ));
        if let Some(error) = f.username_error() {
            layers.push(place_design([537.0, 252.0, 847.0, 270.0], size, desc(t.error(error))));
        }

        // Row 2: Password
        layers.push(place_design([537.0, 278.0, 665.0, 300.0], size, lbl(t.password.as_str())));
        layers.push(place_design(
            [671.0, 278.0, 847.0, 300.0],
            size,
            mk_input(&f.password, true, "lobby_create_pass", Message::CreatePasswordChanged),
        ));
        if !f.valid_password_length() {
            layers.push(place_design([537.0, 304.0, 847.0, 322.0], size, desc(t.password_desc.as_str())));
        }

        // Row 3: Confirm Password
        layers.push(place_design([537.0, 330.0, 665.0, 352.0], size, lbl(t.reenter_password.as_str())));
        layers.push(place_design(
            [671.0, 330.0, 847.0, 352.0],
            size,
            mk_input(&f.confirm_password, true, "lobby_create_confirm", Message::CreateConfirmPasswordChanged),
        ));
        if f.password != f.confirm_password {
            layers.push(place_design([537.0, 356.0, 847.0, 374.0], size, desc(t.confirm_password_desc.as_str())));
        }

        // Row 4: Email
        layers.push(place_design([537.0, 382.0, 665.0, 404.0], size, lbl(t.email.as_str())));
        layers.push(place_design(
            [671.0, 382.0, 847.0, 404.0],
            size,
            mk_input(&f.email, false, "lobby_create_email", Message::CreateEmailChanged),
        ));
        if !f.valid_email() {
            layers.push(place_design([537.0, 408.0, 847.0, 426.0], size, desc(t.email_desc.as_str())));
        }

        // Row 5: Birthdate (MM / DD / YYYY); the lobby service asks for none
        let lobby_rules = f.rules == AccountRules::Won;
        if lobby_rules {
            layers.push(place_design([537.0, 434.0, 665.0, 456.0], size, lbl(t.birthdate.as_str())));
            layers.push(place_design(
                [671.0, 434.0, 704.0, 456.0],
                size,
                mk_input(&f.birth_month, false, "lobby_create_month", Message::CreateBirthMonthChanged),
            ));
            layers.push(place_design([707.0, 434.0, 715.0, 456.0], size, lbl("/")));
            layers.push(place_design(
                [718.0, 434.0, 750.0, 456.0],
                size,
                mk_input(&f.birth_day, false, "lobby_create_day", Message::CreateBirthDayChanged),
            ));
            layers.push(place_design([753.0, 434.0, 761.0, 456.0], size, lbl("/")));
            layers.push(place_design(
                [764.0, 434.0, 811.0, 456.0],
                size,
                mk_input(&f.birth_year, false, "lobby_create_year", Message::CreateBirthYearChanged),
            ));
            layers.push(place_design(
                [672.0, 458.0, 704.0, 474.0],
                size,
                container(self.screen.label(&t.birth_month, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
            layers.push(place_design(
                [718.0, 458.0, 750.0, 474.0],
                size,
                container(self.screen.label(&t.birth_day, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
            layers.push(place_design(
                [764.0, 458.0, 811.0, 474.0],
                size,
                container(self.screen.label(&t.birth_year, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
        }

        // Newsletter checkbox (WON's only) & centered Create button
        if lobby_rules {
            layers.push(place_design([537.0, 481.0, 855.0, 515.0], size, newsletter_check));
        }
        if let Some(err) = f.displayed_error() {
            layers.push(place_design(
                [537.0, 520.0, 855.0, 534.0],
                size,
                self.screen.label(t.error(err), LobbyFontId::Bold, sy, ERROR_RED),
            ));
        }
        layers.push(place_design([644.0, 535.0, 744.0, 563.0], size, submit_btn));
        self.push_login_status_bar(layers, size, sx, sy, true);
    }

    pub(super) fn push_tou_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let dlg_rect = skin.layout.internet.tou_dialog;
        let t = &s.snapshot.texts;
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;

        // Authentic `TOUDialog.cfg` + `GenericDialog.cfg` (`Dialog2.png` 9-slice frame) over live `LoginScreen`
        self.push_login_layers(layers, size, sx, sy, false);
        layers.push(place_design(dlg_rect, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));

        let close_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_close",
            t.close.clone(),
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::DeclineTou)),
        )
        .into();

        let terms = s.snapshot.tou_text.clone();
        let tou_box: Element<'a, Message, R> = Stack::with_children(vec![
            Element::from(SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }),
            container(
                scrollable(self.screen.paragraph(&terms, LobbyFontId::Default, sy, Color::WHITE, 330.0 * sx, false))
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .padding([6.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        let agree_check: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_agree_check",
            t.tou_check.clone(),
            LobbyCheck::new(
                skin.checkbox.clone(),
                s.create_account_form.tou_accepted,
                t.tou_check.as_str(),
                body_px,
                sx,
                sy,
            )
            .lobby_font(&self.screen.fonts, self.screen.assets.fonts.get(LobbyFontId::Default), sy)
            .on_press_maybe(Some(Message::ToggleTouAgreeCheck)),
        )
        .into();

        let accept_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_accept",
            t.accept.clone(),
            self.screen
                .option_button(t.accept.as_str(), sx, sy)
                .translucent(true)
                .disabled(!s.create_account_form.tou_accepted)
                .on_press(Message::AcceptTou),
        )
        .into();
        let decline_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_decline",
            t.reject.clone(),
            self.screen.option_button(t.reject.as_str(), sx, sy).translucent(true).on_press(Message::DeclineTou),
        )
        .into();

        layers.push(place_design(
            [332.0, 159.0, 670.0, 178.0],
            size,
            self.screen.label(&t.tou_title, LobbyFontId::Title, sy, Color::WHITE),
        ));
        layers.push(place_design([672.0, 159.0, 690.0, 177.0], size, close_btn));
        layers.push(place_design([332.0, 180.0, 692.0, 182.0], size, EtchedSeparator));
        layers.push(place_design(
            [337.0, 194.0, 687.0, 212.0],
            size,
            self.screen.label(&t.tou_agree, LobbyFontId::Default, sy, Color::WHITE),
        ));
        layers.push(place_design([337.0, 217.0, 687.0, 517.0], size, tou_box));
        layers.push(place_design([337.0, 530.0, 687.0, 550.0], size, agree_check));
        layers.push(place_design([432.0, 565.0, 507.0, 594.0], size, accept_btn));
        layers.push(place_design([517.0, 565.0, 592.0, 594.0], size, decline_btn));
    }
}

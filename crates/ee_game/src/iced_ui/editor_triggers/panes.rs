//! The lists of triggers, effects and objects, and the preview of a condition.

use super::*;
use iced_widget::column;

impl EditorTriggersScreen {
    pub(super) fn view_triggers_pane<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        sy: f32,
        skin: &EditorWidgetSkin,
    ) -> Element<'_, Message, R> {
        let props =
            PropertyGrid::new(skin.clone(), "et_trigger_props", &self.snapshot.trigger_props, Message::PropertyChanged)
                .width(Length::FillPortion(4))
                .height(Length::Fill)
                .view::<R>();

        let cond_header = row![
            section_heading(self.snapshot.if_label.as_str(), sy),
            Space::new().width(Length::Fill),
            container(
                FlatButton::new(parchment_btn_skin(sy, false), "et_cond_prev", "<")
                    .on_press(Message::StepConditions(-1)),
            )
            .width(Length::Fixed(22.0 * sx))
            .height(Length::Fixed(18.0 * sy)),
            container(
                FlatButton::new(parchment_btn_skin(sy, false), "et_cond_next", ">")
                    .on_press(Message::StepConditions(1)),
            )
            .width(Length::Fixed(22.0 * sx))
            .height(Length::Fixed(18.0 * sy)),
        ]
        .spacing(4.0 * sx)
        .align_y(alignment::Vertical::Center);

        let mut cond_slots: Vec<Element<'_, Message, R>> = Vec::new();
        for slot in 0..2 {
            let idx = self.snapshot.first_condition + slot;
            if let Some(clause) = self.snapshot.trigger_conditions.get(idx) {
                let not_key = if slot == 0 { "et_cond_not_0" } else { "et_cond_not_1" };
                let op_key = if slot == 0 { "et_cond_op_0" } else { "et_cond_op_1" };
                let rem_key = if slot == 0 { "et_cond_rem_0" } else { "et_cond_rem_1" };
                let line = row![
                    container(
                        FlatButton::new(
                            parchment_btn_skin(sy, clause.negated),
                            not_key,
                            if clause.negated { self.snapshot.not_label.as_str() } else { "   " },
                        )
                        .on_press(Message::ToggleConditionNot(slot)),
                    )
                    .width(Length::Fixed(34.0 * sx))
                    .height(Length::Fixed(19.0 * sy)),
                    container(
                        text(&clause.condition_name)
                            .font(theme::sans(iced_core::font::Weight::Normal))
                            .size((11.0 * sy).clamp(9.0, 15.0))
                            .color(Color::from_rgb8(255, 248, 32)),
                    )
                    .width(Length::Fill)
                    .padding([2.0, 5.0])
                    .style(|_| parchment_box_style()),
                    container(
                        FlatButton::new(
                            parchment_btn_skin(sy, false),
                            op_key,
                            self.snapshot.operator_label(clause.operator),
                        )
                        .on_press(Message::CycleConditionOperator(slot)),
                    )
                    .width(Length::Fixed(42.0 * sx))
                    .height(Length::Fixed(19.0 * sy)),
                    container(
                        FlatButton::new(parchment_btn_skin(sy, false), rem_key, self.snapshot.remove_label.as_str(),)
                            .on_press(Message::RemoveConditionClause(slot)),
                    )
                    .width(Length::Fixed(30.0 * sx))
                    .height(Length::Fixed(19.0 * sy)),
                ]
                .spacing(3.0 * sx)
                .align_y(alignment::Vertical::Center);
                cond_slots.push(line.into());
            }
        }

        let eff_header = row![
            section_heading(self.snapshot.then_label.as_str(), sy),
            Space::new().width(Length::Fill),
            container(
                FlatButton::new(parchment_btn_skin(sy, false), "et_eff_prev", "<").on_press(Message::StepEffects(-1)),
            )
            .width(Length::Fixed(22.0 * sx))
            .height(Length::Fixed(18.0 * sy)),
            container(
                FlatButton::new(parchment_btn_skin(sy, false), "et_eff_next", ">").on_press(Message::StepEffects(1)),
            )
            .width(Length::Fixed(22.0 * sx))
            .height(Length::Fixed(18.0 * sy)),
        ]
        .spacing(4.0 * sx)
        .align_y(alignment::Vertical::Center);

        let mut eff_slots: Vec<Element<'_, Message, R>> = Vec::new();
        for slot in 0..2 {
            let idx = self.snapshot.first_effect + slot;
            if let Some(clause) = self.snapshot.trigger_effects.get(idx) {
                let op_key = if slot == 0 { "et_eff_op_0" } else { "et_eff_op_1" };
                let rem_key = if slot == 0 { "et_eff_rem_0" } else { "et_eff_rem_1" };
                let line = row![
                    container(
                        text(clause.delay_secs.to_string())
                            .font(theme::sans(iced_core::font::Weight::Normal))
                            .size((10.5 * sy).clamp(8.5, 14.0))
                            .color(Color::from_rgb8(255, 248, 32)),
                    )
                    .padding([2.0, 4.0])
                    .style(|_| parchment_box_style()),
                    container(
                        text(&clause.effect_name)
                            .font(theme::sans(iced_core::font::Weight::Normal))
                            .size((11.0 * sy).clamp(9.0, 15.0))
                            .color(Color::from_rgb8(255, 248, 32)),
                    )
                    .width(Length::Fill)
                    .padding([2.0, 5.0])
                    .style(|_| parchment_box_style()),
                    container(
                        FlatButton::new(
                            parchment_btn_skin(sy, false),
                            op_key,
                            self.snapshot.operator_label(clause.operator),
                        )
                        .on_press(Message::CycleEffectOperator(slot)),
                    )
                    .width(Length::Fixed(42.0 * sx))
                    .height(Length::Fixed(19.0 * sy)),
                    container(
                        FlatButton::new(parchment_btn_skin(sy, false), rem_key, self.snapshot.remove_label.as_str(),)
                            .on_press(Message::RemoveEffectClause(slot)),
                    )
                    .width(Length::Fixed(30.0 * sx))
                    .height(Length::Fixed(19.0 * sy)),
                ]
                .spacing(3.0 * sx)
                .align_y(alignment::Vertical::Center);
                eff_slots.push(line.into());
            }
        }

        let statement = container(
            scrollable(
                column![
                    cond_header,
                    column(cond_slots).spacing(2.0 * sy),
                    eff_header,
                    column(eff_slots).spacing(2.0 * sy),
                ]
                .spacing(3.0 * sy),
            )
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::FillPortion(6))
        .height(Length::Fill)
        .padding(4.0 * sy)
        .style(|_| parchment_box_style());

        row![props, ProbeWrap::new("et_trigger_statement", self.snapshot.statement_label.as_str(), statement),]
            .spacing(6.0 * sx)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn view_condition_preview<'a, R: UiRenderer + 'static>(
        &'a self,
        preview: &'a [PropertyRow],
        sy: f32,
        skin: &EditorWidgetSkin,
    ) -> Element<'a, Message, R> {
        let props = PropertyGrid::new(skin.clone(), "et_condition_preview", preview, Message::PropertyChanged)
            .width(Length::Fill)
            .height(Length::Fill)
            .view::<R>();

        column![section_heading(self.snapshot.condition_title.as_str(), sy), props]
            .spacing(4.0 * sy)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn view_effects_pane<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        _sy: f32,
        skin: &EditorWidgetSkin,
    ) -> Element<'_, Message, R> {
        let palette = PaletteList::new(
            skin.clone(),
            "et_action_palette",
            &self.snapshot.action_palette,
            self.action_category.as_deref(),
            &self.action_filter,
            self.snapshot.selected_action,
            Message::SelectAction,
            Message::ActionCategory,
            Message::ActionFilter,
        )
        .all_label(self.snapshot.palette_all_label.as_str())
        .filter_placeholder(self.snapshot.palette_filter_placeholder.as_str())
        .empty_label(self.snapshot.palette_empty_label.as_str())
        .width(Length::FillPortion(5))
        .height(Length::Fill)
        .view::<R>();

        let props =
            PropertyGrid::new(skin.clone(), "et_effect_props", &self.snapshot.effect_props, Message::PropertyChanged)
                .width(Length::FillPortion(5))
                .height(Length::Fill)
                .view::<R>();

        row![palette, props].spacing(6.0 * sx).width(Length::Fill).height(Length::Fill).into()
    }

    pub(super) fn view_objects_pane<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        sy: f32,
        skin: &EditorWidgetSkin,
    ) -> Element<'_, Message, R> {
        let mode_row = row![
            container(
                FlatButton::new(
                    parchment_btn_skin(sy, self.snapshot.object_select_on_map),
                    "et_obj_mode_map",
                    self.snapshot.object_mode_labels[0].as_str(),
                )
                .on_press(Message::SetObjectSelectOnMap(true)),
            )
            .width(Length::Fixed(140.0 * sx))
            .height(Length::Fixed(20.0 * sy)),
            container(
                FlatButton::new(
                    parchment_btn_skin(sy, !self.snapshot.object_select_on_map),
                    "et_obj_mode_spec",
                    self.snapshot.object_mode_labels[1].as_str(),
                )
                .on_press(Message::SetObjectSelectOnMap(false)),
            )
            .width(Length::Fixed(160.0 * sx))
            .height(Length::Fixed(20.0 * sy)),
        ]
        .spacing(4.0 * sx);

        let props =
            PropertyGrid::new(skin.clone(), "et_object_props", &self.snapshot.object_props, Message::PropertyChanged)
                .width(Length::FillPortion(6))
                .height(Length::Fill)
                .view::<R>();

        let unit_rows: Vec<Element<'_, Message, R>> = self
            .snapshot
            .selected_map_units
            .iter()
            .enumerate()
            .map(|(idx, label)| {
                button(
                    text(label)
                        .font(theme::sans(iced_core::font::Weight::Normal))
                        .size((11.0 * sy).clamp(9.0, 15.0))
                        .color(Color::from_rgb8(255, 248, 32)),
                )
                .width(Length::Fill)
                .padding([2.0, 5.0])
                .style(|_, _| button::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.40))),
                    text_color: Color::from_rgb8(255, 248, 32),
                    border: Border::default(),
                    ..button::Style::default()
                })
                .on_press(Message::SelectMapUnit(idx))
                .into()
            })
            .collect();
        let unit_list = ProbeWrap::new(
            "et_object_unit_list",
            format!("{} units", self.snapshot.selected_map_units.len()),
            container(scrollable(column(unit_rows).spacing(2.0)).height(Length::Fill))
                .width(Length::FillPortion(4))
                .height(Length::Fill)
                .padding(3.0)
                .style(|_| parchment_box_style()),
        );

        column![mode_row, row![props, unit_list].spacing(6.0 * sx).height(Length::Fill)]
            .spacing(4.0 * sy)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

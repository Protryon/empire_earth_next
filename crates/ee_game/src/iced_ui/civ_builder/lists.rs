//! The lists of upgrades and of files, with their scroll bars.

use super::*;
use iced_widget::column;

impl CivBuilderScreen {
    /// Renders an interactive toolkit-matched vertical `UIScrollBar` (20px wide, up/down arrows, thumb, translucent track).
    #[allow(clippy::too_many_arguments)]
    fn view_scrollbar<'a, R: UiRenderer + 'static>(
        &'a self,
        list: ScrollList,
        probe_key: &'static str,
        track_bg: Color,
        track_border: Option<Color>,
        range: ScrollRange,
        row_height: f32,
        interactive: bool,
    ) -> Element<'a, Message, R> {
        ToolkitScrollbar {
            list,
            probe_key,
            up_icon: self.assets.scroll_up.clone(),
            down_icon: self.assets.scroll_down.clone(),
            thumb_icon: self.assets.scroll_thumb.clone(),
            track_bg,
            track_border,
            total_rows: range.total_rows,
            visible_rows: range.visible_rows,
            scroll_offset: range.scroll_offset,
            row_height,
            interactive,
        }
        .into()
    }

    /// Renders an `EECBUIListBox` (Available or Purchased upgrades).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn view_upgrade_list<'a, R: UiRenderer + 'static>(
        &'a self,
        rows: &'a [UpgradeRow],
        show_points: bool,
        available: bool,
        interactive: bool,
        list_rect: Rectangle,
        covering_rect: Option<Rectangle>,
        sx: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let list_id = if available { ScrollList::Available } else { ScrollList::Purchased };
        let list_height = list_rect.height;
        // `cb_available_bonuses_list_box` / `cb_purchased_bonuses_list_box`: their record's font, scaled to the
        // window (`CreateUserDefinedControl`); `EECBUIListBox` draws the special headers in its bold
        let window_height = sy * DESIGN.height;
        let list_font =
            self.font(ScreenId::CivBuilder, if available { INDEX_AVAILABLE_LIST } else { INDEX_PURCHASED_LIST });
        let designed = self.assets.fonts.designed_height(ScreenId::CivBuilder);
        let norm_font = self.fonts.control(list_font, list_rect, 0.0, window_height, designed);
        let bold_font =
            self.fonts.control(ControlFont { bold: true, ..list_font }, list_rect, 0.0, window_height, designed);
        // `EECBUIListBox` uses 1px inter-row leading over `tahoma_12` scaled to 13px (`line_height + 1 = 16px`
        // at 1024x768) and draws 1px inside the control's top edge (`border = 0` -> `inset = 1.0`).
        let row_h = norm_font.as_deref().map(|f| (f.line_height() + 1) as f32).unwrap_or(UPGRADE_ROW_HEIGHT * sy);
        // Subtract the one-pixel border on each side before counting complete rows.
        let visible_rows = visible_row_count((list_height - 2.0).max(0.0), row_h).max(1);
        let needs_sb = list_needs_scrollbar(rows.len(), list_height, row_h);
        let max_scroll = rows.len().saturating_sub(visible_rows);
        let scroll_offset = self.scroll.get(list_id).min(max_scroll);
        let _ = sx;
        let text_w = (list_rect.width - if needs_sb { SCROLL_BAR_WIDTH } else { 0.0 }).max(1.0);
        let mut col = column![].spacing(0.0).width(Length::Fill);
        for row_item in rows.iter().skip(scroll_offset).take(visible_rows) {
            match row_item {
                UpgradeRow::Header { category, is_special } => {
                    let f = if *is_special { &bold_font } else { &norm_font };
                    let elem: Element<'_, Message, R> = match f {
                        Some(font) => {
                            let mut glyphs = Vec::new();
                            font.place(category, 2.0, 1.0 + font.ascent() as f32, &mut glyphs);
                            clip_text(
                                covering_rect,
                                font.text(glyphs, Color::BLACK).width(Length::Fill).height(Length::Fixed(row_h)).into(),
                            )
                        }
                        None => Space::new().height(Length::Fixed(row_h)).into(),
                    };
                    col = col.push(elem);
                }
                UpgradeRow::Upgrade { line, label, points, selected, .. } => {
                    let row_content: Element<'_, Message, R> = match &norm_font {
                        Some(font) => {
                            let mut glyphs = Vec::new();
                            let base_y = 1.0 + font.ascent() as f32;
                            // Match `civilization::civ_list::INDENT` (7 spaces prepended before upgrade text).
                            let indent_x = 2.0 + font.measure("       ") as f32;
                            font.place(label, indent_x, base_y, &mut glyphs);
                            let name_el: Element<'_, Message, R> =
                                clip_text(covering_rect, font.text(glyphs, Color::BLACK).into());
                            if show_points {
                                let mut pt_glyphs = Vec::new();
                                // Match `civilization::civ_list::SPACER` (two trailing spaces right-aligned to `text.right + 1`).
                                let pw = font.measure(points) as f32;
                                let spacer_w = font.measure("  ") as f32;
                                let px = (text_w - pw - spacer_w).max(0.0).floor();
                                font.place(points, px, base_y, &mut pt_glyphs);
                                let pt_el: Element<'_, Message, R> =
                                    clip_text(covering_rect, font.text(pt_glyphs, DARK_BLUE_TEXT).into());
                                Stack::with_children(vec![name_el, pt_el])
                                    .width(Length::Fill)
                                    .height(Length::Fixed(row_h))
                                    .into()
                            } else {
                                container(name_el).width(Length::Fill).height(Length::Fixed(row_h)).into()
                            }
                        }
                        None => Space::new().height(Length::Fixed(row_h)).into(),
                    };

                    let is_selected = *selected;
                    let mut btn =
                        button(row_content).padding(0).width(Length::Fill).height(Length::Fixed(row_h)).style(
                            move |_theme, status| {
                                let bg = if is_selected {
                                    Some(UPGRADE_SELECTED_BG.into())
                                } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                                    Some(UPGRADE_HOVER_BG.into())
                                } else {
                                    None
                                };
                                button::Style { background: bg, ..Default::default() }
                            },
                        );

                    if interactive && !self.snap.main.locked {
                        let msg = if available { Message::BuyUpgrade(*line) } else { Message::ReturnUpgrade(*line) };
                        btn = btn.on_press(msg);
                    }
                    col = col.push(btn);
                }
            }
        }
        let scroll: Element<'_, Message, R> = ScrollListViewport {
            list: list_id,
            total_rows: rows.len(),
            visible_rows,
            scroll_offset,
            row_height: row_h,
            interactive,
            child: col.into(),
        }
        .into();
        if needs_sb {
            let probe_key = if available { "available_scrollbar" } else { "purchased_scrollbar" };
            let bar = self.view_scrollbar::<R>(
                list_id,
                probe_key,
                UPGRADE_SCROLL_BG,
                None,
                ScrollRange { total_rows: rows.len(), visible_rows, scroll_offset },
                row_h,
                interactive,
            );
            // Toolkit `List::check_scroll_bar` places the 20px scrollbar at `rect.right - 20` (inclusive `rect.right`
            // = `width - 1`, so 1px left of the right edge) with height `text.bottom - text.top` (`height - 1`).
            let bar_col =
                column![bar, Space::new().height(1.0)].width(Length::Fixed(SCROLL_BAR_WIDTH)).height(Length::Fill);
            row![scroll, bar_col, Space::new().width(1.0)].width(Length::Fill).height(Length::Fill).into()
        } else {
            scroll
        }
    }
}

impl CivBuilderScreen {
    /// Renders the file list box of the save or the load dialog.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn view_file_list<'a, R: UiRenderer + 'static>(
        &'a self,
        screen: ScreenId,
        list_id: ScrollList,
        files: &'a [String],
        selected: Option<usize>,
        on_select: impl Fn(usize) -> Message + 'a,
        scrollbar_key: &'static str,
        list_rect: Rectangle,
        _sx: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let list_height = list_rect.height;
        // the list's record font, the table's size (not scaled)
        let file_font = self.fonts.control(
            self.font(screen, INDEX_FILE_LIST),
            Rectangle::default(),
            2.0,
            sy * DESIGN.height,
            self.assets.fonts.designed_height(screen),
        );
        let row_h = file_font.as_deref().map(|f| f.line_height() as f32 + 1.0).unwrap_or(FILE_ROW_HEIGHT * sy);
        let inner_h = (list_height - 4.0).max(0.0);
        let visible_rows = visible_row_count(inner_h, row_h).max(1);
        let needs_sb = list_needs_scrollbar(files.len(), inner_h, row_h);
        let max_scroll = files.len().saturating_sub(visible_rows);
        let scroll_offset = self.scroll.get(list_id).min(max_scroll);
        let mut col = column![].spacing(0.0).width(Length::Fill);
        for (idx, file) in files.iter().enumerate().skip(scroll_offset).take(visible_rows) {
            let is_sel = selected == Some(idx);
            let fg = if is_sel { theme::BUTTON_FOCUS_COLOR } else { Color::WHITE };
            let row_text: Element<'_, Message, R> = match &file_font {
                Some(font) => {
                    let mut glyphs = Vec::new();
                    font.place(file, 0.0, 1.0 + font.ascent() as f32, &mut glyphs);
                    font.text(glyphs, fg).width(Length::Fill).height(Length::Fixed(row_h)).into()
                }
                None => Space::new().height(Length::Fixed(row_h)).into(),
            };
            let item = button(row_text)
                .on_press(on_select(idx))
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fixed(row_h))
                .style(move |_theme, status| {
                    let bg = if is_sel {
                        Some(FILE_SELECTED_BG.into())
                    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        Some(FILE_HOVER_BG.into())
                    } else {
                        None
                    };
                    button::Style { background: bg, ..Default::default() }
                });
            col = col.push(item);
        }
        let viewport: Element<'_, Message, R> = ScrollListViewport {
            list: list_id,
            total_rows: files.len(),
            visible_rows,
            scroll_offset,
            row_height: row_h,
            interactive: true,
            child: col.into(),
        }
        .into();
        let scroll: Element<'_, Message, R> = container(viewport)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style { background: Some(FILE_LIST_BG.into()), ..Default::default() })
            .into();
        if needs_sb {
            let framed = theme::bevel_frame(
                row![scroll, Space::new().width(SCROLL_BAR_WIDTH - 1.0)]
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                2.0,
                true,
            );
            let bar = self.view_scrollbar::<R>(
                list_id,
                scrollbar_key,
                Color::TRANSPARENT,
                None,
                ScrollRange { total_rows: files.len(), visible_rows, scroll_offset },
                row_h,
                true,
            );
            // Toolkit `List::check_scroll_bar` places the 20px scrollbar at `rect.right - 20` (`width - 21`),
            // `y = border` (2), `length = text.bottom - text.top` (`height - 5`).
            let bar_x = (list_rect.width - SCROLL_BAR_WIDTH - 1.0).max(0.0);
            let bar_h = (list_height - 5.0).max(0.0);
            let placed_bar = theme::place(bar, bar_x, 2.0, Length::Fixed(SCROLL_BAR_WIDTH), Length::Fixed(bar_h));
            Stack::with_children(vec![framed, placed_bar]).width(Length::Fill).height(Length::Fill).into()
        } else {
            theme::bevel_frame(scroll, 2.0, true)
        }
    }
}

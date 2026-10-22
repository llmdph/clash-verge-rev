use std::ops::Range;

use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, rgb, App, Context, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, ParentElement, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, StyledText,
};

use crate::app::VergeApp;
use crate::model::DirKind;
use crate::widgets::{card_bg, dark, ink, line, muted, page_frame};

impl VergeApp {
    pub(crate) fn logs_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.marked("log-paused");
        let descending = self.mark_text("log-order") == "desc";
        let filter = self.mark_text("log-filter");
        let search = self.text_search("log", &self.log_query);
        let end = if paused {
            self.mark_text("log-freeze-len").parse::<usize>().unwrap_or(self.logs.len()).min(self.logs.len())
        } else {
            self.logs.len()
        };
        let mut rows = self
            .logs
            .iter()
            .take(end)
            .filter(|entry| {
                let text_ok = search.hit(&entry.payload) || search.hit(&entry.level);
                text_ok && log_visible(&entry.level, &filter)
            })
            .cloned()
            .collect::<Vec<_>>();
        if descending {
            rows.reverse();
        }

        let handle = log_scroll();
        let shown = rows.len();
        let near = log_near_bottom(&handle);
        self.set_mark("log-stick", if near { "1" } else { "0" });
        let seen = self.mark_text("log-seen").parse::<usize>().ok();
        let was_desc = self.mark_text("log-order-seen") == "1";
        if !descending && self.marked("log-stick") && (seen != Some(shown) || was_desc) {
            handle.scroll_to_bottom();
        }
        self.set_mark("log-seen", shown.to_string());
        self.set_mark("log-order-seen", if descending { "1" } else { "0" });

        let pause_label = if paused { self.say("继续", "Resume") } else { self.say("暂停", "Pause") };
        let order_label = if descending {
            self.say("按时间正序", "Oldest first")
        } else {
            self.say("按时间倒序", "Newest first")
        };
        let mut pause = Button::new("pause-logs").xsmall().label(pause_label);
        pause = if paused { pause.primary() } else { pause.ghost() };

        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(pause.on_click(cx.listener(|this, _, _, cx| {
                if this.marked("log-paused") {
                    this.set_mark("log-paused", "0");
                    this.set_mark("log-freeze-len", "");
                } else {
                    this.set_mark("log-freeze-len", this.logs.len().to_string());
                    this.set_mark("log-paused", "1");
                }
                cx.notify();
            })))
            .child(
                Button::new("log-order")
                    .ghost()
                    .xsmall()
                    .label(order_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = if this.mark_text("log-order") == "desc" { "" } else { "desc" };
                        this.set_mark("log-order", next);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("clear-logs")
                    .ghost()
                    .xsmall()
                    .label(self.say("清除", "Clear"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.logs.clear();
                        if this.marked("log-paused") {
                            this.set_mark("log-freeze-len", "0");
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("open-log-dir")
                    .ghost()
                    .xsmall()
                    .label(self.say("打开日志目录", "Open log folder"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(crate::model::Cmd::OpenDir(DirKind::Logs));
                        cx.notify();
                    })),
            )
            .when(paused, |this| this.child(div().text_xs().text_color(muted(cx)).child(self.say("已暂停", "Paused"))));

        let tools = self.search_tools("log", cx);
        let filters = h_flex()
            .gap_1()
            .items_center()
            .flex_wrap()
            .child(self.log_filter_button("log-all", "", self.say("ALL", "ALL").to_string(), cx))
            .child(self.log_filter_button("log-debug", "debug", self.say("DEBUG", "DEBUG").to_string(), cx))
            .child(self.log_filter_button("log-info", "info", self.say("INFO", "INFO").to_string(), cx))
            .child(self.log_filter_button("log-warn", "warn", self.say("WARN", "WARN").to_string(), cx))
            .child(self.log_filter_button("log-error", "error", self.say("ERROR", "ERROR").to_string(), cx));

        let inner = if rows.is_empty() {
            v_flex()
                .w_full()
                .min_h_full()
                .flex_none()
                .items_center()
                .justify_center()
                .py(px(36.))
                .text_sm()
                .text_color(muted(cx))
                .child(self.say("空空如也", "Empty"))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .min_h_full()
                .flex_none()
                .children(rows.into_iter().map(|entry| {
                    let (name, color) = log_paint(&entry.level, cx);
                    v_flex()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(12.))
                        .py(px(8.))
                        .gap_1()
                        .border_b_1()
                        .border_color(line(cx))
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(color)
                                .child(highlighted(&name, &self.log_query, cx)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(ink(cx))
                                .whitespace_normal()
                                .child(highlighted(&entry.payload, &self.log_query, cx)),
                        )
                }))
                .into_any_element()
        };

        let list = div().relative().w_full().h(px(520.)).child(
            div()
                .id("logs-scroll")
                .size_full()
                .overflow_y_scroll()
                .rounded(px(8.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .track_scroll(&handle)
                .child(inner),
        ).vertical_scrollbar(&handle);

        page_frame(
            cx,
            self.say("日志", "Logs"),
            actions,
            v_flex().w_full().gap_2().child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(filters)
                    .child(div().flex_1().min_w(px(180.)).child(Input::new(&self.log_input).small()))
                    .child(tools),
            ).child(list),
        )
    }

    fn log_filter_button(&mut self, id: &str, value: &str, label: String, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.mark_text("log-filter") == value;
        let value = value.to_string();
        let mut button = Button::new(SharedString::from(id.to_string())).xsmall().label(label);
        button = if selected { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.set_mark("log-filter", value.clone());
            cx.notify();
        }))
    }
}

fn log_scroll() -> ScrollHandle {
    thread_local! {
        static HANDLE: ScrollHandle = ScrollHandle::new();
    }
    HANDLE.with(ScrollHandle::clone)
}

fn log_near_bottom(handle: &ScrollHandle) -> bool {
    handle.max_offset().y + handle.offset().y <= px(20.)
}

fn log_visible(level: &str, filter: &str) -> bool {
    if filter.is_empty() || filter == "all" {
        return true;
    }
    let level = level.to_ascii_lowercase();
    match filter {
        "debug" => level.contains("debug"),
        "info" => level.contains("info") || level == "inf",
        "warn" => level.contains("warn"),
        "error" | "err" => level.contains("err"),
        _ => true,
    }
}

fn log_paint(level: &str, cx: &mut Context<VergeApp>) -> (String, Hsla) {
    let raw = level.to_ascii_lowercase();
    if raw.contains("err") {
        ("ERROR".into(), rgb(0xFF453A).into())
    } else if raw.contains("warn") {
        ("WARN".into(), rgb(0xFF9F0A).into())
    } else if raw.contains("info") || raw == "inf" {
        let color = if dark(cx) { rgb(0x0A84FF) } else { rgb(0x007AFF) };
        ("INFO".into(), color.into())
    } else if raw.contains("debug") {
        ("DEBUG".into(), ink(cx))
    } else {
        (level.to_ascii_uppercase(), ink(cx))
    }
}

fn highlighted(text: &str, query: &str, cx: &App) -> StyledText {
    let mark = HighlightStyle {
        background_color: Some(rgb(0xFFEB3B).alpha(if dark(cx) { 0.25 } else { 0.56 }).into()),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(search_ranges(text, query).into_iter().map(|range| (range, mark)))
}

fn search_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = lower[from..].find(query) {
        let start = from + found;
        let end = start + query.len();
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            break;
        }
        ranges.push(start..end);
        from = end;
        if from >= lower.len() {
            break;
        }
    }
    ranges
}

use std::ops::Range;

use crate::app::VergeApp;
use crate::model::DirKind;
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, card_bg, danger_color, dark, hover_bg, info_color, ink, line, muted, page_frame_fixed,
    status_pill, success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClipboardItem, Context, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyledText, div, px, rgb,
};

#[cfg(target_os = "windows")]
const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MONO_FONT: &str = "monospace";

impl VergeApp {
    pub(crate) fn logs_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.marked("log-paused");
        let descending = self.mark_text("log-order") == "desc";
        let filter = self.mark_text("log-filter");
        let search = self.text_search("log", &self.log_query);
        let case_sensitive = self.marked("log-case");
        let whole_word = self.marked("log-word");
        let use_regex = self.marked("log-regex");
        let highlight_re = build_highlight_regex(&self.log_query, case_sensitive, whole_word, use_regex);

        let end = if paused {
            self.mark_text("log-freeze-len")
                .parse::<usize>()
                .unwrap_or(self.logs.len())
                .min(self.logs.len())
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

        let pause_label = if paused {
            self.say("继续", "Resume")
        } else {
            self.say("暂停", "Pause")
        };
        let order_label = if descending {
            self.say("最新在前", "Newest First")
        } else {
            self.say("最早在前", "Oldest First")
        };
        let mut pause_btn = Button::new("pause-logs")
            .small()
            .icon(if paused { IconName::Play } else { IconName::Pause })
            .label(pause_label);
        pause_btn = if paused {
            pause_btn.primary()
        } else {
            pause_btn.ghost()
        };

        let live_badge = if paused {
            status_pill(self.say("已暂停", "Paused"), warning_color())
        } else {
            h_flex()
                .px(px(9.))
                .py(px(3.))
                .gap(px(5.))
                .items_center()
                .rounded(px(999.))
                .bg(success_color().opacity(0.13))
                .border_1()
                .border_color(success_color().opacity(0.28))
                .child(motion::pulsing_dot("logs-live-dot", success_color(), true))
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(success_color())
                        .child(format!("{} ({shown})", self.say("实时", "Live"))),
                )
                .into_any_element()
        };

        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(live_badge)
            .child(pause_btn.on_click(cx.listener(|this, _, _, cx| {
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
                    .small()
                    .icon(if descending {
                        IconName::ArrowDownWideNarrow
                    } else {
                        IconName::ArrowUpNarrowWide
                    })
                    .label(order_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = if this.mark_text("log-order") == "desc" {
                            ""
                        } else {
                            "desc"
                        };
                        this.set_mark("log-order", next);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("clear-logs")
                    .ghost()
                    .small()
                    .icon(IconName::Trash)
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
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(self.say("日志目录", "Log Folder"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(crate::model::Cmd::OpenDir(DirKind::Logs));
                        cx.notify();
                    })),
            );

        let level_idx = match filter.as_str() {
            "debug" => 1,
            "info" => 2,
            "warn" => 3,
            "error" | "err" => 4,
            _ => 0,
        };
        let level_tabs = widgets::segmented_tabs(
            "log-level-tabs",
            vec![
                "ALL".into(),
                "DEBUG".into(),
                "INFO".into(),
                "WARN".into(),
                "ERROR".into(),
            ],
            level_idx,
            cx.listener(|this, idx: &usize, _, cx| {
                let next = match *idx {
                    1 => "debug",
                    2 => "info",
                    3 => "warn",
                    4 => "error",
                    _ => "",
                };
                this.set_mark("log-filter", next);
                cx.notify();
            }),
        );

        let tools = self.search_tools("log", cx);
        let toolbar = h_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(level_tabs)
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .child(Input::new(&self.log_input).small()),
            )
            .child(tools);

        let inner = if rows.is_empty() {
            v_flex()
                .w_full()
                .min_h_full()
                .flex_none()
                .items_center()
                .justify_center()
                .child(widgets::empty_state(
                    cx,
                    IconName::ScrollText,
                    if self.logs.is_empty() {
                        self.say("暂无日志", "No Logs Yet")
                    } else {
                        self.say("没有匹配的日志", "No Matching Logs")
                    },
                    if self.logs.is_empty() {
                        self.say(
                            "代理核心产生的实时日志将自动流式展示在此处",
                            "Live logs emitted by the proxy core will stream here automatically.",
                        )
                    } else {
                        self.say(
                            "尝试切换日志级别或调整搜索条件",
                            "Try switching log levels or adjusting your search filter.",
                        )
                    },
                    None,
                ))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .min_h_full()
                .flex_none()
                .children(rows.into_iter().enumerate().map(|(idx, entry)| {
                    let (name, color) = log_paint(&entry.level, cx);
                    let copy_line = format!("[{name}] {}", entry.payload);
                    let badge_bg = if name == "DEBUG" {
                        well_bg(cx)
                    } else {
                        color.opacity(0.14)
                    };
                    let badge_border = if name == "DEBUG" {
                        line(cx)
                    } else {
                        color.opacity(0.3)
                    };
                    h_flex()
                        .id(SharedString::from(format!("log-row-{idx}")))
                        .w_full()
                        .flex_shrink_0()
                        .px(px(12.))
                        .py(px(7.))
                        .gap_3()
                        .items_start()
                        .border_b_1()
                        .border_color(line(cx).opacity(0.6))
                        .cursor_pointer()
                        .hover(|s| s.bg(hover_bg(cx)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy_line.clone(),
                                ));
                                this.toast(true, this.say("已复制日志", "Log line copied"));
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .w(px(58.))
                                .flex_none()
                                .flex()
                                .justify_center()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(999.))
                                .bg(badge_bg)
                                .border_1()
                                .border_color(badge_border)
                                .font_family(MONO_FONT)
                                .text_size(px(10.))
                                .font_semibold()
                                .text_color(color)
                                .child(highlighted(&name, highlight_re.as_ref(), cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .font_family(MONO_FONT)
                                .text_xs()
                                .text_color(ink(cx))
                                .whitespace_normal()
                                .child(highlighted(&entry.payload, highlight_re.as_ref(), cx)),
                        )
                }))
                .into_any_element()
        };

        let list = div()
            .relative()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(
                div()
                    .id("logs-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .rounded(px(12.))
                    .bg(card_bg(cx))
                    .border_1()
                    .border_color(line(cx))
                    .when(!dark(cx), |s| s.shadow_xs())
                    .track_scroll(&handle)
                    .child(inner),
            )
            .vertical_scrollbar(&handle);

        let body = v_flex()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .gap_2()
            .overflow_hidden()
            .child(toolbar)
            .child(list);

        page_frame_fixed(cx, self.say("日志", "Logs"), actions, body)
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

fn log_paint(level: &str, cx: &Context<VergeApp>) -> (String, Hsla) {
    let raw = level.to_ascii_lowercase();
    if raw.contains("err") {
        ("ERROR".into(), danger_color())
    } else if raw.contains("warn") {
        ("WARN".into(), warning_color())
    } else if raw.contains("info") || raw == "inf" {
        ("INFO".into(), info_color())
    } else if raw.contains("debug") {
        ("DEBUG".into(), muted(cx))
    } else if raw.is_empty() {
        ("LOG".into(), muted(cx))
    } else {
        (level.to_ascii_uppercase(), muted(cx))
    }
}

fn build_highlight_regex(
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
) -> Option<regex::Regex> {
    if query.is_empty() {
        return None;
    }
    let pattern = if use_regex {
        query.to_string()
    } else if whole_word {
        format!("(?-u:\\b){}(?-u:\\b)", regex::escape(query))
    } else {
        regex::escape(query)
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .ok()
}

fn highlighted(text: &str, re: Option<&regex::Regex>, cx: &App) -> StyledText {
    let mark = HighlightStyle {
        background_color: Some(Hsla::from(rgb(0xFACC15)).opacity(if dark(cx) { 0.30 } else { 0.52 })),
        ..HighlightStyle::default()
    };
    let ranges = search_ranges(text, re);
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| (range, mark)))
}

fn search_ranges(text: &str, re: Option<&regex::Regex>) -> Vec<Range<usize>> {
    let Some(re) = re else {
        return Vec::new();
    };
    re.find_iter(text)
        .filter_map(|m| {
            let start = m.start();
            let end = m.end();
            (start < end && text.is_char_boundary(start) && text.is_char_boundary(end))
                .then_some(start..end)
        })
        .collect()
}

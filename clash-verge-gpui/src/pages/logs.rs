use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Mutex, OnceLock};

use crate::app::{VergeApp, set_input};
use crate::model::{DirKind, LogLine};
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, card_bg, danger_color, dark, hover_bg, info_color, ink, line, muted, page_frame_fixed,
    status_pill, subtle, success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyledText, div, px, rgb,
};

#[cfg(target_os = "windows")]
const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MONO_FONT: &str = "monospace";

// Independent frozen log snapshot so pausing holds steady even after the 400-line ring buffer rotates.
static FROZEN_LOGS: OnceLock<Mutex<Vec<LogLine>>> = OnceLock::new();

fn freeze_logs(logs: &VecDeque<LogLine>) {
    let lock = FROZEN_LOGS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = lock.lock() {
        guard.clear();
        guard.extend(logs.iter().cloned());
    }
}

fn clear_frozen_logs() {
    if let Some(lock) = FROZEN_LOGS.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.clear();
        }
    }
}

fn filter_frozen_logs(
    filter: &str,
    search_re: Option<&regex::Regex>,
    invalid_regex: bool,
) -> (bool, Vec<LogLine>) {
    let lock = FROZEN_LOGS.get_or_init(|| Mutex::new(Vec::new()));
    let Ok(guard) = lock.lock() else {
        return (true, Vec::new());
    };
    let source_empty = guard.is_empty();
    let rows = guard
        .iter()
        .filter(|entry| log_entry_matches(entry, filter, search_re, invalid_regex))
        .cloned()
        .collect();
    (source_empty, rows)
}

impl VergeApp {
    pub(crate) fn logs_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.marked("log-paused");
        let descending = self.mark_text("log-order") == "desc";
        let filter = self.mark_text("log-filter");
        let case_sensitive = self.marked("log-case");
        let whole_word = self.marked("log-word");
        let use_regex = self.marked("log-regex");
        let (search_re, invalid_regex) =
            compile_log_regex(&self.log_query, case_sensitive, whole_word, use_regex);

        let (source_empty, mut rows) = if paused {
            filter_frozen_logs(&filter, search_re.as_ref(), invalid_regex)
        } else {
            let empty = self.logs.is_empty();
            let filtered = self
                .logs
                .iter()
                .filter(|entry| log_entry_matches(entry, &filter, search_re.as_ref(), invalid_regex))
                .cloned()
                .collect::<Vec<_>>();
            (empty, filtered)
        };

        let shown = rows.len();
        let tail_sig = match (rows.first(), rows.last()) {
            (Some(first), Some(last)) => format!(
                "{shown}|{}|{}|{}|{}",
                first.level, first.payload, last.level, last.payload
            ),
            _ => "0".to_string(),
        };
        if descending {
            rows.reverse();
        }

        let handle = log_scroll();
        let near = log_near_bottom(&handle);
        self.set_mark("log-stick", if near { "1" } else { "0" });
        let prev_sig = self.mark_text("log-seen");
        let was_desc = self.mark_text("log-order-seen") == "1";
        if !descending && self.marked("log-stick") && (prev_sig != tail_sig || was_desc) {
            handle.scroll_to_bottom();
        }
        self.set_mark("log-seen", tail_sig);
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
        } else if !self.snap.core_ok {
            status_pill(self.say("服务已停止", "Stopped"), danger_color())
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
                    clear_frozen_logs();
                } else {
                    freeze_logs(&this.logs);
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
                            clear_frozen_logs();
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

        let has_query = !self.log_query.is_empty();
        let tools = self.log_search_tools(invalid_regex, cx);
        let toolbar = h_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(level_tabs)
            .child(
                div().flex_1().min_w(px(180.)).child(
                    Input::new(&self.log_input)
                        .small()
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(subtle(cx)))
                        .when(has_query, |input| {
                            input.suffix(
                                Button::new("log-search-clear")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .tooltip(self.say("清空搜索", "Clear search"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        set_input(&this.log_input, "", window, cx);
                                        this.log_query.clear();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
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
                    if source_empty {
                        self.say("暂无日志", "No Logs Yet")
                    } else {
                        self.say("没有匹配的日志", "No Matching Logs")
                    },
                    if source_empty {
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
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_line.clone()));
                            this.toast(true, this.say("已复制日志", "Log line copied"));
                            cx.notify();
                        }))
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
                                .child(highlighted(&name, search_re.as_ref(), cx)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .font_family(MONO_FONT)
                                .text_xs()
                                .text_color(ink(cx))
                                .whitespace_normal()
                                .child(highlighted(&entry.payload, search_re.as_ref(), cx)),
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

    fn log_search_tools(&mut self, invalid: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut row = h_flex().gap_1().items_center();
        for (flag, zh, en) in [("case", "Aa", "Aa"), ("word", "全字", "Word"), ("regex", ".*", ".*")]
        {
            let on = self.marked(&format!("log-{flag}"));
            let key = format!("log-{flag}");
            let label = self.say(zh, en).to_string();
            let tip = match flag {
                "case" => self.say("区分大小写", "Match Case"),
                "word" => self.say("全字匹配", "Match Whole Word"),
                _ => self.say("正则表达式", "Use Regular Expression"),
            };
            let mut button = Button::new(SharedString::from(format!("search-log-{flag}")))
                .xsmall()
                .tooltip(tip)
                .label(SharedString::from(label));
            button = if on { button.primary() } else { button.ghost() };
            row = row.child(button.on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_mark(&key);
                cx.notify();
            })));
        }
        if invalid {
            row = row.child(
                div()
                    .text_xs()
                    .text_color(danger_color())
                    .child(self.say("无效正则", "Invalid regex")),
            );
        }
        row.into_any_element()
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

fn log_level_label(level: &str) -> String {
    let raw = level.to_ascii_lowercase();
    if raw.contains("err") {
        "ERROR".into()
    } else if raw.contains("warn") {
        "WARN".into()
    } else if raw.contains("info") || raw == "inf" {
        "INFO".into()
    } else if raw.contains("debug") {
        "DEBUG".into()
    } else if raw.is_empty() {
        "LOG".into()
    } else {
        level.to_ascii_uppercase()
    }
}

fn log_visible(level: &str, filter: &str) -> bool {
    if filter.is_empty() || filter == "all" {
        return true;
    }
    let label = log_level_label(level);
    let raw = level.to_ascii_lowercase();
    match filter {
        "debug" => label == "DEBUG" || raw.contains("debug"),
        "info" => label == "INFO" || raw.contains("info") || raw == "inf",
        "warn" => label == "WARN" || raw.contains("warn"),
        "error" | "err" => label == "ERROR" || raw.contains("err"),
        _ => true,
    }
}

fn log_entry_matches(
    entry: &LogLine,
    filter: &str,
    search_re: Option<&regex::Regex>,
    invalid_regex: bool,
) -> bool {
    if invalid_regex || !log_visible(&entry.level, filter) {
        return false;
    }
    let Some(re) = search_re else {
        return true;
    };
    re.is_match(&entry.payload)
        || re.is_match(&entry.level)
        || re.is_match(&log_level_label(&entry.level))
}

fn log_paint(level: &str, cx: &Context<VergeApp>) -> (String, Hsla) {
    let label = log_level_label(level);
    let color = match label.as_str() {
        "ERROR" => danger_color(),
        "WARN" => warning_color(),
        "INFO" => info_color(),
        _ => muted(cx),
    };
    (label, color)
}

fn compile_log_regex(
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
) -> (Option<regex::Regex>, bool) {
    if query.is_empty() {
        return (None, false);
    }
    let pattern = if use_regex {
        query.to_string()
    } else if whole_word {
        format!("(?-u:\\b){}(?-u:\\b)", regex::escape(query))
    } else {
        regex::escape(query)
    };
    match regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
    {
        Ok(re) => (Some(re), false),
        Err(_) => (None, true),
    }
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

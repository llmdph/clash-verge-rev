use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::app::VergeApp;
use crate::model::{Cmd, UnlockRow};
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, accent, card_bg, danger_color, dark, hover_bg, info_color, ink, line, line_strong, muted,
    page_frame, status_pill, subtle, success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement as _, div, px, rgb,
};

// Snapshot of pre-run (status, time) per service while Test All is running so progress updates cleanly on re-runs.
static UNLOCK_RUN_BASELINE: OnceLock<Mutex<HashMap<String, (String, String)>>> = OnceLock::new();

fn capture_unlock_baseline(rows: &[UnlockRow]) {
    let lock = UNLOCK_RUN_BASELINE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = lock.lock() {
        guard.clear();
        for row in rows {
            guard.insert(
                row.name.to_ascii_lowercase(),
                (row.status.clone(), row.time.clone()),
            );
        }
    }
}

fn clear_unlock_baseline() {
    if let Some(lock) = UNLOCK_RUN_BASELINE.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.clear();
        }
    }
}

fn row_pending_in_batch(row: &UnlockRow) -> bool {
    if is_pending(&row.status) {
        return true;
    }
    let Some(lock) = UNLOCK_RUN_BASELINE.get() else {
        return false;
    };
    let Ok(guard) = lock.lock() else {
        return false;
    };
    guard
        .get(&row.name.to_ascii_lowercase())
        .is_some_and(|(status, time)| *status == row.status && *time == row.time)
}

impl VergeApp {
    pub(crate) fn unlock_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.unlock_busy || self.busy("unlock-all");
        if !busy {
            clear_unlock_baseline();
        }
        let rows = merge_rows(&self.unlocks);
        let total = rows.len();
        let any_single_busy = self.any_unlock_item_busy();
        let completed_progress = if busy {
            rows.iter().filter(|r| !row_pending_in_batch(r)).count()
        } else {
            0
        };

        let mut supported_count = 0usize;
        let mut limited_count = 0usize;
        let mut unsupported_count = 0usize;
        let mut pending_count = 0usize;
        for row in &rows {
            match unlock_bucket(&row.status) {
                UnlockBucket::Supported => supported_count += 1,
                UnlockBucket::Limited => limited_count += 1,
                UnlockBucket::Unsupported => unsupported_count += 1,
                UnlockBucket::Pending => pending_count += 1,
            }
        }

        let active_filter = self.mark_text("unlock-filter");
        let filtered_rows: Vec<UnlockRow> = rows
            .iter()
            .filter(|row| unlock_filter_matches(&row.status, &active_filter))
            .cloned()
            .collect();

        let test_all_label = if busy {
            format!(
                "{} ({completed_progress} / {total})",
                self.say("测试中", "Testing")
            )
        } else {
            self.say("测试全部", "Test All").to_string()
        };

        let mut test_all_btn = Button::new("unlock-all")
            .primary()
            .small()
            .disabled(total == 0 || busy || any_single_busy)
            .loading(busy)
            .label(test_all_label);
        if !busy {
            test_all_btn = test_all_btn.icon(IconName::Play);
        }
        let actions = h_flex()
            .gap_2()
            .items_center()
            .when(busy && total > 0, |row_el| {
                row_el.child(
                    h_flex()
                        .px(px(10.))
                        .py(px(4.))
                        .gap(px(6.))
                        .items_center()
                        .rounded(px(999.))
                        .bg(accent(cx).opacity(0.13))
                        .border_1()
                        .border_color(accent(cx).opacity(0.28))
                        .child(motion::spinning_icon(
                            "unlock-all-spin",
                            IconName::RefreshCw,
                            accent(cx),
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(accent(cx))
                                .child(format!("{completed_progress} / {total}")),
                        ),
                )
            })
            .child(test_all_btn.on_click(cx.listener(|this, _, _, cx| {
                if this.unlock_busy || this.busy("unlock-all") || this.any_unlock_item_busy() {
                    return;
                }
                let all_rows = merge_rows(&this.unlocks);
                capture_unlock_baseline(&all_rows);
                this.unlock_busy = true;
                this.request("unlock-all", Cmd::UnlockAll);
                cx.notify();
            })));

        let summary_bar = h_flex()
            .w_full()
            .p(px(10.))
            .gap_2()
            .items_center()
            .justify_between()
            .flex_wrap()
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .when(!dark(cx), |s| s.shadow_xs())
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .flex_wrap()
                    .child(self.unlock_filter_pill(
                        "all",
                        "",
                        self.say("全部", "All"),
                        total,
                        accent(cx),
                        IconName::Layers,
                        cx,
                    ))
                    .child(self.unlock_filter_pill(
                        "supported",
                        "supported",
                        self.say("支持", "Supported"),
                        supported_count,
                        success_color(),
                        IconName::CircleCheck,
                        cx,
                    ))
                    .child(self.unlock_filter_pill(
                        "limited",
                        "limited",
                        self.say("受限", "Limited"),
                        limited_count,
                        warning_color(),
                        IconName::TriangleAlert,
                        cx,
                    ))
                    .child(self.unlock_filter_pill(
                        "unsupported",
                        "unsupported",
                        self.say("不支持", "Unsupported"),
                        unsupported_count,
                        danger_color(),
                        IconName::CircleX,
                        cx,
                    ))
                    .child(self.unlock_filter_pill(
                        "pending",
                        "pending",
                        self.say("待检测", "Pending"),
                        pending_count,
                        muted(cx),
                        IconName::Clock,
                        cx,
                    )),
            )
            .when(total > 0, |bar| {
                let checked = total.saturating_sub(pending_count);
                let ratio_text = if self.en() {
                    format!("{checked} / {total} checked")
                } else {
                    format!("已检测 {checked} / {total}")
                };
                bar.child(status_pill(ratio_text, accent(cx)))
            });

        let grid: AnyElement = if total == 0 {
            div()
                .w_full()
                .rounded(px(12.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .child(widgets::empty_state(
                    cx,
                    IconName::LockOpen,
                    self.say("暂无解锁测试项目", "No Unlock Test Items"),
                    self.say(
                        "当前版本未加载可用的流媒体检测列表",
                        "No media unlock checks are available.",
                    ),
                    None,
                ))
                .into_any_element()
        } else if filtered_rows.is_empty() {
            let show_all = Button::new("unlock-show-all")
                .small()
                .ghost()
                .label(self.say("显示全部", "Show All"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_mark("unlock-filter", "");
                    cx.notify();
                }))
                .into_any_element();
            div()
                .w_full()
                .rounded(px(12.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .child(widgets::empty_state(
                    cx,
                    IconName::LockOpen,
                    self.say("该分类下暂无项目", "No Services in This Category"),
                    self.say(
                        "切换其他筛选条件或运行全部测试以更新结果",
                        "Switch filter categories or run Test All to refresh results.",
                    ),
                    Some(show_all),
                ))
                .into_any_element()
        } else {
            let cards: Vec<AnyElement> = filtered_rows
                .iter()
                .map(|row| {
                    let item_busy =
                        self.item_busy(&row.name) || (busy && row_pending_in_batch(row));
                    self.unlock_card(cx, row, item_busy, busy)
                })
                .collect();
            h_flex()
                .w_full()
                .gap_3()
                .flex_wrap()
                .items_stretch()
                .children(cards)
                .into_any_element()
        };

        let body = v_flex().w_full().gap_3().child(summary_bar).child(grid);
        page_frame(cx, self.say("解锁测试", "Unlock Test"), actions, body)
    }

    fn unlock_filter_pill(
        &mut self,
        id: &'static str,
        value: &'static str,
        label: &str,
        count: usize,
        color: Hsla,
        icon: IconName,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.mark_text("unlock-filter") == value;
        let next_value = value.to_string();
        let is_dark = dark(cx);
        let pill_bg = if selected {
            color.opacity(if is_dark { 0.22 } else { 0.14 })
        } else {
            well_bg(cx).opacity(0.65)
        };
        let pill_border = if selected {
            color.opacity(0.6)
        } else {
            line(cx)
        };
        let pill_hover_bg = if selected {
            color.opacity(if is_dark { 0.28 } else { 0.18 })
        } else {
            hover_bg(cx)
        };
        let pill_hover_border = if selected {
            color.opacity(0.75)
        } else {
            line_strong(cx)
        };
        h_flex()
            .id(SharedString::from(format!("unlock-filter-{id}")))
            .px(px(10.))
            .py(px(5.))
            .gap(px(6.))
            .items_center()
            .rounded(px(999.))
            .cursor_pointer()
            .border_1()
            .bg(pill_bg)
            .border_color(pill_border)
            .hover(move |s| s.bg(pill_hover_bg).border_color(pill_hover_border))
            .child(Icon::new(icon).xsmall().text_color(color))
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(if selected { color } else { ink(cx) })
                    .child(label.to_string()),
            )
            .child(
                div()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(999.))
                    .bg(if selected {
                        color.opacity(0.18)
                    } else {
                        card_bg(cx)
                    })
                    .text_size(px(10.))
                    .font_semibold()
                    .text_color(if selected { color } else { subtle(cx) })
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_mark("unlock-filter", next_value.clone());
                cx.notify();
            }))
            .into_any_element()
    }

    fn item_busy(&self, name: &str) -> bool {
        let needle = format!("unlock:{name}");
        self.jobs
            .iter()
            .any(|(key, count)| *count > 0 && key.eq_ignore_ascii_case(&needle))
    }

    fn any_unlock_item_busy(&self) -> bool {
        self.jobs
            .iter()
            .any(|(key, count)| *count > 0 && key.starts_with("unlock:"))
    }

    fn unlock_card(
        &mut self,
        cx: &mut Context<Self>,
        row: &UnlockRow,
        item_busy: bool,
        batch_busy: bool,
    ) -> AnyElement {
        let (label, color, strip_color, status_icon) = status_paint(self, &row.status, cx);
        let name = row.name.clone();
        let region = row.region.clone();
        let time = if row.time.is_empty() {
            "—".to_string()
        } else {
            row.time.clone()
        };
        let status_text = if item_busy {
            self.say("检测中...", "Testing...").to_string()
        } else {
            label
        };
        let pill_color = if item_busy { accent(cx) } else { color };
        let active_strip = if item_busy { accent(cx) } else { strip_color };
        let refresh_name = name.clone();
        let refresh_tip = self.say("重新检测", "Test service");

        let refresh_control: AnyElement = if item_busy {
            div()
                .w(px(28.))
                .h(px(28.))
                .flex_none()
                .rounded(px(999.))
                .flex()
                .items_center()
                .justify_center()
                .bg(accent(cx).opacity(0.12))
                .child(motion::spinning_icon(
                    SharedString::from(format!("unlock-spin-{name}")),
                    IconName::RefreshCw,
                    accent(cx),
                ))
                .into_any_element()
        } else {
            Button::new(SharedString::from(format!("unlock-one-{name}")))
                .xsmall()
                .ghost()
                .icon(IconName::RefreshCw)
                .tooltip(refresh_tip)
                .disabled(batch_busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.unlock_busy || this.busy("unlock-all") || this.item_busy(&refresh_name)
                    {
                        return;
                    }
                    this.request(
                        format!("unlock:{refresh_name}"),
                        Cmd::UnlockOne(refresh_name.clone()),
                    );
                    cx.notify();
                }))
                .into_any_element()
        };

        let status_badge = unlock_status_pill(
            if item_busy { IconName::Clock } else { status_icon },
            status_text,
            pill_color,
        );

        let card_hover_border = line_strong(cx);
        let card_hover_bg = hover_bg(cx).opacity(if dark(cx) { 0.85 } else { 0.5 });

        h_flex()
            .w(px(300.))
            .min_w(px(260.))
            .flex_grow(1.)
            .items_stretch()
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .when(!dark(cx), |s| s.shadow_xs())
            .hover(move |s| s.border_color(card_hover_border).bg(card_hover_bg))
            .overflow_hidden()
            .child(div().w(px(4.)).flex_none().bg(active_strip))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .justify_between()
                    .child(
                        v_flex()
                            .w_full()
                            .min_w(px(0.))
                            .p(px(14.))
                            .gap(px(10.))
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w(px(0.))
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .text_sm()
                                            .font_semibold()
                                            .text_ellipsis()
                                            .text_color(ink(cx))
                                            .child(name),
                                    )
                                    .child(refresh_control),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w(px(0.))
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .items_center()
                                    .child(status_badge)
                                    .when(!region.is_empty(), |this| {
                                        this.child(region_chip(region, cx))
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .min_w(px(0.))
                            .px(px(14.))
                            .py(px(8.))
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .border_t_1()
                            .border_color(line(cx).opacity(0.7))
                            .bg(well_bg(cx).opacity(0.4))
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .gap(px(4.))
                                    .items_center()
                                    .text_color(subtle(cx))
                                    .child(Icon::new(IconName::Clock).xsmall())
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .child(self.say("上次检测", "Last checked")),
                                    ),
                            )
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .text_size(px(11.))
                                    .text_color(muted(cx))
                                    .text_ellipsis()
                                    .child(time),
                            ),
                    ),
            )
            .into_any_element()
    }
}

enum UnlockBucket {
    Supported,
    Limited,
    Unsupported,
    Pending,
}

fn unlock_bucket(status: &str) -> UnlockBucket {
    if is_pending(status) {
        UnlockBucket::Pending
    } else if matches!(
        status,
        "Yes" | "可用" | "支持" | "Completed" | "完成" | "检测完成"
    ) {
        UnlockBucket::Supported
    } else if matches!(
        status,
        "Risky"
            | "存在风险"
            | "Originals Only"
            | "仅自制内容"
            | "仅限原创"
            | "Soon"
            | "即将支持"
    ) {
        UnlockBucket::Limited
    } else {
        UnlockBucket::Unsupported
    }
}

fn unlock_filter_matches(status: &str, filter: &str) -> bool {
    match filter {
        "supported" => matches!(unlock_bucket(status), UnlockBucket::Supported),
        "limited" => matches!(unlock_bucket(status), UnlockBucket::Limited),
        "unsupported" => matches!(unlock_bucket(status), UnlockBucket::Unsupported),
        "pending" => matches!(unlock_bucket(status), UnlockBucket::Pending),
        _ => true,
    }
}

fn merge_rows(unlocks: &[UnlockRow]) -> Vec<UnlockRow> {
    let mut rows = default_rows();
    for found in unlocks {
        if let Some(slot) = rows
            .iter_mut()
            .find(|row| row.name.eq_ignore_ascii_case(&found.name))
        {
            if !is_pending(&found.status) || is_pending(&slot.status) {
                let name = slot.name.clone();
                *slot = found.clone();
                slot.name = name;
            }
        } else {
            rows.push(found.clone());
        }
    }
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    rows
}

fn default_rows() -> Vec<UnlockRow> {
    clash_verge_media_unlock::default_unlock_items()
        .into_iter()
        .map(|item| UnlockRow {
            name: item.name,
            status: item.status,
            region: String::new(),
            time: String::new(),
        })
        .collect()
}

fn is_pending(status: &str) -> bool {
    matches!(status, "Pending" | "等待" | "待检测" | "")
}

fn status_paint(
    app: &VergeApp,
    status: &str,
    cx: &Context<VergeApp>,
) -> (String, Hsla, Hsla, IconName) {
    let say = |zh: &'static str, en: &'static str| app.say(zh, en).to_string();
    let green = success_color();
    let red = danger_color();
    let amber = warning_color();
    let blue = info_color();
    let gray = muted(cx);
    let pending_strip = line_strong(cx);

    match status {
        "Yes" | "可用" | "支持" => (say("支持", "Yes"), green, green, IconName::CircleCheck),
        "Completed" | "完成" | "检测完成" => {
            (say("检测完成", "Completed"), blue, blue, IconName::CircleCheck)
        }
        "No" | "不可用" | "不支持" => (say("不支持", "No"), red, red, IconName::CircleX),
        "Blocked" | "已封锁" => (say("已封锁", "Blocked"), red, red, IconName::CircleX),
        "Failed" | "失败" | "测试失败" => {
            (say("测试失败", "Failed"), red, red, IconName::CircleX)
        }
        "Disallowed ISP" | "运营商不允许" | "不允许的 ISP" => (
            say("不允许的 ISP", "Disallowed ISP"),
            red,
            red,
            IconName::CircleX,
        ),
        "No (IP Banned By Disney+)" => (
            say("不支持（Disney+ 封禁 IP）", "No (IP Banned By Disney+)"),
            red,
            red,
            IconName::CircleX,
        ),
        "No (Service Not Available)" => (
            say("不支持（服务不可用）", "No (Service Not Available)"),
            red,
            red,
            IconName::CircleX,
        ),
        "Unsupported Country/Region" | "地区不支持" | "不支持的国家/地区" => (
            say("不支持的国家/地区", "Unsupported Country/Region"),
            red,
            red,
            IconName::CircleX,
        ),
        "Failed (Network Connection)" => (
            say("测试失败（网络连接问题）", "Failed (Network Connection)"),
            red,
            red,
            IconName::CircleX,
        ),
        "Risky" | "存在风险" => (
            say("存在风险", "Risky"),
            amber,
            amber,
            IconName::TriangleAlert,
        ),
        "Originals Only" | "仅自制内容" | "仅限原创" => (
            say("仅限原创", "Originals Only"),
            amber,
            amber,
            IconName::TriangleAlert,
        ),
        "Soon" | "即将支持" => (
            say("即将支持", "Soon"),
            amber,
            amber,
            IconName::TriangleAlert,
        ),
        "Pending" | "等待" | "待检测" | "" => (
            say("待检测", "Pending"),
            gray,
            pending_strip,
            IconName::Clock,
        ),
        other if other.starts_with("Failed") || other.starts_with("No ") => {
            (other.to_string(), red, red, IconName::CircleX)
        }
        other => (other.to_string(), gray, pending_strip, IconName::Clock),
    }
}

fn unlock_status_pill(icon: IconName, text: String, color: Hsla) -> AnyElement {
    h_flex()
        .max_w_full()
        .min_w(px(0.))
        .overflow_hidden()
        .px(px(8.))
        .py(px(3.))
        .gap(px(5.))
        .items_center()
        .rounded(px(999.))
        .bg(color.opacity(0.14))
        .border_1()
        .border_color(color.opacity(0.28))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .child(Icon::new(icon).xsmall().text_color(color)),
        )
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_xs()
                .font_medium()
                .text_ellipsis()
                .text_color(color)
                .child(text),
        )
        .into_any_element()
}

fn region_chip(text: String, cx: &Context<VergeApp>) -> AnyElement {
    let color: Hsla = if dark(cx) {
        rgb(0x38BDF8).into()
    } else {
        rgb(0x0284C7).into()
    };
    h_flex()
        .max_w_full()
        .min_w(px(0.))
        .overflow_hidden()
        .px(px(8.))
        .py(px(3.))
        .gap(px(4.))
        .items_center()
        .rounded(px(999.))
        .bg(color.opacity(0.12))
        .border_1()
        .border_color(color.opacity(0.3))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .child(Icon::new(IconName::Globe).xsmall().text_color(color)),
        )
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_xs()
                .font_medium()
                .text_ellipsis()
                .text_color(color)
                .child(text),
        )
        .into_any_element()
}

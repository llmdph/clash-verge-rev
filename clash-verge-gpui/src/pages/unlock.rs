use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, Hsla, IntoElement, ParentElement, SharedString};

use crate::app::VergeApp;
use crate::model::{Cmd, UnlockRow};
use crate::widgets::{card_bg, ink, line, muted, page_frame};

impl VergeApp {
    pub(crate) fn unlock_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.unlock_busy || self.busy("unlock-all");
        let rows = merge_rows(&self.unlocks);
        let empty = rows.is_empty();
        let actions = Button::new("unlock-all")
            .primary()
            .small()
            .loading(busy)
            .label(if busy { self.say("测试中...", "Testing...") } else { self.say("测试全部", "Test All") })
            .on_click(cx.listener(|this, _, _, cx| {
                if this.unlock_busy || this.marks.keys().any(|key| key.starts_with("unlock-busy-")) {
                    return;
                }
                this.unlock_busy = true;
                this.request("unlock-all", Cmd::UnlockAll);
                cx.notify();
            }));
        let body = if empty {
            div()
                .w_full()
                .py(px(48.))
                .text_center()
                .text_sm()
                .text_color(muted(cx))
                .child(self.say("暂无解锁测试项目", "No unlock test items"))
                .into_any_element()
        } else {
            let mut cards = Vec::new();
            for row in rows {
                let item_busy = busy || self.item_busy(&row.name);
                cards.push(self.unlock_card(cx, &row, item_busy).into_any_element());
            }
            h_flex().w_full().flex_wrap().gap_3().items_start().children(cards).into_any_element()
        };
        page_frame(cx, self.say("解锁测试", "Unlock Test"), actions, body)
    }

    fn item_busy(&self, name: &str) -> bool {
        self.marked(&format!("unlock-busy-{name}")) || self.busy(&format!("unlock:{name}"))
    }

    fn unlock_card(&mut self, cx: &mut Context<Self>, row: &UnlockRow, item_busy: bool) -> impl IntoElement {
        let (label, color, border) = status_paint(self, &row.status);
        let name = row.name.clone();
        let region = row.region.clone();
        let time = if row.time.is_empty() { "-- --".to_string() } else { row.time.clone() };
        let show_pending = item_busy && is_pending(&row.status);
        let status_text = if show_pending { self.say("测试中...", "Testing...").to_string() } else { label };
        let status_color: Hsla = if show_pending { rgb(0x8E8E93).into() } else { color };
        h_flex()
            .w(px(280.))
            .flex_grow(1.)
            .rounded(px(8.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .overflow_hidden()
            .child(div().w(px(4.)).flex_none().h_full().bg(border))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        v_flex()
                            .p(px(12.))
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().min_w(px(0.)).text_base().font_semibold().text_ellipsis().text_color(ink(cx)).child(name.clone()))
                                    .child(
                                        Button::new(SharedString::from(format!("unlock-one-{name}")))
                                            .xsmall()
                                            .ghost()
                                            .loading(item_busy)
                                            .label(if item_busy { self.say("测试中...", "Testing...") } else { self.say("测试", "Test") })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.unlock_busy || this.item_busy(&name) {
                                                    return;
                                                }
                                                this.set_mark(format!("unlock-busy-{name}"), "1");
                                                this.request(format!("unlock:{name}"), Cmd::UnlockOne(name.clone()));
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .child(status_chip(status_text, status_color))
                                    .when(!region.is_empty(), |this| this.child(region_chip(region))),
                            ),
                    )
                    .child(div().mx(px(8.)).h(px(1.)).bg(line(cx)))
                    .child(div().px(px(12.)).py(px(6.)).w_full().text_right().text_xs().text_color(muted(cx)).child(time)),
            )
    }
}

fn merge_rows(unlocks: &[UnlockRow]) -> Vec<UnlockRow> {
    let mut rows = default_rows();
    for found in unlocks {
        if let Some(slot) = rows.iter_mut().find(|row| row.name.eq_ignore_ascii_case(&found.name)) {
            if !is_pending(&found.status) || is_pending(&slot.status) {
                let name = slot.name.clone();
                *slot = found.clone();
                slot.name = name;
            }
        } else {
            rows.push(found.clone());
        }
    }
    rows.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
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

fn status_paint(app: &VergeApp, status: &str) -> (String, Hsla, Hsla) {
    let say = |zh: &'static str, en: &'static str| app.say(zh, en).to_string();
    let green: Hsla = rgb(0x34C759).into();
    let red: Hsla = rgb(0xFF453A).into();
    let orange: Hsla = rgb(0xFF9F0A).into();
    let blue: Hsla = rgb(0x0A84FF).into();
    let gray: Hsla = rgb(0x8E8E93).into();
    match status {
        "Yes" | "可用" | "支持" => (say("支持", "Yes"), green, green),
        "No" | "不可用" | "不支持" => (say("不支持", "No"), red, red),
        "Failed" | "失败" | "测试失败" => (say("测试失败", "Failed"), red, red),
        "Completed" | "完成" | "检测完成" => (say("检测完成", "Completed"), blue, blue),
        "Disallowed ISP" | "运营商不允许" | "不允许的 ISP" => (say("不允许的 ISP", "Disallowed ISP"), red, red),
        "Originals Only" | "仅自制内容" | "仅限原创" => (say("仅限原创", "Originals Only"), orange, orange),
        "No (IP Banned By Disney+)" => (say("不支持（IP 被 Disney+ 禁止）", "No (IP Banned By Disney+)"), red, red),
        "Unsupported Country/Region" | "地区不支持" | "不支持的国家/地区" => (say("不支持的国家/地区", "Unsupported Country/Region"), red, red),
        "Failed (Network Connection)" => (say("测试失败（网络连接问题）", "Failed (Network Connection)"), red, red),
        "Pending" | "等待" | "待检测" | "" => (say("待检测", "Pending"), gray, rgb(0xD1D1D6).into()),
        other if other.contains("Failed") => (other.to_string(), red, red),
        other => (other.to_string(), gray, rgb(0xD1D1D6).into()),
    }
}

fn status_chip(text: String, color: Hsla) -> impl IntoElement {
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(color.opacity(0.16))
        .text_xs()
        .font_medium()
        .text_color(color)
        .child(text)
}

fn region_chip(text: String) -> impl IntoElement {
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(999.))
        .border_1()
        .border_color(rgb(0x64D2FF))
        .text_xs()
        .text_color(rgb(0x64D2FF))
        .child(text)
}

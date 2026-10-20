use std::time::{SystemTime, UNIX_EPOCH};

use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, Hsla, IntoElement, ParentElement, SharedString, Window};

use crate::app::VergeApp;
use crate::model::{Cmd, Page, ProviderInfo};
use crate::widgets::{card_bg, ink, line, muted, page_frame};

impl VergeApp {
    pub(crate) fn rules_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.rule_query.to_lowercase();
        let matched = self
            .snap
            .rules
            .iter()
            .enumerate()
            .filter(|(_, row)| query.is_empty() || row.payload.to_lowercase().contains(&query))
            .map(|(index, row)| (index + 1, row.clone()))
            .collect::<Vec<_>>();
        let hidden = matched.len().saturating_sub(300);
        let rows = matched.into_iter().take(300).collect::<Vec<_>>();
        let count = self.snap.rules.len();
        let core_ok = self.snap.core_ok;
        let has_providers = !self.snap.rule_providers.is_empty();

        let list = if !core_ok {
            v_flex()
                .w_full()
                .items_center()
                .gap_3()
                .py(px(36.))
                .child(div().text_base().font_semibold().text_color(ink(cx)).child(self.say("代理服务未运行", "Service stopped")))
                .child(
                    Button::new("rules-open-logs")
                        .primary()
                        .small()
                        .label(self.say("打开日志", "Open logs"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = Page::Logs;
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else if rows.is_empty() {
            div()
                .w_full()
                .py(px(36.))
                .text_center()
                .text_sm()
                .text_color(muted(cx))
                .child(self.say("暂无规则", "No rules"))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .rounded(px(8.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .overflow_hidden()
                .children(rows.into_iter().map(|(index, row)| {
                    let payload = if row.payload.is_empty() { "—".to_string() } else { row.payload.clone() };
                    let kind = if row.kind.is_empty() { "—".to_string() } else { row.kind.clone() };
                    let proxy = if row.proxy.is_empty() { "—".to_string() } else { row.proxy.clone() };
                    let proxy_color = rule_proxy_color(&row.proxy, cx);
                    h_flex()
                        .w_full()
                        .px(px(16.))
                        .py(px(4.))
                        .gap_4()
                        .items_center()
                        .border_b_1()
                        .border_color(line(cx))
                        .child(div().w(px(30.)).flex_none().text_sm().text_center().text_color(muted(cx)).child(index.to_string()))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap_1()
                                .child(div().text_sm().font_medium().text_color(ink(cx)).whitespace_normal().child(payload))
                                .child(
                                    h_flex()
                                        .gap_6()
                                        .items_center()
                                        .child(div().min_w(px(120.)).text_sm().text_color(muted(cx)).whitespace_normal().child(kind))
                                        .child(div().text_sm().text_color(proxy_color).whitespace_normal().child(proxy)),
                                ),
                        )
                }))
                .into_any_element()
        };

        let body = v_flex()
            .w_full()
            .gap_2()
            .child(div().w_full().child(Input::new(&self.rule_input).small()))
            .child(list)
            .when(core_ok && hidden > 0, |this| {
                this.child(div().text_xs().text_color(muted(cx)).child(self.say(
                    "仅显示前 300 条，请用搜索缩小范围",
                    "Showing the first 300. Search to narrow them.",
                )))
            });

        let count_label = format!("{} {}", count, self.say("条规则", "rules"));
        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(div().text_sm().text_color(muted(cx)).child(count_label))
            .when(has_providers, |this| {
                this.child(
                    Button::new("open-rule-providers")
                        .small()
                        .ghost()
                        .label(self.say("规则集合", "Rule Provider"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("rule-providers", "1");
                            cx.notify();
                        })),
                )
            });

        div()
            .relative()
            .size_full()
            .child(page_frame(cx, self.say("规则", "Rules"), actions, body))
            .when(self.marked("rule-providers"), |this| this.child(self.rule_provider_dialog(cx)))
    }

    fn rule_provider_dialog(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let providers = self.snap.rule_providers.clone();
        let english = self.en();
        let mut rows = Vec::new();
        for provider in providers {
            rows.push(self.rule_provider_row(provider, english, cx).into_any_element());
        }
        div().absolute().inset_0().bg(rgb(0x000000).opacity(0.45)).items_center().justify_center().child(
            v_flex()
                .w(px(560.))
                .max_h(px(640.))
                .bg(card_bg(cx))
                .rounded(px(12.))
                .p(px(14.))
                .gap_2()
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(div().font_semibold().text_color(ink(cx)).child(self.say("规则集合", "Rule Providers")))
                        .child(
                            Button::new("update-all-rule-providers")
                                .primary()
                                .small()
                                .label(self.say("更新全部", "Update All"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let names = this.snap.rule_providers.iter().map(|item| (item.name.clone(), item.updated.clone())).collect::<Vec<_>>();
                                    if names.is_empty() {
                                        this.toast(false, this.say("没有可更新的规则集合", "No providers available to update"));
                                    } else {
                                        for (name, updated) in names {
                                            this.mark_provider_updating(&name, &updated);
                                            this.send(Cmd::UpdateProvider { rules: true, name });
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h(px(180.))
                        .overflow_y_scrollbar()
                        .child(v_flex().w_full().gap_2().children(rows)),
                )
                .child(
                    h_flex().justify_end().child(
                        Button::new("close-rule-providers")
                            .small()
                            .ghost()
                            .label(self.say("关闭", "Close"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_mark("rule-providers", "0");
                                cx.notify();
                            })),
                    ),
                ),
        )
    }

    fn rule_provider_row(&mut self, provider: ProviderInfo, english: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let name = provider.name.clone();
        let updated = provider.updated.clone();
        let busy = self.provider_busy(&name, &updated);
        let when = relative_time(&provider.updated, english);
        let count = provider.count.to_string();
        let vehicle = if provider.vehicle.is_empty() { "—".to_string() } else { provider.vehicle.clone() };
        let behavior = if provider.behavior.is_empty() { "—".to_string() } else { provider.behavior.clone() };
        h_flex()
            .w_full()
            .px(px(12.))
            .py(px(8.))
            .gap_3()
            .items_center()
            .rounded(px(8.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .min_w(px(0.))
                                    .child(div().text_sm().font_semibold().text_ellipsis().text_color(ink(cx)).child(name.clone()))
                                    .child(chip(count, cx)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .text_ellipsis()
                                    .child(format!("{}: {}", self.say("更新于", "Updated"), when)),
                            ),
                    )
                    .child(h_flex().gap_1().child(chip(vehicle, cx)).child(chip(behavior, cx))),
            )
            .child(
                Button::new(SharedString::from(format!("update-rule-{name}")))
                    .xsmall()
                    .ghost()
                    .label(if busy { self.say("更新中", "Updating") } else { self.say("更新", "Update") })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.provider_busy(&name, &updated) {
                            return;
                        }
                        this.mark_provider_updating(&name, &updated);
                        this.send(Cmd::UpdateProvider { rules: true, name: name.clone() });
                        cx.notify();
                    })),
            )
    }

    fn mark_provider_updating(&mut self, name: &str, updated: &str) {
        self.set_mark(format!("rule-updating-{name}"), format!("{}|{updated}", unix_millis()));
    }

    fn provider_busy(&mut self, name: &str, updated: &str) -> bool {
        let key = format!("rule-updating-{name}");
        let stamp = self.mark_text(&key);
        if stamp.is_empty() {
            return false;
        }
        let mut parts = stamp.splitn(2, '|');
        let started = parts.next().unwrap_or("0").parse::<u128>().unwrap_or(0);
        let seen = parts.next().unwrap_or("");
        if !updated.is_empty() && seen != updated {
            self.marks.remove(&key);
            return false;
        }
        if unix_millis().saturating_sub(started) > 12_000 {
            self.marks.remove(&key);
            return false;
        }
        true
    }
}

fn chip(text: String, cx: &mut Context<VergeApp>) -> impl IntoElement {
    div()
        .px(px(4.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(line(cx))
        .text_xs()
        .text_color(muted(cx))
        .child(text)
}

fn rule_proxy_color(proxy: &str, cx: &mut Context<VergeApp>) -> Hsla {
    if proxy == "REJECT" || proxy == "REJECT-DROP" {
        return rgb(0xFF453A).into();
    }
    if proxy == "DIRECT" || proxy.is_empty() {
        return ink(cx);
    }
    const COLORS: [u32; 5] = [0x0A84FF, 0xBF5AF2, 0x64D2FF, 0xFF9F0A, 0x30D158];
    let sum = proxy.chars().fold(0u32, |acc, ch| acc.wrapping_add(ch as u32));
    rgb(COLORS[(sum as usize) % COLORS.len()]).into()
}

fn relative_time(raw: &str, english: bool) -> String {
    let Ok(time) = chrono::DateTime::parse_from_rfc3339(raw) else {
        return if raw.is_empty() { "—".into() } else { raw.to_string() };
    };
    let seconds = chrono::Utc::now().signed_duration_since(time.with_timezone(&chrono::Utc)).num_seconds();
    if seconds < 45 {
        return if english { "just now".into() } else { "刚刚".into() };
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return if english { format!("{minutes}m ago") } else { format!("{minutes} 分钟前") };
    }
    let hours = minutes / 60;
    if hours < 24 {
        return if english { format!("{hours}h ago") } else { format!("{hours} 小时前") };
    }
    let days = hours / 24;
    if english { format!("{days}d ago") } else { format!("{days} 天前") }
}

fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_millis()).unwrap_or(0)
}

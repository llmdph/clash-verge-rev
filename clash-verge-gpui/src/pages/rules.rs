use crate::app::{VergeApp, set_input};
use crate::model::{Cmd, Page, ProviderInfo, RuleRow};
use crate::style::*;
use crate::widgets::{
    self, accent, card_bg, danger_color, dark, hover_bg, info_color, ink, line, line_strong, muted,
    page_frame_fixed, proto_badge, status_pill, subtle, success_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Window, div, px, rgb,
};

impl VergeApp {
    pub(crate) fn rules_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let search = self.text_search("rule", &self.rule_query);
        let invalid_regex = search.invalid();
        let policy_filter = self.mark_text("rule-policy-filter");

        let total_rules = self.snap.rules.len();
        let mut total_direct = 0usize;
        let mut total_reject = 0usize;
        let mut total_proxy = 0usize;
        let mut matched_count = 0usize;
        let mut rows: Vec<(usize, RuleRow)> = Vec::with_capacity(300.min(total_rules));
        for (index, row) in self.snap.rules.iter().enumerate() {
            match rule_policy_bucket(&row.proxy) {
                RuleBucket::Direct => total_direct += 1,
                RuleBucket::Reject => total_reject += 1,
                RuleBucket::Proxy => total_proxy += 1,
            }
            if policy_filter_matches(&row.proxy, &policy_filter)
                && (search.hit(&row.payload) || search.hit(&row.kind) || search.hit(&row.proxy))
            {
                matched_count += 1;
                if rows.len() < 300 {
                    rows.push((index + 1, row.clone()));
                }
            }
        }

        let hidden = matched_count.saturating_sub(300);
        let core_ok = self.snap.core_ok;
        let provider_count = self.snap.rule_providers.len();
        let has_providers = provider_count > 0;
        let filtered = !search.idle() || !policy_filter.is_empty();

        let count_label = if filtered {
            format!("{matched_count} / {total_rules} {}", self.say("条规则", "rules"))
        } else {
            format!("{total_rules} {}", self.say("条规则", "rules"))
        };

        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(status_pill(count_label, accent(cx)))
            .when(has_providers, |this| {
                this.child(
                    Button::new("open-rule-providers")
                        .small()
                        .ghost()
                        .icon(IconName::Layers)
                        .label(format!(
                            "{} ({provider_count})",
                            self.say("规则集合", "Rule Providers")
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("rule-providers", "1");
                            cx.notify();
                        })),
                )
            });

        let filter_pills = h_flex()
            .gap(px(6.))
            .items_center()
            .flex_wrap()
            .child(self.rule_filter_pill(
                "all",
                "",
                self.say("全部", "All"),
                total_rules,
                accent(cx),
                cx,
            ))
            .child(self.rule_filter_pill(
                "direct",
                "direct",
                "DIRECT",
                total_direct,
                success_color(),
                cx,
            ))
            .child(self.rule_filter_pill(
                "reject",
                "reject",
                "REJECT",
                total_reject,
                danger_color(),
                cx,
            ))
            .child(self.rule_filter_pill(
                "proxy",
                "proxy",
                self.say("代理", "Proxy"),
                total_proxy,
                info_color(),
                cx,
            ));

        let has_query = !self.rule_query.is_empty();
        let toolbar = v_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(
                        div().flex_1().min_w(px(180.)).child(
                            Input::new(&self.rule_input)
                                .small()
                                .prefix(Icon::new(IconName::Search).xsmall().text_color(subtle(cx)))
                                .when(has_query, |input| {
                                    input.suffix(
                                        Button::new("rule-search-clear")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .tooltip(self.say("清空搜索", "Clear search"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                set_input(&this.rule_input, "", window, cx);
                                                this.rule_query.clear();
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                    )
                    .child(self.rule_search_tools(invalid_regex, cx)),
            )
            .child(filter_pills);

        let list: AnyElement = if !core_ok {
            let open_logs = Button::new("rules-open-logs")
                .primary()
                .small()
                .label(self.say("打开日志", "Open Logs"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.switch_page(Page::Logs);
                    cx.notify();
                }))
                .into_any_element();
            div()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .rounded(px(12.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .flex()
                .items_center()
                .justify_center()
                .child(widgets::empty_state(
                    cx,
                    IconName::CircleAlert,
                    self.say("代理服务未运行", "Service Stopped"),
                    self.say(
                        "启动代理核心后将在此显示所有路由规则",
                        "Start the proxy core to inspect active routing rules.",
                    ),
                    Some(open_logs),
                ))
                .into_any_element()
        } else if rows.is_empty() {
            let reset_btn = if filtered {
                Some(
                    Button::new("rules-clear-filter")
                        .small()
                        .ghost()
                        .label(self.say("重置筛选", "Clear Filter"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.set_mark("rule-policy-filter", "");
                            this.rule_query.clear();
                            set_input(&this.rule_input, "", window, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                )
            } else {
                None
            };
            div()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .rounded(px(12.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .flex()
                .items_center()
                .justify_center()
                .child(widgets::empty_state(
                    cx,
                    IconName::GitFork,
                    if filtered {
                        self.say("没有匹配的规则", "No Matching Rules")
                    } else {
                        self.say("暂无规则", "No Rules")
                    },
                    if filtered {
                        self.say(
                            "请尝试调整搜索条件或切换策略筛选",
                            "Try another search query or policy filter.",
                        )
                    } else {
                        self.say(
                            "当前配置未包含任何路由规则",
                            "The active profile does not define any routing rules.",
                        )
                    },
                    reset_btn,
                ))
                .into_any_element()
        } else {
            let row_items: Vec<AnyElement> = rows
                .into_iter()
                .map(|(index, row)| {
                    let payload = if row.payload.is_empty() {
                        "—".to_string()
                    } else {
                        row.payload.clone()
                    };
                    let kind = if row.kind.is_empty() {
                        "—".to_string()
                    } else {
                        row.kind.clone()
                    };
                    let proxy = if row.proxy.is_empty() {
                        "—".to_string()
                    } else {
                        row.proxy.clone()
                    };
                    let proxy_color = rule_proxy_color(&row.proxy, cx);
                    let copy_line = if row.payload.is_empty() {
                        format!("{},{}", row.kind, row.proxy)
                    } else {
                        format!("{},{},{}", row.kind, row.payload, row.proxy)
                    };
                    h_flex()
                        .id(SharedString::from(format!("rule-row-{index}")))
                        .w_full()
                        .px(px(14.))
                        .py(px(9.))
                        .gap_3()
                        .items_center()
                        .border_b_1()
                        .border_color(line(cx).opacity(0.65))
                        .cursor_pointer()
                        .hover(|s| s.bg(hover_bg(cx)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_line.clone()));
                            let msg = if this.en() {
                                format!("Copied: {copy_line}")
                            } else {
                                format!("已复制：{copy_line}")
                            };
                            this.toast(true, msg);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(38.))
                                .flex_none()
                                .text_xs()
                                .text_right()
                                .text_color(subtle(cx))
                                .child(index.to_string()),
                        )
                        .child(
                            div()
                                .w(px(148.))
                                .flex_none()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .max_w_full()
                                        .min_w(px(0.))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .px(px(5.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(well_bg(cx))
                                        .border_1()
                                        .border_color(line(cx))
                                        .text_xs()
                                        .text_color(muted(cx))
                                        .child(kind),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_sm()
                                .font_medium()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(payload),
                        )
                        .child(div().flex_shrink_0().child(status_pill(proxy, proxy_color)))
                        .into_any_element()
                })
                .collect();

            v_flex()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .min_w(px(0.))
                .rounded(px(12.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .when(!dark(cx), |s| s.shadow_xs())
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .min_h(px(0.))
                        .overflow_y_scrollbar()
                        .id("rules-list-scroll")
                        .child(v_flex().w_full().children(row_items)),
                )
                .when(hidden > 0, |this| {
                    let note = if self.en() {
                        format!(
                            "Showing first 300 of {matched_count} matching rules. Use search to narrow them down."
                        )
                    } else {
                        format!("仅显示前 300 / 共 {matched_count} 条规则，请用搜索缩小范围")
                    };
                    this.child(
                        h_flex()
                            .w_full()
                            .flex_none()
                            .px(px(14.))
                            .py(px(7.))
                            .items_center()
                            .justify_between()
                            .border_t_1()
                            .border_color(line(cx))
                            .bg(well_bg(cx).opacity(0.55))
                            .child(div().text_xs().text_color(muted(cx)).child(note))
                            .child(status_pill(format!("300 / {matched_count}"), accent(cx))),
                    )
                })
                .into_any_element()
        };

        let body = v_flex()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .gap_2()
            .overflow_hidden()
            .child(toolbar)
            .child(list);

        let providers_modal = if self.marked("rule-providers") {
            Some(self.rule_provider_dialog(cx))
        } else {
            None
        };

        div()
            .relative()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_hidden()
            .child(page_frame_fixed(
                cx,
                self.say("规则", "Rules"),
                actions,
                body,
            ))
            .children(providers_modal)
    }

    fn rule_filter_pill(
        &mut self,
        id: &'static str,
        value: &'static str,
        label: &str,
        count: usize,
        color: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.mark_text("rule-policy-filter") == value;
        let next_value = value.to_string();
        let is_dark = dark(cx);
        let pill_bg = if selected {
            color.opacity(if is_dark { 0.22 } else { 0.14 })
        } else {
            card_bg(cx)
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
            .id(SharedString::from(format!("rule-pill-{id}")))
            .px(px(10.))
            .py(px(4.))
            .gap(px(6.))
            .items_center()
            .rounded(px(999.))
            .cursor_pointer()
            .border_1()
            .bg(pill_bg)
            .border_color(pill_border)
            .hover(move |s| s.bg(pill_hover_bg).border_color(pill_hover_border))
            .child(
                div()
                    .w(px(6.))
                    .h(px(6.))
                    .rounded(px(999.))
                    .bg(color),
            )
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(if selected { color } else { ink(cx) })
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(if selected { color } else { subtle(cx) })
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_mark("rule-policy-filter", next_value.clone());
                cx.notify();
            }))
            .into_any_element()
    }

    fn rule_search_tools(&mut self, invalid: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut row = h_flex().gap_1().items_center();
        for (flag, zh, en) in [("case", "Aa", "Aa"), ("word", "全字", "Word"), ("regex", ".*", ".*")]
        {
            let on = self.marked(&format!("rule-{flag}"));
            let key = format!("rule-{flag}");
            let label = self.say(zh, en).to_string();
            let tip = match flag {
                "case" => self.say("区分大小写", "Match Case"),
                "word" => self.say("全字匹配", "Match Whole Word"),
                _ => self.say("正则表达式", "Use Regular Expression"),
            };
            let mut button = Button::new(SharedString::from(format!("search-rule-{flag}")))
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

    fn rule_provider_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let providers = self.snap.rule_providers.clone();
        let english = self.en();
        let rows: Vec<AnyElement> = providers
            .into_iter()
            .map(|provider| self.rule_provider_row(provider, english, cx))
            .collect();

        let body: AnyElement = if rows.is_empty() {
            widgets::empty_state(
                cx,
                IconName::Layers,
                self.say("暂无规则集合", "No Rule Providers"),
                self.say(
                    "当前订阅未配置外部规则集合",
                    "No external rule providers configured in this profile.",
                ),
                None,
            )
        } else {
            v_flex().w_full().gap_2().children(rows).into_any_element()
        };

        let footer = Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new("update-all-rule-providers")
                        .primary()
                        .small()
                        .icon(IconName::RefreshCw)
                        .loading(self.busy_prefix("provider:true:"))
                        .label(self.say("更新全部", "Update All"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let names: Vec<String> = this
                                .snap
                                .rule_providers
                                .iter()
                                .map(|item| item.name.clone())
                                .collect();
                            if names.is_empty() {
                                this.toast(
                                    false,
                                    this.say(
                                        "没有可更新的规则集合",
                                        "No providers available to update",
                                    ),
                                );
                            } else {
                                for name in names {
                                    this.request(
                                        format!("provider:true:{name}"),
                                        Cmd::UpdateProvider { rules: true, name },
                                    );
                                }
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("close-rule-providers")
                        .small()
                        .ghost()
                        .label(self.say("关闭", "Close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("rule-providers", "0");
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("rule-providers", "0");
            cx.notify();
        });

        widgets::modal_shell(
            "rule-providers",
            580.0,
            440.0,
            self.say("规则集合", "Rule Providers"),
            Some((IconName::Layers, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn rule_provider_row(
        &mut self,
        provider: ProviderInfo,
        english: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = provider.name.clone();
        let busy = self.busy(&format!("provider:true:{name}"));
        let when = relative_time(&provider.updated, english);
        let count_text = format!("{} {}", provider.count, self.say("条", "rules"));
        let vehicle = if provider.vehicle.is_empty() {
            "—".to_string()
        } else {
            provider.vehicle.clone()
        };
        let behavior = if provider.behavior.is_empty() {
            "—".to_string()
        } else {
            provider.behavior.clone()
        };

        h_flex()
            .w_full()
            .px(px(12.))
            .py(px(10.))
            .gap_3()
            .items_center()
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.6))
            .border_1()
            .border_color(line(cx))
            .hover(|s| s.bg(hover_bg(cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(5.))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .gap_2()
                                    .items_center()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_ellipsis()
                                            .text_color(ink(cx))
                                            .child(name.clone()),
                                    )
                                    .child(status_pill(count_text, accent(cx))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(subtle(cx))
                                    .text_ellipsis()
                                    .child(format!("{}: {when}", self.say("更新于", "Updated"))),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(proto_badge(vehicle, cx))
                            .child(proto_badge(behavior, cx)),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("update-rule-{name}")))
                    .xsmall()
                    .ghost()
                    .icon(IconName::RefreshCw)
                    .loading(busy)
                    .label(if busy {
                        self.say("更新中", "Updating")
                    } else {
                        self.say("更新", "Update")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.request(
                            format!("provider:true:{name}"),
                            Cmd::UpdateProvider {
                                rules: true,
                                name: name.clone(),
                            },
                        );
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

enum RuleBucket {
    Direct,
    Reject,
    Proxy,
}

fn rule_policy_bucket(proxy: &str) -> RuleBucket {
    if proxy.eq_ignore_ascii_case("DIRECT") {
        RuleBucket::Direct
    } else if proxy.eq_ignore_ascii_case("REJECT") || proxy.eq_ignore_ascii_case("REJECT-DROP") {
        RuleBucket::Reject
    } else {
        RuleBucket::Proxy
    }
}

fn policy_filter_matches(proxy: &str, filter: &str) -> bool {
    match filter {
        "direct" => matches!(rule_policy_bucket(proxy), RuleBucket::Direct),
        "reject" => matches!(rule_policy_bucket(proxy), RuleBucket::Reject),
        "proxy" => matches!(rule_policy_bucket(proxy), RuleBucket::Proxy),
        _ => true,
    }
}

fn rule_proxy_color(proxy: &str, cx: &Context<VergeApp>) -> Hsla {
    if proxy.eq_ignore_ascii_case("REJECT") || proxy.eq_ignore_ascii_case("REJECT-DROP") {
        return danger_color();
    }
    if proxy.eq_ignore_ascii_case("DIRECT") {
        return success_color();
    }
    if proxy.is_empty() {
        return muted(cx);
    }
    const COLORS: [u32; 6] = [0x3B82F6, 0x8B5CF6, 0x06B6D4, 0xF59E0B, 0xEC4899, 0x6366F1];
    let sum = proxy
        .chars()
        .fold(0u32, |acc, ch| acc.wrapping_add(ch as u32));
    rgb(COLORS[(sum as usize) % COLORS.len()]).into()
}

fn relative_time(raw: &str, english: bool) -> String {
    let Ok(time) = chrono::DateTime::parse_from_rfc3339(raw) else {
        return if raw.is_empty() {
            "—".into()
        } else {
            raw.to_string()
        };
    };
    let seconds = chrono::Utc::now()
        .signed_duration_since(time.with_timezone(&chrono::Utc))
        .num_seconds();
    if seconds < 45 {
        return if english {
            "just now".into()
        } else {
            "刚刚".into()
        };
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return if english {
            format!("{minutes}m ago")
        } else {
            format!("{minutes} 分钟前")
        };
    }
    let hours = minutes / 60;
    if hours < 24 {
        return if english {
            format!("{hours}h ago")
        } else {
            format!("{hours} 小时前")
        };
    }
    let days = hours / 24;
    if english {
        format!("{days}d ago")
    } else {
        format!("{days} 天前")
    }
}

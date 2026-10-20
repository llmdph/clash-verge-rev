use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString};

use crate::app::VergeApp;
use crate::model::*;
use crate::widgets::{card_bg, delay_color, delay_text, ink, line, muted, page_frame};

impl VergeApp {
    pub(crate) fn proxies_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.say("代理", "Proxies");
        let current = self.snap.verge.mode.clone();
        let show_providers = self.marked("show-providers");
        let modes = h_flex().gap(px(1.)).children(["rule", "global", "direct"].into_iter().map(|mode| {
            let label = mode_label(mode, self.en());
            let selected = current.eq_ignore_ascii_case(mode);
            let mode = mode.to_string();
            let mut button = Button::new(SharedString::from(format!("proxy-mode-{mode}")))
                .small()
                .label(label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.send(Cmd::SetMode(mode.clone()));
                cx.notify();
            }))
        }));
        let mut toolbar = h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().w(px(220.)).child(Input::new(&self.proxy_input).small()));
        if !self.snap.providers.is_empty() {
            let mut provider = Button::new("toggle-providers")
                .small()
                .label(self.say("代理集合", "Proxy Provider"));
            provider = if show_providers { provider.primary() } else { provider.ghost() };
            toolbar = toolbar.child(provider.on_click(cx.listener(|this, _, _, cx| {
                this.toggle_mark("show-providers");
                cx.notify();
            })));
        }
        let mut chain = Button::new("chain-mode").small().label(self.say("链式代理", "Proxy chain"));
        chain = if self.chain_on { chain.primary() } else { chain.ghost() };
        toolbar = toolbar.child(chain.on_click(cx.listener(|this, _, _, cx| {
            this.chain_on = !this.chain_on;
            if !this.chain_on {
                this.chain.clear();
            }
            cx.notify();
        })));

        let direct = self.snap.verge.mode.eq_ignore_ascii_case("direct");
        let content = if self.snap.groups.is_empty() && !self.snap.core_ok {
            self.empty_proxies(cx).into_any_element()
        } else if direct {
            self.direct_notice(cx).into_any_element()
        } else if self.snap.groups.is_empty() {
            self.no_groups(cx).into_any_element()
        } else {
            self.group_list(cx).into_any_element()
        };
        let body = v_flex().w_full().min_w(px(0.)).gap_3().child(toolbar).child(content);
        let open_providers = show_providers && !self.snap.providers.is_empty();
        div()
            .relative()
            .size_full()
            .child(page_frame(cx, title, modes, body))
            .when(open_providers, |this| this.child(self.provider_dialog(cx)))
    }

    fn no_groups(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_profile = self.snap.profiles.iter().any(|item| item.current);
        v_flex()
            .gap_2()
            .p(px(8.))
            .child(div().text_base().font_semibold().child(if has_profile {
                self.say("暂无代理组", "No proxy groups")
            } else if self.snap.profiles.is_empty() {
                self.say("尚未导入订阅", "No profiles yet")
            } else {
                self.say("尚未激活订阅", "No active profile")
            }))
            .child(div().text_sm().text_color(muted(cx)).child(if has_profile {
                self.say("当前订阅里没有可展示的代理组。", "This profile has no proxy groups.")
            } else {
                self.say("请先前往订阅页面导入并启用订阅。", "Import and enable a profile first.")
            }))
            .child(
                Button::new("proxies-to-profiles")
                    .primary()
                    .small()
                    .label(self.say("前往订阅", "Profiles"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Profiles;
                        cx.notify();
                    })),
            )
    }

    fn empty_proxies(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .p(px(8.))
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .child(self.say("代理服务未运行", "Service stopped")),
            )
            .child(
                Button::new("logs-from-proxy")
                    .primary()
                    .small()
                    .label(self.say("打开日志", "Logs"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Logs;
                        cx.notify();
                    })),
            )
    }

    fn direct_notice(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .p(px(8.))
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(ink(cx))
                    .child(self.say("直连模式", "Direct")),
            )
            .child(div().text_sm().text_color(muted(cx)).child(self.say(
                "当前流量直接连接，不经过代理节点。",
                "Traffic connects directly and skips proxies.",
            )))
    }

    fn group_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.proxy_query.to_lowercase();
        let jump = self.mark_text("proxy-jump");
        let mut groups = self.snap.groups.clone();
        if !jump.is_empty() {
            groups.sort_by(|left, right| {
                let left_hit = left.name == jump;
                let right_hit = right.name == jump;
                right_hit.cmp(&left_hit)
            });
        }
        let show_nav = self.snap.verge.hover_navigator;
        let names: Vec<String> = self.snap.groups.iter().map(|group| group.name.clone()).collect();
        let cards: Vec<_> = groups
            .into_iter()
            .enumerate()
            .map(|(index, group)| self.group_card(index, group, &query, cx).into_any_element())
            .collect();
        v_flex()
            .w_full()
            .gap_3()
            .when(self.chain_on, |this| this.child(self.chain_bar(cx)))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(self.delay_active_button(cx))
                    .child(self.sort_button(cx))
                    .child(self.detail_button(cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .child(v_flex().flex_1().gap_2().children(cards))
                    .when(show_nav, |this| this.child(self.letter_nav(names, cx))),
            )
    }

    fn show_node_detail(&self) -> bool {
        self.mark_text("proxy-detail") != "0"
    }

    fn active_group_name(&self) -> Option<String> {
        let jump = self.mark_text("proxy-jump");
        if !jump.is_empty() && self.snap.groups.iter().any(|group| group.name == jump) {
            return Some(jump);
        }
        self.snap
            .groups
            .iter()
            .enumerate()
            .find(|(index, group)| self.group_open(&group.name, *index))
            .map(|(_, group)| group.name.clone())
            .or_else(|| self.snap.groups.first().map(|group| group.name.clone()))
    }

    fn queue_group_delay(&mut self, group: &str) {
        if let Some(found) = self.snap.groups.iter().find(|item| item.name == group) {
            for node in &found.nodes {
                self.testing.insert(node.name.clone(), true);
            }
        }
        self.send(Cmd::DelayGroup {
            group: group.to_string(),
        });
    }

    fn choose_node(&mut self, group: String, name: String) {
        if self.chain_on {
            if self.chain.contains(&name) {
                self.toast(
                    false,
                    self.say("该节点已在链式代理表中", "That node is already in the chain"),
                );
            } else {
                self.chain.push(name);
            }
        } else {
            self.send(Cmd::SelectProxy { group, name });
        }
    }

    fn delay_active_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("delay-active")
            .xsmall()
            .ghost()
            .label(self.say("延迟测试", "Delay check"))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(group) = this.active_group_name() {
                    this.queue_group_delay(&group);
                }
                cx.notify();
            }))
    }

    fn sort_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mark_text("proxy-sort");
        let label = match mode.as_str() {
            "delay" => self.say("按延迟排序", "Sort by delay"),
            "name" => self.say("按名称排序", "Sort by name"),
            _ => self.say("默认排序", "Sort by default"),
        };
        Button::new("proxy-sort")
            .xsmall()
            .ghost()
            .label(label)
            .on_click(cx.listener(|this, _, _, cx| {
                let next = match this.mark_text("proxy-sort").as_str() {
                    "" | "default" => "delay",
                    "delay" => "name",
                    _ => "",
                };
                this.set_mark("proxy-sort", next);
                cx.notify();
            }))
    }

    fn detail_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.show_node_detail();
        let label = if on {
            self.say("详细", "Detail")
        } else {
            self.say("简洁", "Compact")
        };
        let mut button = Button::new("proxy-detail").xsmall().label(label);
        button = if on { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(|this, _, _, cx| {
            let next = if this.show_node_detail() { "0" } else { "1" };
            this.set_mark("proxy-detail", next);
            cx.notify();
        }))
    }

    fn letter_nav(&mut self, names: Vec<String>, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.mark_text("proxy-jump");
        v_flex()
            .w(px(28.))
            .gap(px(2.))
            .items_center()
            .children(names.into_iter().map(|name| {
                let letter = name.chars().next().unwrap_or('#').to_string();
                let selected = current == name;
                let value = name;
                div()
                    .text_xs()
                    .cursor_pointer()
                    .text_color({
                        let color: gpui_kit::Hsla = if selected { rgb(0x0A84FF).into() } else { muted(cx) };
                        color
                    })
                    .child(letter)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if this.mark_text("proxy-jump") == value {
                                this.set_mark("proxy-jump", "");
                            } else {
                                this.set_mark("proxy-jump", value.clone());
                                this.set_mark(format!("open-proxy-{value}"), "1");
                            }
                            cx.notify();
                        }),
                    )
            }))
    }

    fn chain_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let chain = self.chain.clone();
        let hint = if chain.is_empty() {
            self.say("顺序点击节点添加到代理链中", "Click nodes in order")
                .to_string()
        } else if chain.len() == 1 {
            self.say(
                "链式代理至少需要 2 个节点，请再添加一个节点。",
                "A chain needs at least 2 nodes.",
            )
            .to_string()
        } else {
            String::new()
        };
        let nodes: Vec<_> = chain
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let role = if index == 0 {
                    Some(self.say("入口", "Entry"))
                } else if chain.len() > 1 && index + 1 == chain.len() {
                    Some(self.say("出口", "Exit"))
                } else {
                    None
                };
                let mut item = h_flex()
                    .items_center()
                    .gap_1()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(8.))
                    .bg(line(cx));
                if let Some(role) = role {
                    item = item.child(div().text_xs().text_color(rgb(0x0A84FF)).child(role));
                }
                item.child(div().text_sm().text_color(ink(cx)).child(name.clone()))
                    .child(
                        Button::new(SharedString::from(format!("chain-remove-{index}")))
                            .xsmall()
                            .ghost()
                            .label(self.say("移除", "Remove"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index < this.chain.len() {
                                    this.chain.remove(index);
                                }
                                cx.notify();
                            })),
                    )
            })
            .collect();
        v_flex()
            .gap_2()
            .p(px(12.))
            .rounded(px(10.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(div().text_xs().text_color(rgb(0xFF9F0A)).child(self.say(
                "链式代理会显著降低网速。如果您没有明确的业务需求，或不了解此项配置，请保持关闭",
                "Chain proxy is much slower. Leave it off unless you need it.",
            )))
            .when(!hint.is_empty(), |this| {
                this.child(div().text_sm().text_color(muted(cx)).child(hint))
            })
            .when(!nodes.is_empty(), |this| {
                this.child(h_flex().flex_wrap().gap_2().items_center().children(nodes))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("chain-clear")
                            .ghost()
                            .small()
                            .label(self.say("清空", "Clear"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chain.clear();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("chain-apply")
                            .primary()
                            .small()
                            .label(self.say("应用", "Apply"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.chain.len() < 2 {
                                    this.toast(
                                        false,
                                        this.say("链式代理至少需要 2 个节点", "A chain needs at least 2 nodes"),
                                    );
                                } else {
                                    this.send(Cmd::ApplyChain(this.chain.clone()));
                                }
                                cx.notify();
                            })),
                    ),
            )
    }

    fn provider_dialog(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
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
                        .child(div().font_semibold().text_color(ink(cx)).child(self.say("代理集合", "Proxy Provider")))
                        .child(
                            Button::new("update-all-providers")
                                .primary()
                                .small()
                                .label(self.say("更新全部", "Update All"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let names: Vec<String> = this.snap.providers.iter().map(|item| item.name.clone()).collect();
                                    if names.is_empty() {
                                        this.toast(false, this.say("没有可更新的代理集合", "No providers available to update"));
                                    } else {
                                        for name in names {
                                            this.send(Cmd::UpdateProvider { rules: false, name });
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(self.provider_bar(false, cx))
                .child(
                    h_flex().justify_end().child(
                        Button::new("close-providers")
                            .small()
                            .ghost()
                            .label(self.say("关闭", "Close"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_mark("show-providers", "0");
                                cx.notify();
                            })),
                    ),
                ),
        )
    }

    pub(crate) fn provider_bar(&mut self, rules: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let providers = if rules { self.snap.rule_providers.clone() } else { self.snap.providers.clone() };
        let english = self.en();
        let rows: Vec<_> = providers
            .into_iter()
            .map(|provider| {
                let name = provider.name.clone();
                let vehicle = if provider.vehicle.is_empty() { "—".to_string() } else { provider.vehicle.clone() };
                let behavior = if provider.behavior.is_empty() { "—".to_string() } else { provider.behavior.clone() };
                let count = provider.count.to_string();
                let when = relative_updated(&provider.updated, english);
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
                            .child(div().text_sm().font_semibold().text_ellipsis().text_color(ink(cx)).child(name.clone()))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(div().text_xs().text_color(muted(cx)).child(vehicle))
                                    .child(div().text_xs().text_color(muted(cx)).child(behavior))
                                    .child(div().text_xs().text_color(muted(cx)).child(count))
                                    .child(div().text_xs().text_color(muted(cx)).text_ellipsis().child(when)),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("provider-{rules}-{name}")))
                            .xsmall()
                            .ghost()
                            .label(self.say("更新", "Update"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.send(Cmd::UpdateProvider { rules, name: name.clone() });
                                cx.notify();
                            })),
                    )
            })
            .collect();
        div()
            .max_h(px(420.))
            .overflow_y_scrollbar()
            .child(v_flex().w_full().gap_2().children(rows))
    }

    fn group_open(&self, name: &str, index: usize) -> bool {
        let key = format!("open-proxy-{name}");
        if self.marks.contains_key(&key) {
            self.marked(&key)
        } else {
            index == 0
        }
    }

    fn group_card(&mut self, index: usize, group: ProxyGroup, query: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.group_open(&group.name, index);
        let group_name = group.name.clone();
        let count = group.nodes.len();
        let icon = self
            .snap
            .verge
            .enable_group_icon
            .then(|| group_icon_text(&group))
            .flatten();
        let mut nodes = group
            .nodes
            .iter()
            .filter(|node| query.is_empty() || node.name.to_lowercase().contains(query))
            .cloned()
            .collect::<Vec<_>>();
        match self.mark_text("proxy-sort").as_str() {
            "name" => nodes.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase())),
            "delay" => nodes.sort_by_key(|node| match self.delay_of(&node.name) {
                Some(value) if value > 0 => value,
                Some(_) => i64::MAX - 1,
                None => i64::MAX,
            }),
            _ => {}
        }
        let show_detail = self.show_node_detail();
        let now = group.now.clone();
        let current = if now.is_empty() { "—".to_string() } else { now.clone() };
        let mut header = h_flex().w_full().items_center().gap_2();
        if let Some(icon) = icon {
            header = header.child(
                div()
                    .w(px(32.))
                    .h(px(32.))
                    .rounded(px(8.))
                    .bg(line(cx))
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .child(icon),
            );
        }
        header = header
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener({
                            let group_name = group_name.clone();
                            move |this, _, _, cx| {
                                let key = format!("open-proxy-{group_name}");
                                let open = this.group_open(&group_name, index);
                                this.set_mark(key, if open { "0" } else { "1" });
                                cx.notify();
                            }
                        }),
                    )
                    .child(
                        div()
                            .font_semibold()
                            .text_ellipsis()
                            .text_color(ink(cx))
                            .child(group.name.clone()),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(rgb(0x0A84FF))
                                    .text_xs()
                                    .text_color(rgb(0x0A84FF))
                                    .child(group.kind.clone()),
                            )
                            .child(div().text_xs().text_color(muted(cx)).text_ellipsis().child(current)),
                    ),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(8.))
                    .bg(rgb(0x0A84FF).opacity(0.12))
                    .text_xs()
                    .text_color(rgb(0x0A84FF))
                    .child(count.to_string()),
            )
            .child(
                Button::new(SharedString::from(format!("delay-group-{index}")))
                    .xsmall()
                    .ghost()
                    .label(self.say("延迟测试", "Delay check"))
                    .on_click(cx.listener({
                        let group_name = group_name.clone();
                        move |this, _, _, cx| {
                            this.queue_group_delay(&group_name);
                            cx.notify();
                        }
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted(cx))
                    .cursor_pointer()
                    .child(if open { "▴" } else { "▾" })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener({
                            let group_name = group_name.clone();
                            move |this, _, _, cx| {
                                let key = format!("open-proxy-{group_name}");
                                let open = this.group_open(&group_name, index);
                                this.set_mark(key, if open { "0" } else { "1" });
                                cx.notify();
                            }
                        }),
                    ),
            );
        v_flex()
            .gap_2()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(header)
            .when(open, |this| {
                if nodes.is_empty() {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(muted(cx))
                            .child(self.say("未找到节点", "No nodes")),
                    )
                } else {
                    let chips: Vec<_> = nodes
                        .into_iter()
                        .map(|node| self.node_chip(&group_name, &now, node, show_detail, cx))
                        .collect();
                    this.child(h_flex().flex_wrap().gap_2().children(chips))
                }
            })
    }

    fn node_chip(
        &mut self,
        group: &str,
        now: &str,
        node: ProxyNode,
        show_detail: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let selected = now == node.name;
        let delay = self.delay_of(&node.name);
        let testing = self.testing(&node.name);
        let name = node.name.clone();
        let kind = node.kind.clone();
        let udp = node.udp;
        let border: gpui_kit::Hsla = if selected { rgb(0x0A84FF).into() } else { line(cx) };
        let bg: gpui_kit::Hsla = if selected {
            rgb(0x0A84FF).opacity(0.12).into()
        } else {
            card_bg(cx)
        };
        let delay_name = name.clone();
        let delay_view = div()
            .text_xs()
            .text_color(delay_color(delay))
            .child(delay_text(delay, testing))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.testing.insert(delay_name.clone(), true);
                    this.send(Cmd::DelayOne {
                        name: delay_name.clone(),
                    });
                    cx.notify();
                }),
            );
        let choose_name = name;
        let choose_group = group.to_string();
        let choose = cx.listener(move |this, _, _, cx| {
            this.choose_node(choose_group.clone(), choose_name.clone());
            cx.notify();
        });
        if show_detail {
            v_flex()
                .w(px(220.))
                .min_w(px(0.))
                .gap(px(4.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .child(
                    div()
                        .text_sm()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(node.name.clone()),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .when(!kind.is_empty(), |row| {
                            row.child(
                                div()
                                    .px(px(4.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(line(cx))
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .child(kind.clone()),
                            )
                        })
                        .when(udp, |row| {
                            row.child(
                                div()
                                    .px(px(4.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(line(cx))
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .child("UDP"),
                            )
                        }),
                )
                .child(delay_view)
                .on_mouse_down(MouseButton::Left, choose)
                .into_any_element()
        } else {
            h_flex()
                .w(px(200.))
                .min_w(px(0.))
                .items_center()
                .gap_2()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(8.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(node.name),
                )
                .child(delay_view)
                .on_mouse_down(MouseButton::Left, choose)
                .into_any_element()
        }
    }
}

fn group_icon_text(group: &ProxyGroup) -> Option<String> {
    let icon = group.icon.trim();
    if icon.is_empty() {
        return None;
    }
    let short = !(icon.starts_with("http://")
        || icon.starts_with("https://")
        || icon.starts_with("data:")
        || icon.starts_with("<svg")
        || icon.chars().count() > 8);
    if short {
        Some(icon.to_string())
    } else {
        Some(group.name.chars().next().unwrap_or('#').to_string())
    }
}

fn relative_updated(raw: &str, english: bool) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return "\u{2014}".into();
    }
    let secs = chrono::DateTime::parse_from_rfc3339(raw).ok().map(|time| time.timestamp()).or_else(|| {
        let value = raw.parse::<i64>().ok()?;
        Some(if value > 10_000_000_000 { value / 1000 } else { value })
    });
    let Some(secs) = secs else {
        return raw.to_string();
    };
    let now = chrono::Utc::now().timestamp();
    let delta = (now - secs).max(0);
    if delta < 45 {
        return if english { "just now".into() } else { "\u{521a}\u{521a}".into() };
    }
    if delta < 3600 {
        let n = (delta / 60).max(1);
        return if english { format!("{n} min ago") } else { format!("{n} \u{5206}\u{949f}\u{524d}") };
    }
    if delta < 86_400 {
        let n = delta / 3600;
        return if english { format!("{n} hr ago") } else { format!("{n} \u{5c0f}\u{65f6}\u{524d}") };
    }
    let n = delta / 86_400;
    if english { format!("{n} d ago") } else { format!("{n} \u{5929}\u{524d}") }
}

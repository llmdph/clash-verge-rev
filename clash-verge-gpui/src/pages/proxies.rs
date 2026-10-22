use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString, Window};

use crate::app::VergeApp;
use crate::model::*;
use crate::widgets::{card_bg, delay_color, delay_text, ink, line, muted, page_frame};

impl VergeApp {
    pub(crate) fn proxies_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.touch_proxy_heads();
        let title = self.say("代理", "Proxies");
        let current = self.snap.verge.mode.clone();
        let show_providers = self.marked("show-providers");
        let modes = h_flex().gap(px(1.)).children(["rule", "global", "direct"].into_iter().map(|mode| {
            let label = mode_label(mode, self.en());
            let selected = current.eq_ignore_ascii_case(mode);
            let mode = mode.to_string();
            let loading = self.busy(&format!("mode:{mode}"));
            let mut button = Button::new(SharedString::from(format!("proxy-mode-{mode}")))
                .small()
                .loading(loading)
                .label(label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.request(format!("mode:{mode}"), Cmd::SetMode(mode.clone()));
                cx.notify();
            }))
        }));
        let mut toolbar = h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().w(px(220.)).child(Input::new(&self.proxy_input).small()))
            .child(self.search_tools("proxy", cx));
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
                if !this.snap.chain.is_empty() {
                    this.request("chain", Cmd::ApplyChain { nodes: Vec::new(), group: this.chain_group() });
                }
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
            self.group_list(window, cx).into_any_element()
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
                    .child(self.say("内核暂不可用", "Core unavailable")),
            )
            .child(div().text_sm().text_color(muted(cx)).child(self.say("无法从内核获取代理信息。请尝试重启内核；若问题仍然存在，请打开日志目录检查内核日志。", "The core did not return proxies. Restart the core, or open the log folder.")))
            .child(
                Button::new("restart-from-proxy")
                    .primary()
                    .small()
                    .loading(self.busy("core-restart"))
                    .label(self.say("重启内核", "Restart core"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request("core-restart", Cmd::RestartCore);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("logs-from-proxy")
                    .ghost()
                    .small()
                    .label(self.say("日志目录", "Log folder"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(Cmd::OpenDir(DirKind::Logs));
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

    fn group_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.text_search("proxy", &self.proxy_query);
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
            .filter(|(_, group)| search.idle() || search.hit(&group.name) || group.nodes.iter().any(|node| search.hit(&node.name)))
            .map(|(index, group)| self.group_card(index, group, &search, window, cx).into_any_element())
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

    fn queue_group_delay(&mut self, group: &str, cx: &mut Context<Self>) {
        let Some(found) = self.snap.groups.iter().find(|item| item.name == group) else {
            return;
        };
        let typed = self.latency_inputs.get(group).map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default();
        if !typed.is_empty() && !crate::bridge::valid_test_url(&typed) {
            self.toast(false, self.say("延迟测试链接无效", "Invalid latency test URL"));
            return;
        }
        if !typed.is_empty() {
            self.send(Cmd::SaveLatencyUrl { group: group.to_string(), url: typed.clone() });
        }
        let url = if typed.is_empty() { self.group_test_url(group) } else { typed };
        let extra = found.nodes.iter().map(|node| format!("delay:{}", node.name)).collect::<Vec<_>>();
        self.request_with(format!("delay-group:{group}"), extra, Cmd::DelayGroup { group: group.to_string(), url });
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
        } else if self.snap.groups.iter().any(|item| item.name == group && !item.fixed.is_empty() && item.fixed == name) {
            self.request(format!("select:{group}:{name}"), Cmd::UnfixProxy { group });
        } else {
            self.request(format!("select:{group}:{name}"), Cmd::SelectProxy { group, name });
        }

    }

    fn delay_active_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.active_group_name().is_some_and(|group| self.busy(&format!("delay-group:{group}")));
        Button::new("delay-active")
            .xsmall()
            .ghost()
            .loading(busy)
            .label(self.say("延迟测试", "Delay check"))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(group) = this.active_group_name() {
                    this.queue_group_delay(&group, cx);
                }
                cx.notify();
            }))
    }

    fn sort_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.active_group_name().map(|group| self.group_head(&group).sort).unwrap_or_default();
        let label = sort_label(self, &mode);
        Button::new("proxy-sort")
            .xsmall()
            .ghost()
            .label(label)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(group) = this.active_group_name() {
                    this.update_proxy_head(&group, |head| head.sort = next_sort(&head.sort));
                }
                cx.notify();
            }))
    }

    fn detail_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.active_group_name().map(|group| self.group_head(&group).show).unwrap_or(true);
        let label = if on {
            self.say("隐藏节点细节", "Hide details")
        } else {
            self.say("展示节点细节", "Show details")
        };
        let mut button = Button::new("proxy-detail").xsmall().label(label);
        button = if on { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(|this, _, _, cx| {
            if let Some(group) = this.active_group_name() {
                this.update_proxy_head(&group, |head| head.show = !head.show);
            }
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
                        Button::new(SharedString::from(format!("chain-up-{index}")))
                            .xsmall()
                            .ghost()
                            .label("↑")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index > 0 && index < this.chain.len() {
                                    this.chain.swap(index, index - 1);
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("chain-down-{index}")))
                            .xsmall()
                            .ghost()
                            .label("↓")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index + 1 < this.chain.len() {
                                    this.chain.swap(index, index + 1);
                                }
                                cx.notify();
                            })),
                    )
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
                    .when(!self.snap.chain.is_empty(), |row| {
                        row.child(
                            Button::new("chain-disconnect")
                                .ghost()
                                .small()
                                .loading(self.busy("chain"))
                                .label(self.say("断开", "Disconnect"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.chain.clear();
                                    this.request("chain", Cmd::ApplyChain { nodes: Vec::new(), group: this.chain_group() });
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("chain-apply")
                            .primary()
                            .small()
                            .loading(self.busy("chain"))
                            .label(self.say("应用", "Apply"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.chain.len() < 2 {
                                    this.toast(
                                        false,
                                        this.say("链式代理至少需要 2 个节点", "A chain needs at least 2 nodes"),
                                    );
                                } else {
                                    let group = this.chain_group();
                                    this.request("chain", Cmd::ApplyChain { nodes: this.chain.clone(), group });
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
                                .loading(self.busy_prefix("provider:false:"))
                                .label(self.say("更新全部", "Update All"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let names: Vec<String> = this.snap.providers.iter().map(|item| item.name.clone()).collect();
                                    if names.is_empty() {
                                        this.toast(false, this.say("没有可更新的代理集合", "No providers available to update"));
                                    } else {
                                        for name in names {
                                            this.request(format!("provider:false:{name}"), Cmd::UpdateProvider { rules: false, name });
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
                            .loading(self.busy(&format!("provider:{rules}:{name}")))
                            .label(self.say("更新", "Update"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.request(format!("provider:{rules}:{name}"), Cmd::UpdateProvider { rules, name: name.clone() });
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


    fn chain_group(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("global") {
            "GLOBAL".to_string()
        } else {
            self.active_group_name().unwrap_or_default()
        }
    }

    fn touch_proxy_heads(&mut self) {

        let uid = self.snap.profiles.iter().find(|item| item.current).map(|item| item.uid.clone()).unwrap_or_default();
        if uid == self.proxy_head_profile {
            return;
        }
        self.proxy_head_profile = uid.clone();
        self.proxy_heads = crate::store::load_proxy_heads(&uid);
        self.filter_inputs.clear();
    }

    fn group_head(&self, group: &str) -> ProxyHeadState {
        self.proxy_heads.get(group).cloned().unwrap_or_default()
    }

    fn update_proxy_head(&mut self, group: &str, change: impl FnOnce(&mut ProxyHeadState)) {
        let state = self.proxy_heads.entry(group.to_string()).or_default();
        change(state);
        let saved = state.clone();
        crate::store::save_proxy_head(&self.proxy_head_profile, group, &saved);
    }

    fn group_sort_button(&mut self, index: usize, group: &str, mode: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let group_name = group.to_string();
        Button::new(SharedString::from(format!("sort-group-{index}")))
            .xsmall()
            .ghost()
            .label(sort_label(self, mode))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.update_proxy_head(&group_name, |head| head.sort = next_sort(&head.sort));
                cx.notify();
            }))
    }

    fn group_flag_button(&mut self, index: usize, group: &str, kind: &str, on: bool, label: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let group_name = group.to_string();
        let kind_name = kind.to_string();
        let mut button = Button::new(SharedString::from(format!("head-{kind}-{index}"))).xsmall().label(label.to_string());
        button = if on { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.update_proxy_head(&group_name, |head| match kind_name.as_str() {
                "filter" => head.filter_open = !head.filter_open,
                "url" => head.url_open = !head.url_open,
                _ => head.show = !head.show,
            });
            cx.notify();
        }))
    }

    fn group_filter_row(&mut self, group: &str, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let input = if let Some(input) = self.filter_inputs.get(group) {
            input.clone()
        } else {
            let seeded = self.group_head(group).filter;
            let placeholder = self.say("过滤节点", "Filter nodes").to_string();
            let input = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder);
                state.set_value(seeded, window, cx);
                state
            });
            let group_name = group.to_string();
            cx.subscribe_in(&input, window, move |this, state, event, _, cx| {
                if matches!(event, gpui_kit::component::input::InputEvent::Change) {
                    let value = state.read(cx).value().to_string();
                    this.update_proxy_head(&group_name, |head| head.filter = value);
                    cx.notify();
                }
            }).detach();
            self.filter_inputs.insert(group.to_string(), input.clone());
            input
        };
        let head = self.group_head(group);
        let invalid = crate::widgets::TextSearch::new(&head.filter, head.case_sensitive, head.whole_word, head.use_regex).invalid();
        let mut row = h_flex().w_full().gap_1().items_center().child(div().flex_1().min_w(px(120.)).child(Input::new(&input).small()));
        for (flag, zh, en, on) in [
            ("case", "大小写", "Aa", head.case_sensitive),
            ("word", "全字", "Word", head.whole_word),
            ("regex", "正则", ".*", head.use_regex),
        ] {
            let group_name = group.to_string();
            let flag_name = flag.to_string();
            let mut button = Button::new(SharedString::from(format!("gfilter-{flag}-{group}"))).xsmall().label(self.say(zh, en).to_string());
            button = if on { button.primary() } else { button.ghost() };
            row = row.child(button.on_click(cx.listener(move |this, _, _, cx| {
                this.update_proxy_head(&group_name, |head| match flag_name.as_str() {
                    "case" => head.case_sensitive = !head.case_sensitive,
                    "word" => head.whole_word = !head.whole_word,
                    _ => head.use_regex = !head.use_regex,
                });
                cx.notify();
            })));
        }
        if invalid {
            row = row.child(div().text_xs().text_color(rgb(0xFF453A)).child(self.say("无效的正则表达式", "Invalid regular expression")));
        }
        row.into_any_element()
    }

    fn group_open(&self, name: &str, index: usize) -> bool {
        let key = format!("open-proxy-{name}");
        if self.marks.contains_key(&key) {
            self.marked(&key)
        } else {
            index == 0
        }
    }

    fn group_card(&mut self, index: usize, group: ProxyGroup, search: &crate::widgets::TextSearch, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.group_open(&group.name, index);
        let group_name = group.name.clone();
        let count = group.nodes.len();
        let icon = group_icon_view(self, &group, cx);
        let head = self.group_head(&group.name);
        let timeout = group_delay_timeout(self.snap.verge.latency_timeout);
        let group_search = crate::widgets::TextSearch::new(&head.filter, head.case_sensitive, head.whole_word, head.use_regex);
        let mut nodes = group
            .nodes
            .iter()
            .filter(|node| {
                let page_hit = search.idle() || search.hit(&group.name) || search.hit(&node.name);
                page_hit && node_passes_filter(self, node, &head, &group_search)
            })
            .cloned()
            .collect::<Vec<_>>();
        match head.sort.as_str() {
            "name" => nodes.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase())),
            "delay" => nodes.sort_by(|left, right| {
                delay_rank(self.delay_of(&left.name), timeout).cmp(&delay_rank(self.delay_of(&right.name), timeout))
            }),
            _ => {}
        }
        if self.mark_text("proxy-locate") == group.name {
            if let Some(index) = nodes.iter().position(|node| node.name == group.now) {
                let current = nodes.remove(index);
                nodes.insert(0, current);
            }
        }
        let show_detail = head.show;
        let now = group.now.clone();
        let current = if now.is_empty() { "—".to_string() } else { now.clone() };
        let title = v_flex()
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
            .child(div().font_semibold().text_ellipsis().text_color(ink(cx)).child(group.name.clone()))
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
                    .child(div().text_xs().text_color(muted(cx)).text_ellipsis().child(current.clone())),
            );
        let tools = h_flex()
            .gap_2()
            .items_center()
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
                Button::new(SharedString::from(format!("locate-group-{index}")))
                    .xsmall()
                    .ghost()
                    .label(self.say("当前节点", "Locate"))
                    .on_click(cx.listener({
                        let group_name = group_name.clone();
                        let now = now.clone();
                        move |this, _, _, cx| {
                            this.set_mark(format!("open-proxy-{group_name}"), "1");
                            this.set_mark("proxy-locate", group_name.clone());
                            if now.is_empty() {
                                this.toast(false, this.say("暂无激活的代理节点", "No active node"));
                            }
                            cx.notify();
                        }
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("delay-group-{index}")))
                    .xsmall()
                    .ghost()
                    .loading(self.busy(&format!("delay-group:{group_name}")))
                    .label(self.say("延迟测试", "Delay check"))
                    .on_click(cx.listener({
                        let group_name = group_name.clone();
                        move |this, _, _, cx| {
                            this.queue_group_delay(&group_name, cx);
                            cx.notify();
                        }
                    })),
            )
            .child(self.group_sort_button(index, &group_name, &head.sort, cx))
            .child(self.group_flag_button(index, &group_name, "filter", head.filter_open, self.say("过滤节点", "Filter"), cx))
            .child(self.group_flag_button(index, &group_name, "url", head.url_open, self.say("延迟测试链接", "Test URL"), cx))
            .child(self.group_flag_button(index, &group_name, "show", head.show, if head.show { self.say("隐藏节点细节", "Hide details") } else { self.say("展示节点细节", "Show details") }, cx))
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
        let mut header = h_flex().w_full().items_center().gap_2();
        if let Some(icon) = icon {
            header = header.child(icon);
        }
        header = if self.snap.verge.proxy_tools_left {
            header.child(tools).child(title)
        } else {
            header.child(title).child(tools)
        };
        let latency = if open && head.url_open { Some(self.group_latency_row(&group_name, window, cx)) } else { None };
        v_flex()
            .gap_2()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(header)
            .when(open && head.filter_open, |this| this.child(self.group_filter_row(&group_name, window, cx)))
            .children(latency)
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


    fn group_latency_row(&mut self, group: &str, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let saved = self.snap.profiles.iter().find(|item| item.current).and_then(|item| item.latency_urls.get(group).cloned()).unwrap_or_default();
        let input = if let Some(input) = self.latency_inputs.get(group) {
            input.clone()
        } else {
            let seeded = saved;
            let input = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder("延迟测试链接");
                state.set_value(seeded, window, cx);
                state
            });
            self.latency_inputs.insert(group.to_string(), input.clone());
            input
        };
        let group_name = group.to_string();
        let field = input.clone();
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(div().w(px(280.)).child(Input::new(&field).small()))
            .child(
                Button::new(SharedString::from(format!("save-latency-{group}")))
                    .xsmall()
                    .ghost()
                    .label(self.say("保存", "Save"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let url = field.read(cx).value().trim().to_string();
                        if !url.is_empty() && !crate::bridge::valid_test_url(&url) {
                            this.toast(false, this.say("延迟测试链接无效", "Invalid latency test URL"));
                        } else {
                            this.send(Cmd::SaveLatencyUrl { group: group_name.clone(), url });
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn node_width(&self) -> f32 {
        match self.snap.verge.proxy_layout_column {
            1 => 640.,
            2 => 320.,
            3 => 220.,
            4 => 168.,
            5 => 136.,
            _ => 220.,
        }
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
        let selecting = self.busy(&format!("select:{group}:{name}"));
        let pinned_node = self.snap.groups.iter().any(|item| item.name == group && !item.fixed.is_empty() && item.fixed == node.name);
        let url_test = self.snap.groups.iter().any(|item| {
            item.name == group && matches!(item.kind.to_ascii_lowercase().as_str(), "url-test" | "urltest")
        });
        let delay_name = name.clone();
        let delay_group = group.to_string();
        let delay_view = h_flex()
            .gap_1()
            .items_center()
            .when(testing, |this| this.child(crate::widgets::spin()))
            .child(div().text_xs().text_color(delay_color(delay)).child(delay_text(delay, testing)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    let url = this.group_test_url(&delay_group);
                    this.request(format!("delay:{delay_name}"), Cmd::DelayOne { name: delay_name.clone(), url });
                    cx.notify();
                }),
            );
        let choose_name = name;
        let choose_group = group.to_string();
        let choose = cx.listener(move |this, _, _, cx| {
            this.choose_node(choose_group.clone(), choose_name.clone());
            cx.notify();
        });
        let width = self.node_width();
        if show_detail {
            v_flex()
                .w(px(width))
                .min_w(px(0.))
                .gap(px(4.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .when(selecting, |this| this.child(crate::widgets::spin()))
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
                        })
                        .when(pinned_node, |row| {
                            row.child(div().text_xs().text_color(muted(cx)).child(if url_test {
                                self.say("进行延迟测试，以取消固定", "Test delay to unpin")
                            } else {
                                "📌"
                            }))
                        }),
                )
                .child(delay_view)
                .on_mouse_down(MouseButton::Left, choose)
                .into_any_element()
        } else {
            h_flex()
                .w(px(width))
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
                .when(selecting, |this| this.child(crate::widgets::spin()))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(node.name),
                )
                .when(pinned_node, |row| {
                    row.child(div().text_xs().child(if url_test {
                        self.say("📌 测速取消固定", "📌 Unpin by test")
                    } else {
                        "📌"
                    }))
                }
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

fn group_icon_view(app: &VergeApp, group: &ProxyGroup, cx: &mut Context<VergeApp>) -> Option<gpui_kit::AnyElement> {
    if !app.snap.verge.enable_group_icon {
        return None;
    }
    let raw = group.icon.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(asset) = crate::bridge::cached_icon_asset(raw) {
        let picture = if asset.ends_with(".svg") {
            gpui_kit::svg().path(asset).w(px(32.)).h(px(32.)).into_any_element()
        } else {
            gpui_kit::img(asset).w(px(32.)).h(px(32.)).into_any_element()
        };
        return Some(
            div()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(8.))
                .overflow_hidden()
                .bg(line(cx))
                .child(picture)
                .into_any_element(),
        );
    }
    let text = group_icon_text(group)?;
    Some(
        div()
            .w(px(32.))
            .h(px(32.))
            .rounded(px(8.))
            .bg(line(cx))
            .items_center()
            .justify_center()
            .text_sm()
            .child(text)
            .into_any_element(),
    )
}

fn sort_label(app: &VergeApp, mode: &str) -> String {
    match mode {
        "delay" => app.say("按延迟排序", "Sort by delay").to_string(),
        "name" => app.say("按名称排序", "Sort by name").to_string(),
        _ => app.say("默认排序", "Sort by default").to_string(),
    }
}

fn next_sort(mode: &str) -> String {
    match mode {
        "" | "default" => "delay".into(),
        "delay" => "name".into(),
        _ => String::new(),
    }
}

fn group_delay_timeout(value: u64) -> i64 {
    if value == 0 { 10000 } else { value as i64 }
}

fn delay_rank(delay: Option<i64>, timeout: i64) -> (u8, i64) {
    match delay {
        None => (4, 0),
        Some(value) if value < 0 => (3, 0),
        Some(value) if value >= 100_000 => (2, 0),
        Some(0) => (1, 0),
        Some(value) if value >= timeout => (1, 0),
        Some(value) => (0, value),
    }
}

fn node_passes_filter(app: &VergeApp, node: &ProxyNode, head: &ProxyHeadState, search: &crate::widgets::TextSearch) -> bool {
    let query = head.filter.trim();
    if query.is_empty() {
        return true;
    }
    if let Some((symbol, token)) = delay_query(query) {
        let Some(delay) = app.delay_of(&node.name) else { return false };
        if delay < 0 {
            return false;
        }
        let token = token.to_ascii_lowercase();
        if symbol == '=' && token == "error" {
            return delay >= 100_000;
        }
        if symbol == '=' && token == "timeout" {
            return delay < 100_000 && delay >= 3000;
        }
        let Ok(value) = token.parse::<i64>() else { return false };
        return match symbol {
            '=' => delay == value,
            '<' => delay <= value,
            '>' => delay >= value,
            _ => false,
        };
    }
    if let Some(kind) = type_query(query) {
        return node.kind.to_ascii_lowercase().contains(&kind.to_ascii_lowercase());
    }
    search.hit(&node.name)
}

fn delay_query(query: &str) -> Option<(char, &str)> {
    if query.len() < 6 || !query.is_char_boundary(5) || !query[..5].eq_ignore_ascii_case("delay") {
        return None;
    }
    let rest = &query[5..];
    let symbol = rest.chars().next()?;
    if !matches!(symbol, '=' | '<' | '>') {
        return None;
    }
    let token = rest[symbol.len_utf8()..].trim();
    if token.is_empty() { None } else { Some((symbol, token)) }
}

fn type_query(query: &str) -> Option<&str> {
    if query.len() >= 5 && query.is_char_boundary(5) && query[..5].eq_ignore_ascii_case("type=") {
        let kind = query[5..].trim();
        if kind.is_empty() { None } else { Some(kind) }
    } else {
        None
    }
}

use crate::app::VergeApp;
use crate::model::*;
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, accent, card_bg, danger_color, dark, delay_color, delay_text_i18n, hover_bg, info_color,
    ink, line, line_strong, modal_shell, muted, page_frame_fixed, proto_badge, segmented_tabs,
    status_pill, subtle, success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::collapsible::Collapsible;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement as _, Window, div, px, rgb,
};

impl VergeApp {
    pub(crate) fn proxies_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.touch_proxy_heads();
        let english = self.en();
        let title = self.say("代理", "Proxies");
        let current = self.snap.verge.mode.clone();
        let mode_idx = if current.eq_ignore_ascii_case("global") {
            1
        } else if current.eq_ignore_ascii_case("direct") {
            2
        } else {
            0
        };
        let mode_busy = self.busy_prefix("mode:");
        let modes = h_flex()
            .items_center()
            .gap_2()
            .when(mode_busy, |row| row.child(widgets::spin()))
            .child(segmented_tabs(
                "proxy-mode-tabs",
                vec![
                    mode_label("rule", english).into(),
                    mode_label("global", english).into(),
                    mode_label("direct", english).into(),
                ],
                mode_idx,
                cx.listener(|this, idx: &usize, _, cx| {
                    let mode = match *idx {
                        1 => "global",
                        2 => "direct",
                        _ => "rule",
                    };
                    this.request(format!("mode:{mode}"), Cmd::SetMode(mode.to_string()));
                    cx.notify();
                }),
            ));

        let direct = self.snap.verge.mode.eq_ignore_ascii_case("direct");
        let has_groups = !self.snap.groups.is_empty();
        let show_providers = self.marked("show-providers") && !self.snap.providers.is_empty();
        let show_chain_confirm = self.marked("chain-confirm");
        let toolbar = self.proxies_toolbar(direct, has_groups, show_providers, cx);

        let content: AnyElement = if !has_groups && !self.snap.core_ok {
            self.empty_proxies(cx)
        } else if direct {
            self.direct_notice(cx)
        } else if !has_groups {
            self.no_groups(cx)
        } else {
            self.group_list(window, cx)
        };

        let body = v_flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .gap_3()
            .child(toolbar)
            .when(self.chain_on && !direct && has_groups, |col| {
                col.child(self.chain_bar(cx))
            })
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(content),
            );

        div()
            .relative()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(page_frame_fixed(cx, title, modes, body))
            .when(show_providers, |this| this.child(self.provider_dialog(cx)))
            .when(show_chain_confirm, |this| {
                this.child(self.chain_confirm_dialog(cx))
            })
    }

    fn proxies_toolbar(
        &mut self,
        direct: bool,
        has_groups: bool,
        show_providers: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let provider_count = self.snap.providers.len();
        let mut right = h_flex().flex_wrap().items_center().gap(px(6.));

        if !direct && has_groups {
            right = right
                .child(self.delay_active_button(cx))
                .child(self.sort_button(cx))
                .child(self.detail_button(cx))
                .child(div().w(px(1.)).h(px(16.)).mx(px(2.)).bg(line(cx)));
        }

        if provider_count > 0 {
            let badge_bg: Hsla = if show_providers {
                Hsla::from(rgb(0xFFFFFF)).opacity(0.22)
            } else {
                accent(cx).opacity(0.14)
            };
            let badge_fg: Hsla = if show_providers {
                rgb(0xFFFFFF).into()
            } else {
                accent(cx)
            };
            let count_badge = div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(999.))
                .bg(badge_bg)
                .text_size(px(10.))
                .font_semibold()
                .text_color(badge_fg)
                .child(provider_count.to_string());
            let mut provider_btn = Button::new("toggle-providers")
                .small()
                .icon(IconName::Boxes)
                .label(self.say("代理集合", "Providers"))
                .child(count_badge);
            provider_btn = if show_providers {
                provider_btn.primary()
            } else {
                provider_btn.ghost()
            };
            right = right.child(provider_btn.on_click(cx.listener(|this, _, _, cx| {
                this.toggle_mark("show-providers");
                cx.notify();
            })));
        }

        let mut chain_btn = Button::new("chain-mode")
            .small()
            .icon(if self.chain_on {
                IconName::Link
            } else {
                IconName::Waypoints
            })
            .label(self.say("链式代理", "Proxy Chain"));
        chain_btn = if self.chain_on {
            chain_btn.primary()
        } else {
            chain_btn.ghost()
        };
        right = right.child(chain_btn.on_click(cx.listener(|this, _, _, cx| {
            if !this.chain_on {
                this.set_mark("chain-confirm", "1");
            } else {
                this.chain_on = false;
                this.chain.clear();
                if !this.snap.chain.is_empty() {
                    this.request(
                        "chain",
                        Cmd::ApplyChain {
                            nodes: Vec::new(),
                            group: this.chain_group(),
                        },
                    );
                }
            }
            cx.notify();
        })));

        h_flex()
            .w_full()
            .min_w(px(0.))
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(10.))
            .py(px(8.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .when(!dark(cx), |s| s.shadow_xs())
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(200.))
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .max_w(px(240.))
                            .child(Input::new(&self.proxy_input).small()),
                    )
                    .child(self.search_tools("proxy", cx)),
            )
            .child(right)
            .into_any_element()
    }

    fn chain_confirm_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let title = self.say("启用链式代理", "Enable Proxy Chain");
        let body = v_flex()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(warning_color().opacity(0.11))
                    .border_1()
                    .border_color(warning_color().opacity(0.28))
                    .child(
                        div()
                            .pt(px(1.))
                            .text_color(warning_color())
                            .child(Icon::new(IconName::TriangleAlert).small()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_xs()
                            .whitespace_normal()
                            .text_color(ink(cx))
                            .child(self.say(
                                "链式代理会串联多个节点转发流量，将显著增加延迟并降低网速。如果您没有明确的业务需求，或不了解此项配置，建议保持关闭。",
                                "Chain proxy routes traffic through multiple hops, which significantly increases latency and reduces speed. Leave it off unless you specifically need it.",
                            )),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(muted(cx))
                    .child(self.say(
                        "开启后，您可以依次点击节点构建代理链（至少 2 个节点），点击「应用」才会生效。",
                        "Once enabled, click nodes in order to assemble a chain (at least 2 hops), then click Apply to activate.",
                    )),
            );

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("chain-confirm-cancel")
                    .ghost()
                    .small()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_mark("chain-confirm", "");
                        cx.notify();
                    })),
            )
            .child(
                Button::new("chain-confirm-ok")
                    .warning()
                    .small()
                    .icon(IconName::Link)
                    .label(self.say("确认启用", "Enable"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_mark("chain-confirm", "");
                        this.chain_on = true;
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "chain-confirm",
            440.,
            320.,
            title,
            Some((IconName::TriangleAlert, warning_color())),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.set_mark("chain-confirm", "");
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn no_groups(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let has_profile = self.snap.profiles.iter().any(|item| item.current);
        let title = if has_profile {
            self.say("暂无代理组", "No Proxy Groups")
        } else if self.snap.profiles.is_empty() {
            self.say("尚未导入订阅", "No Profiles Yet")
        } else {
            self.say("尚未激活订阅", "No Active Profile")
        };
        let subtitle = if has_profile {
            self.say(
                "当前订阅中没有可展示的代理组，请检查配置文件内容。",
                "This profile does not define any proxy groups to display.",
            )
        } else {
            self.say(
                "请先前往订阅页面导入并启用一个订阅配置。",
                "Import and activate a profile on the Profiles page first.",
            )
        };
        let action = Button::new("proxies-to-profiles")
            .primary()
            .small()
            .icon(IconName::FolderOpen)
            .label(self.say("前往订阅", "Go to Profiles"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.switch_page(Page::Profiles);
                cx.notify();
            }))
            .into_any_element();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(widgets::empty_state(
                cx,
                IconName::Layers,
                title,
                subtitle,
                Some(action),
            ))
            .into_any_element()
    }

    fn empty_proxies(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let actions = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("restart-from-proxy")
                    .primary()
                    .small()
                    .icon(IconName::RefreshCw)
                    .loading(self.busy("core-restart"))
                    .label(self.say("重启内核", "Restart Core"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request("core-restart", Cmd::RestartCore);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("logs-from-proxy")
                    .ghost()
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(self.say("日志目录", "Log Folder"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(Cmd::OpenDir(DirKind::Logs));
                        cx.notify();
                    })),
            )
            .into_any_element();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(widgets::empty_state(
                cx,
                IconName::ServerOff,
                self.say("内核暂不可用", "Core Unavailable"),
                self.say(
                    "无法从内核获取代理信息。请尝试重启内核；若问题仍然存在，请打开日志目录检查内核日志。",
                    "The core did not return proxy groups. Try restarting the core, or inspect the log folder.",
                ),
                Some(actions),
            ))
            .into_any_element()
    }

    fn direct_notice(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let action = Button::new("direct-to-rule")
            .primary()
            .small()
            .icon(IconName::Compass)
            .loading(self.busy("mode:rule"))
            .label(self.say("切换到规则模式", "Switch to Rule Mode"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.request("mode:rule", Cmd::SetMode("rule".into()));
                cx.notify();
            }))
            .into_any_element();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(widgets::empty_state(
                cx,
                IconName::Compass,
                self.say("直连模式", "Direct Mode"),
                self.say(
                    "当前所有流量直接连接目标地址，不经过任何代理节点。",
                    "All traffic connects directly and bypasses proxy nodes.",
                ),
                Some(action),
            ))
            .into_any_element()
    }

    fn group_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
        let show_nav = self.snap.verge.hover_navigator && !self.snap.groups.is_empty();
        let names: Vec<String> = self
            .snap
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect();
        let cards: Vec<AnyElement> = groups
            .into_iter()
            .enumerate()
            .filter(|(_, group)| {
                search.idle()
                    || search.hit(&group.name)
                    || group.nodes.iter().any(|node| search.hit(&node.name))
            })
            .map(|(index, group)| {
                let is_jumped = !jump.is_empty() && group.name == jump;
                self.group_card(index, group, is_jumped, &search, window, cx)
            })
            .collect();

        let scroll_content: AnyElement = if cards.is_empty() {
            let clear = Button::new("proxy-clear-search")
                .ghost()
                .small()
                .icon(IconName::X)
                .label(self.say("清除搜索", "Clear Search"))
                .on_click(cx.listener(|this, _, window, cx| {
                    crate::app::set_input(&this.proxy_input, "", window, cx);
                    this.proxy_query.clear();
                    cx.notify();
                }))
                .into_any_element();
            widgets::empty_state(
                cx,
                IconName::Search,
                self.say("未找到匹配的代理组或节点", "No Matching Proxies"),
                self.say(
                    "尝试调整关键词或关闭筛选条件。",
                    "Try a different keyword or adjust search flags.",
                ),
                Some(clear),
            )
        } else {
            v_flex()
                .w_full()
                .min_w(px(0.))
                .gap_3()
                .pb(px(16.))
                .children(cards)
                .into_any_element()
        };

        h_flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .items_start()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .id("proxies-scroll")
                    .pr(px(4.))
                    .child(scroll_content),
            )
            .when(show_nav, |row| {
                row.child(
                    v_flex()
                        .h_full()
                        .min_h(px(0.))
                        .flex_shrink_0()
                        .justify_center()
                        .child(self.letter_nav(names, cx)),
                )
            })
            .into_any_element()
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
        let typed = self
            .latency_inputs
            .get(group)
            .map(|input| input.read(cx).value().trim().to_string())
            .unwrap_or_default();
        if !typed.is_empty() && !crate::bridge::valid_test_url(&typed) {
            self.toast(false, self.say("延迟测试链接无效", "Invalid latency test URL"));
            return;
        }
        if !typed.is_empty() {
            self.send(Cmd::SaveLatencyUrl {
                group: group.to_string(),
                url: typed.clone(),
            });
        }
        let url = if typed.is_empty() {
            self.group_test_url(group)
        } else {
            typed
        };
        let extra = found
            .nodes
            .iter()
            .map(|node| format!("delay:{}", node.name))
            .collect::<Vec<_>>();
        self.request_with(
            format!("delay-group:{group}"),
            extra,
            Cmd::DelayGroup {
                group: group.to_string(),
                url,
            },
        );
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
        } else if self
            .snap
            .groups
            .iter()
            .any(|item| item.name == group && !item.fixed.is_empty() && item.fixed == name)
        {
            self.request(format!("select:{group}:{name}"), Cmd::UnfixProxy { group });
        } else {
            self.request(
                format!("select:{group}:{name}"),
                Cmd::SelectProxy { group, name },
            );
        }
    }

    fn delay_active_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self
            .active_group_name()
            .is_some_and(|group| self.busy(&format!("delay-group:{group}")));
        let tip = self.say("测试当前展开组延迟", "Test delay for active group");
        let btn = Button::new("delay-active")
            .small()
            .ghost()
            .icon(IconName::Zap)
            .loading(busy)
            .tooltip(tip)
            .label(self.say("测速", "Delay"));
        btn.on_click(cx.listener(|this, _, _, cx| {
            if let Some(group) = this.active_group_name() {
                this.queue_group_delay(&group, cx);
            }
            cx.notify();
        }))
    }

    fn sort_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self
            .active_group_name()
            .map(|group| self.group_head(&group).sort)
            .unwrap_or_default();
        let label = sort_label(self, &mode);
        let icon = sort_icon(&mode);
        let active = !mode.is_empty() && mode != "default";
        let mut button = Button::new("proxy-sort")
            .small()
            .icon(icon)
            .tooltip(label.clone())
            .label(label);
        button = if active { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(|this, _, _, cx| {
            if let Some(group) = this.active_group_name() {
                this.update_proxy_head(&group, |head| head.sort = next_sort(&head.sort));
            }
            cx.notify();
        }))
    }

    fn detail_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self
            .active_group_name()
            .map(|group| self.group_head(&group).show)
            .unwrap_or(true);
        let tip = if on {
            self.say("当前详细模式，点击切换紧凑模式", "Detailed view (click for compact)")
        } else {
            self.say("当前紧凑模式，点击切换详细模式", "Compact view (click for detailed)")
        };
        let mut button = Button::new("proxy-detail")
            .small()
            .icon(if on { IconName::Eye } else { IconName::EyeOff })
            .tooltip(tip);
        button = if on { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(|this, _, _, cx| {
            if let Some(group) = this.active_group_name() {
                this.update_proxy_head(&group, |head| head.show = !head.show);
            }
            cx.notify();
        }))
    }

    fn letter_nav(&mut self, names: Vec<String>, cx: &mut Context<Self>) -> AnyElement {
        let current = self.mark_text("proxy-jump");
        div()
            .max_h_full()
            .min_h(px(0.))
            .rounded(px(999.))
            .bg(well_bg(cx))
            .border_1()
            .border_color(line(cx))
            .overflow_hidden()
            .child(
                v_flex()
                    .max_h_full()
                    .min_h(px(0.))
                    .py(px(6.))
                    .px(px(3.))
                    .gap(px(2.))
                    .items_center()
                    .overflow_y_scrollbar()
                    .id("proxy-letter-nav")
                    .children(names.into_iter().enumerate().map(|(idx, name)| {
                        let letter = name.chars().next().unwrap_or('#').to_string();
                        let selected = current == name;
                        let tip = SharedString::from(name.clone());
                        let value = name;
                        div()
                            .id(SharedString::from(format!("nav-letter-{idx}")))
                            .w(px(22.))
                            .h(px(20.))
                            .flex_shrink_0()
                            .rounded(px(999.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .font_semibold()
                            .cursor_pointer()
                            .when(selected, |s| s.bg(accent(cx)).text_color(rgb(0xFFFFFF)))
                            .when(!selected, |s| {
                                s.text_color(muted(cx))
                                    .hover(|h| h.bg(hover_bg(cx)).text_color(ink(cx)))
                            })
                            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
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
                    })),
            )
            .into_any_element()
    }

    fn chain_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let chain = self.chain.clone();
        let len = chain.len();
        let hint = if chain.is_empty() {
            self.say(
                "按顺序点击下方节点添加到代理链（入口 → 中继 → 出口）",
                "Click nodes below in order to build a chain (Entry → Relay → Exit)",
            )
            .to_string()
        } else if len == 1 {
            self.say(
                "链式代理至少需要 2 个节点，请再选择一个出口节点。",
                "A chain requires at least 2 nodes. Pick an exit node next.",
            )
            .to_string()
        } else {
            String::new()
        };

        let mut hops: Vec<AnyElement> = Vec::new();
        for (index, name) in chain.iter().enumerate() {
            if index > 0 {
                hops.push(
                    div()
                        .flex_shrink_0()
                        .text_color(subtle(cx))
                        .child(Icon::new(IconName::ArrowRight).xsmall())
                        .into_any_element(),
                );
            }
            let (role_label, role_color) = if index == 0 {
                (self.say("入口", "Entry"), info_color())
            } else if len > 1 && index + 1 == len {
                (self.say("出口", "Exit"), success_color())
            } else {
                (self.say("中继", "Relay"), warning_color())
            };

            let chip = h_flex()
                .items_center()
                .gap(px(6.))
                .pl(px(6.))
                .pr(px(4.))
                .py(px(4.))
                .rounded(px(9.))
                .bg(well_bg(cx))
                .border_1()
                .border_color(line(cx))
                .child(
                    div()
                        .w(px(18.))
                        .h(px(18.))
                        .rounded(px(999.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(accent(cx).opacity(0.16))
                        .text_size(px(10.))
                        .font_semibold()
                        .text_color(accent(cx))
                        .child(format!("{}", index + 1)),
                )
                .child(status_pill(role_label, role_color))
                .child(
                    div()
                        .max_w(px(160.))
                        .text_xs()
                        .font_medium()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(name.clone()),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(1.))
                        .child(
                            Button::new(SharedString::from(format!("chain-up-{index}")))
                                .xsmall()
                                .ghost()
                                .icon(IconName::ArrowUp)
                                .disabled(index == 0)
                                .tooltip(self.say("前移", "Move earlier"))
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
                                .icon(IconName::ArrowDown)
                                .disabled(index + 1 >= len)
                                .tooltip(self.say("后移", "Move later"))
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
                                .icon(IconName::X)
                                .tooltip(self.say("移除", "Remove"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if index < this.chain.len() {
                                        this.chain.remove(index);
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            hops.push(chip.into_any_element());
        }

        v_flex()
            .w_full()
            .flex_none()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(14.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(warning_color().opacity(0.35))
            .when(!dark(cx), |s| s.shadow_xs())
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .bg(warning_color().opacity(0.11))
                    .border_1()
                    .border_color(warning_color().opacity(0.26))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(warning_color())
                                    .child(Icon::new(IconName::TriangleAlert).xsmall()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(ink(cx))
                                    .child(self.say(
                                        "链式代理会显著降低网速。如果您没有明确的业务需求，或不了解此项配置，请保持关闭。",
                                        "Chain proxy is much slower. Leave it off unless you specifically need it.",
                                    )),
                            ),
                    )
                    .when(!self.snap.chain.is_empty(), |row| {
                        row.child(status_pill(
                            self.say("已生效", "Active"),
                            success_color(),
                        ))
                    }),
            )
            .when(!hops.is_empty(), |col| {
                col.child(h_flex().w_full().flex_wrap().gap(px(6.)).items_center().children(hops))
            })
            .when(!hint.is_empty(), |col| {
                col.child(div().text_xs().text_color(muted(cx)).child(hint))
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("chain-clear")
                            .ghost()
                            .small()
                            .icon(IconName::Trash)
                            .disabled(chain.is_empty())
                            .label(self.say("清空", "Clear"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.chain.clear();
                                cx.notify();
                            })),
                    )
                    .when(!self.snap.chain.is_empty(), |row| {
                        row.child(
                            Button::new("chain-disconnect")
                                .danger()
                                .small()
                                .icon(IconName::Unlink)
                                .loading(self.busy("chain"))
                                .label(self.say("断开", "Disconnect"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.chain.clear();
                                    this.request(
                                        "chain",
                                        Cmd::ApplyChain {
                                            nodes: Vec::new(),
                                            group: this.chain_group(),
                                        },
                                    );
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("chain-apply")
                            .primary()
                            .small()
                            .icon(IconName::Check)
                            .loading(self.busy("chain"))
                            .label(self.say("应用", "Apply"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.chain.len() < 2 {
                                    this.toast(
                                        false,
                                        this.say(
                                            "链式代理至少需要 2 个节点",
                                            "A chain needs at least 2 nodes",
                                        ),
                                    );
                                } else {
                                    let group = this.chain_group();
                                    this.request(
                                        "chain",
                                        Cmd::ApplyChain {
                                            nodes: this.chain.clone(),
                                            group,
                                        },
                                    );
                                }
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn provider_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let count = self.snap.providers.len();
        let title = format!("{} ({count})", self.say("代理集合", "Proxy Providers"));
        let body = self.provider_bar(false, cx);
        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("close-providers")
                    .small()
                    .ghost()
                    .label(self.say("关闭", "Close"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_mark("show-providers", "");
                        cx.notify();
                    })),
            )
            .child(
                Button::new("update-all-providers")
                    .primary()
                    .small()
                    .icon(IconName::RefreshCw)
                    .loading(self.busy_prefix("provider:false:"))
                    .label(self.say("更新全部", "Update All"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let names: Vec<String> = this
                            .snap
                            .providers
                            .iter()
                            .map(|item| item.name.clone())
                            .collect();
                        if names.is_empty() {
                            this.toast(
                                false,
                                this.say("没有可更新的代理集合", "No providers available to update"),
                            );
                        } else {
                            for name in names {
                                this.request(
                                    format!("provider:false:{name}"),
                                    Cmd::UpdateProvider { rules: false, name },
                                );
                            }
                        }
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "proxy-providers",
            580.,
            460.,
            title,
            Some((IconName::Boxes, accent(cx))),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.set_mark("show-providers", "");
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    pub(crate) fn provider_bar(
        &mut self,
        rules: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let providers = if rules {
            self.snap.rule_providers.clone()
        } else {
            self.snap.providers.clone()
        };
        let english = self.en();
        let rows: Vec<_> = providers
            .into_iter()
            .map(|provider| {
                let name = provider.name.clone();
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
                let count_text = format!(
                    "{} {}",
                    provider.count,
                    if rules {
                        self.say("条规则", "rules")
                    } else {
                        self.say("个节点", "nodes")
                    }
                );
                let when = relative_updated(&provider.updated, english);
                let updating = self.busy(&format!("provider:{rules}:{name}"));
                h_flex()
                    .w_full()
                    .px(px(12.))
                    .py(px(10.))
                    .gap_3()
                    .items_center()
                    .rounded(px(10.))
                    .bg(well_bg(cx).opacity(0.65))
                    .border_1()
                    .border_color(line(cx))
                    .hover(|s| s.bg(hover_bg(cx)).border_color(line_strong(cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(5.))
                            .child(
                                h_flex()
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
                                            .child(name.clone()),
                                    )
                                    .child(status_pill(count_text, accent(cx))),
                            )
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .items_center()
                                    .flex_wrap()
                                    .child(proto_badge(vehicle, cx))
                                    .child(proto_badge(behavior, cx))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(subtle(cx))
                                            .text_ellipsis()
                                            .child(when),
                                    ),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("provider-{rules}-{name}")))
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .loading(updating)
                            .label(self.say("更新", "Update"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.request(
                                    format!("provider:{rules}:{name}"),
                                    Cmd::UpdateProvider {
                                        rules,
                                        name: name.clone(),
                                    },
                                );
                                cx.notify();
                            })),
                    )
            })
            .collect();
        v_flex().w_full().gap_2().children(rows)
    }

    fn chain_group(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("global") {
            "GLOBAL".to_string()
        } else {
            self.active_group_name().unwrap_or_default()
        }
    }

    fn touch_proxy_heads(&mut self) {
        let uid = self
            .snap
            .profiles
            .iter()
            .find(|item| item.current)
            .map(|item| item.uid.clone())
            .unwrap_or_default();
        if uid == self.proxy_head_profile {
            return;
        }
        self.proxy_head_profile = uid.clone();
        self.proxy_heads = crate::store::load_proxy_heads(&uid);
        self.filter_inputs.clear();
        self.latency_inputs.clear();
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

    fn group_sort_button(
        &mut self,
        group: &str,
        mode: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let group_name = group.to_string();
        let active = !mode.is_empty() && mode != "default";
        let mut btn = Button::new(SharedString::from(format!("sort-group-{group}")))
            .xsmall()
            .icon(sort_icon(mode))
            .tooltip(sort_label(self, mode));
        btn = if active { btn.primary() } else { btn.ghost() };
        btn.on_click(cx.listener(move |this, _, _, cx| {
            this.update_proxy_head(&group_name, |head| head.sort = next_sort(&head.sort));
            cx.notify();
        }))
    }

    fn group_flag_button(
        &mut self,
        group: &str,
        kind: &str,
        on: bool,
        icon: IconName,
        tip: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let group_name = group.to_string();
        let kind_name = kind.to_string();
        let mut button = Button::new(SharedString::from(format!("head-{kind}-{group}")))
            .xsmall()
            .icon(icon)
            .tooltip(tip.to_string());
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

    fn group_filter_row(
        &mut self,
        group: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let input = if let Some(input) = self.filter_inputs.get(group) {
            input.clone()
        } else {
            let seeded = self.group_head(group).filter;
            let placeholder = self
                .say(
                    "过滤节点（支持 delay<200 / type=ss）",
                    "Filter nodes (supports delay<200 / type=ss)",
                )
                .to_string();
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
            })
            .detach();
            self.filter_inputs.insert(group.to_string(), input.clone());
            input
        };
        let head = self.group_head(group);
        let invalid = crate::widgets::TextSearch::new(
            &head.filter,
            head.case_sensitive,
            head.whole_word,
            head.use_regex,
        )
        .invalid();
        let mut row = h_flex()
            .w_full()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(8.))
            .bg(well_bg(cx).opacity(0.6))
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .child(Input::new(&input).small()),
            );
        for (flag, zh, en, tip_zh, tip_en, on) in [
            ("case", "Aa", "Aa", "区分大小写", "Match case", head.case_sensitive),
            ("word", "全字", "Word", "全字匹配", "Whole word", head.whole_word),
            ("regex", ".*", ".*", "正则表达式", "Regular expression", head.use_regex),
        ] {
            let group_name = group.to_string();
            let flag_name = flag.to_string();
            let mut button = Button::new(SharedString::from(format!("gfilter-{flag}-{group}")))
                .xsmall()
                .tooltip(self.say(tip_zh, tip_en))
                .label(self.say(zh, en).to_string());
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
            row = row.child(
                div()
                    .text_xs()
                    .text_color(danger_color())
                    .child(self.say("无效正则", "Invalid regex")),
            );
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

    fn group_card(
        &mut self,
        index: usize,
        group: ProxyGroup,
        is_jumped: bool,
        search: &crate::widgets::TextSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.group_open(&group.name, index);
        let group_name = group.name.clone();
        let total_count = group.nodes.len();
        let icon = group_icon_view(self, &group, cx);
        let head = self.group_head(&group.name);
        let timeout = group_delay_timeout(self.snap.verge.latency_timeout);
        let group_search = crate::widgets::TextSearch::new(
            &head.filter,
            head.case_sensitive,
            head.whole_word,
            head.use_regex,
        );
        let (shown_count, nodes) = if open {
            let mut filtered = group
                .nodes
                .iter()
                .filter(|node| {
                    let page_hit =
                        search.idle() || search.hit(&group.name) || search.hit(&node.name);
                    page_hit && node_passes_filter(self, node, &head, &group_search)
                })
                .cloned()
                .collect::<Vec<_>>();
            match head.sort.as_str() {
                "name" => filtered.sort_by(|left, right| {
                    left.name.to_lowercase().cmp(&right.name.to_lowercase())
                }),
                "delay" => filtered.sort_by(|left, right| {
                    delay_rank(self.delay_of(&left.name), timeout)
                        .cmp(&delay_rank(self.delay_of(&right.name), timeout))
                }),
                _ => {}
            }
            if self.mark_text("proxy-locate") == group.name {
                if let Some(pos) = filtered.iter().position(|node| node.name == group.now) {
                    let current = filtered.remove(pos);
                    filtered.insert(0, current);
                }
            }
            (filtered.len(), filtered)
        } else {
            let count = group
                .nodes
                .iter()
                .filter(|node| {
                    let page_hit =
                        search.idle() || search.hit(&group.name) || search.hit(&node.name);
                    page_hit && node_passes_filter(self, node, &head, &group_search)
                })
                .count();
            (count, Vec::new())
        };
        let count_label = if shown_count == total_count {
            total_count.to_string()
        } else {
            format!("{shown_count}/{total_count}")
        };
        let show_detail = head.show;
        let now = group.now.clone();
        let has_now = !now.is_empty();
        let now_delay = if has_now { self.delay_of(&now) } else { None };
        let now_testing = has_now && self.testing(&now);
        let english = self.en();

        let chev_angle = motion::spring_chevron_angle(
            SharedString::from(format!("proxy-chev-{}", group.name)),
            open,
            window,
            cx,
        );
        let chevron = div()
            .w(px(20.))
            .h(px(20.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .text_color(muted(cx))
            .child(Icon::new(IconName::ChevronRight).xsmall().rotate(chev_angle));

        let active_preview = h_flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(2.))
            .rounded(px(999.))
            .bg(well_bg(cx))
            .border_1()
            .border_color(line(cx))
            .max_w(px(260.))
            .child(
                div()
                    .w(px(7.))
                    .h(px(7.))
                    .rounded(px(999.))
                    .flex_shrink_0()
                    .bg(if has_now { success_color() } else { subtle(cx) }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_xs()
                    .font_medium()
                    .text_ellipsis()
                    .text_color(if has_now { ink(cx) } else { subtle(cx) })
                    .child(if has_now {
                        now.clone()
                    } else {
                        "—".to_string()
                    }),
            )
            .when(has_now && (now_delay.is_some() || now_testing), |pill| {
                pill.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .font_medium()
                        .text_color(delay_color(now_delay, cx))
                        .child(delay_text_i18n(now_delay, now_testing, english)),
                )
            });

        let title_region = h_flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let group_name = group_name.clone();
                    move |this, _, _, cx| {
                        let key = format!("open-proxy-{group_name}");
                        let currently_open = this.group_open(&group_name, index);
                        this.set_mark(key, if currently_open { "0" } else { "1" });
                        cx.notify();
                    }
                }),
            )
            .child(chevron)
            .children(icon)
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w(px(0.))
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .flex_shrink_1()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_sm()
                                    .font_semibold()
                                    .text_ellipsis()
                                    .text_color(ink(cx))
                                    .child(group.name.clone()),
                            )
                            .child(status_pill(
                                group.kind.clone(),
                                group_kind_color(&group.kind, cx),
                            ))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(7.))
                                    .py(px(1.))
                                    .rounded(px(999.))
                                    .bg(well_bg(cx))
                                    .border_1()
                                    .border_color(line(cx))
                                    .text_size(px(11.))
                                    .font_medium()
                                    .text_color(muted(cx))
                                    .child(count_label),
                            ),
                    )
                    .child(h_flex().w_full().min_w(px(0.)).child(active_preview)),
            );

        let delay_busy = self.busy(&format!("delay-group:{group_name}"));
        let delay_btn = Button::new(SharedString::from(format!("delay-group-{group_name}")))
            .xsmall()
            .ghost()
            .compact()
            .tooltip(self.say("测速", "Delay check"))
            .when(!delay_busy, |b| b.icon(IconName::Zap))
            .when(delay_busy, |b| {
                b.w(px(20.)).h(px(20.)).child(motion::spinning_icon(
                    SharedString::from(format!("gdelay-spin-{group_name}")),
                    IconName::RefreshCw,
                    accent(cx),
                ))
            })
            .on_click(cx.listener({
                let group_name = group_name.clone();
                move |this, _, _, cx| {
                    this.queue_group_delay(&group_name, cx);
                    cx.notify();
                }
            }));

        let tools = h_flex()
            .flex_shrink_0()
            .gap(px(3.))
            .items_center()
            .child(
                Button::new(SharedString::from(format!("locate-group-{group_name}")))
                    .xsmall()
                    .ghost()
                    .icon(IconName::LocateFixed)
                    .tooltip(self.say("定位当前节点", "Locate active node"))
                    .on_click(cx.listener({
                        let group_name = group_name.clone();
                        let now = now.clone();
                        move |this, _, _, cx| {
                            this.set_mark(format!("open-proxy-{group_name}"), "1");
                            this.set_mark("proxy-locate", group_name.clone());
                            if now.is_empty() {
                                this.toast(
                                    false,
                                    this.say("暂无激活的代理节点", "No active node"),
                                );
                            }
                            cx.notify();
                        }
                    })),
            )
            .child(delay_btn)
            .child(self.group_sort_button(&group_name, &head.sort, cx))
            .child(self.group_flag_button(
                &group_name,
                "filter",
                head.filter_open || !head.filter.is_empty(),
                IconName::Funnel,
                self.say("组内过滤", "Filter group"),
                cx,
            ))
            .child(self.group_flag_button(
                &group_name,
                "url",
                head.url_open,
                IconName::Link,
                self.say("自定义测速链接", "Custom test URL"),
                cx,
            ))
            .child(self.group_flag_button(
                &group_name,
                "show",
                head.show,
                if head.show {
                    IconName::Eye
                } else {
                    IconName::EyeOff
                },
                if head.show {
                    self.say("隐藏节点细节", "Compact view")
                } else {
                    self.say("展示节点细节", "Detailed view")
                },
                cx,
            ));

        let header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(14.))
            .py(px(11.))
            .hover(|s| s.bg(hover_bg(cx).opacity(0.45)))
            .map(|row| {
                if self.snap.verge.proxy_tools_left {
                    row.child(tools).child(title_region)
                } else {
                    row.child(title_region).child(tools)
                }
            });

        // Build node chips only while expanded so collapsed groups pay zero layout cost.
        let collapsible_body = if open {
            let filter_row = if head.filter_open {
                Some(self.group_filter_row(&group_name, window, cx))
            } else {
                None
            };
            let latency_row = if head.url_open {
                Some(self.group_latency_row(&group_name, window, cx))
            } else {
                None
            };
            let node_grid: AnyElement = if nodes.is_empty() {
                div()
                    .w_full()
                    .py(px(16.))
                    .text_center()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say("未找到匹配的节点", "No matching nodes"))
                    .into_any_element()
            } else {
                let cols = self.node_columns(window);
                let mut rows: Vec<AnyElement> = Vec::with_capacity(nodes.len().div_ceil(cols));
                let mut iter = nodes
                    .into_iter()
                    .map(|node| self.node_chip(&group_name, &now, node, show_detail, cx));
                loop {
                    let chunk: Vec<AnyElement> = iter.by_ref().take(cols).collect();
                    if chunk.is_empty() {
                        break;
                    }
                    let missing = cols.saturating_sub(chunk.len());
                    let mut row = h_flex()
                        .w_full()
                        .min_w(px(0.))
                        .gap(px(8.))
                        .items_stretch()
                        .children(chunk);
                    for _ in 0..missing {
                        row = row.child(div().flex_1().min_w(px(0.)));
                    }
                    rows.push(row.into_any_element());
                }
                v_flex()
                    .w_full()
                    .min_w(px(0.))
                    .gap(px(8.))
                    .children(rows)
                    .into_any_element()
            };

            Some(
                v_flex()
                    .w_full()
                    .gap(px(10.))
                    .px(px(14.))
                    .pt(px(10.))
                    .pb(px(14.))
                    .border_t_1()
                    .border_color(line(cx))
                    .children(filter_row)
                    .children(latency_row)
                    .child(node_grid),
            )
        } else {
            None
        };

        div()
            .w_full()
            .rounded(px(14.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(if is_jumped {
                accent(cx).opacity(0.6)
            } else {
                line(cx)
            })
            .when(!dark(cx), |s| s.shadow_xs())
            .overflow_hidden()
            .child(
                Collapsible::new()
                    .w_full()
                    .open(open)
                    .child(header)
                    .when_some(collapsible_body, |c, body| c.content(body)),
            )
            .into_any_element()
    }

    fn group_latency_row(
        &mut self,
        group: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saved = self
            .snap
            .profiles
            .iter()
            .find(|item| item.current)
            .and_then(|item| item.latency_urls.get(group).cloned())
            .unwrap_or_default();
        let input = if let Some(input) = self.latency_inputs.get(group) {
            input.clone()
        } else {
            let seeded = saved;
            let placeholder = self
                .say(
                    "自定义测速链接（留空使用全局默认）",
                    "Custom test URL (blank for global default)",
                )
                .to_string();
            let input = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder);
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
            .p(px(8.))
            .rounded(px(8.))
            .bg(well_bg(cx).opacity(0.6))
            .items_center()
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(muted(cx))
                    .child(Icon::new(IconName::Link).xsmall()),
            )
            .child(div().flex_1().min_w(px(200.)).child(Input::new(&field).small()))
            .child(
                Button::new(SharedString::from(format!("save-latency-{group}")))
                    .xsmall()
                    .primary()
                    .icon(IconName::Check)
                    .label(self.say("保存", "Save"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let url = field.read(cx).value().trim().to_string();
                        if !url.is_empty() && !crate::bridge::valid_test_url(&url) {
                            this.toast(
                                false,
                                this.say("延迟测试链接无效", "Invalid latency test URL"),
                            );
                        } else {
                            this.send(Cmd::SaveLatencyUrl {
                                group: group_name.clone(),
                                url,
                            });
                            this.toast(
                                true,
                                this.say("已保存自定义测速链接", "Custom test URL saved"),
                            );
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn node_columns(&self, window: &Window) -> usize {
        let fixed = self.snap.verge.proxy_layout_column;
        if (1..=5).contains(&fixed) {
            return usize::from(fixed);
        }
        let sidebar = if self.collapsed { 68. } else { 216. };
        let avail = f32::from(window.viewport_size().width) - sidebar - 100.;
        if avail >= 1120. {
            5
        } else if avail >= 860. {
            4
        } else if avail >= 600. {
            3
        } else if avail >= 360. {
            2
        } else {
            1
        }
    }

    fn node_chip(
        &mut self,
        group: &str,
        now: &str,
        node: ProxyNode,
        show_detail: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let english = self.en();
        let selected = now == node.name;
        let chain_pos = if self.chain_on {
            self.chain.iter().position(|n| n == &node.name)
        } else {
            None
        };
        let highlighted = selected || chain_pos.is_some();
        let delay = self.delay_of(&node.name);
        let testing = self.testing(&node.name);
        let name = node.name.clone();
        let kind = node.kind.clone();
        let selecting = self.busy(&format!("select:{group}:{name}"));
        let pinned_node = self
            .snap
            .groups
            .iter()
            .any(|item| item.name == group && !item.fixed.is_empty() && item.fixed == node.name);

        let border: Hsla = if highlighted {
            accent(cx).opacity(0.55)
        } else {
            line(cx)
        };
        let bg: Hsla = if highlighted {
            accent(cx).opacity(0.11)
        } else {
            card_bg(cx)
        };
        let hover_fill: Hsla = if highlighted {
            accent(cx).opacity(0.15)
        } else {
            hover_bg(cx)
        };
        let hover_border: Hsla = if highlighted {
            accent(cx).opacity(0.7)
        } else {
            line_strong(cx)
        };

        let delay_name = name.clone();
        let delay_group = group.to_string();
        let delay_spin_id = SharedString::from(format!("ndelay-spin-{group}-{name}"));
        let delay_view = h_flex()
            .flex_shrink_0()
            .gap(px(4.))
            .items_center()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(6.))
            .bg(well_bg(cx).opacity(0.75))
            .cursor_pointer()
            .hover(|s| s.bg(hover_bg(cx)))
            .when(testing, |row| {
                row.child(motion::spinning_icon(
                    delay_spin_id,
                    IconName::RefreshCw,
                    accent(cx),
                ))
            })
            .child(
                div()
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(if testing {
                        accent(cx)
                    } else {
                        delay_color(delay, cx)
                    })
                    .child(delay_text_i18n(delay, testing, english)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    let url = this.group_test_url(&delay_group);
                    this.request(
                        format!("delay:{delay_name}"),
                        Cmd::DelayOne {
                            name: delay_name.clone(),
                            url,
                        },
                    );
                    cx.notify();
                }),
            );

        let choose_name = name;
        let choose_group = group.to_string();
        let choose = cx.listener(move |this, _, _, cx| {
            this.choose_node(choose_group.clone(), choose_name.clone());
            cx.notify();
        });

        let accent_bar = div()
            .absolute()
            .left_0()
            .top(px(6.))
            .bottom(px(6.))
            .w(px(3.))
            .rounded_tr(px(3.))
            .rounded_br(px(3.))
            .bg(accent(cx));

        let chain_badge = chain_pos.map(|pos| {
            div()
                .flex_shrink_0()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(999.))
                .bg(accent(cx))
                .text_size(px(10.))
                .font_semibold()
                .text_color(rgb(0xFFFFFF))
                .child(format!("#{}", pos + 1))
        });

        let pin_badge = if pinned_node {
            Some(
                div()
                    .flex_shrink_0()
                    .text_color(accent(cx))
                    .child(Icon::new(IconName::Pin).xsmall()),
            )
        } else {
            None
        };

        if show_detail {
            let mut caps: Vec<AnyElement> = Vec::new();
            if !kind.is_empty() {
                caps.push(proto_badge(kind, cx));
            }
            for (enabled, label) in [
                (node.udp, "UDP"),
                (node.tfo, "TFO"),
                (node.xudp, "XUDP"),
                (node.mptcp, "MPTCP"),
                (node.smux, "SMUX"),
            ] {
                if enabled {
                    caps.push(proto_badge(label, cx));
                }
            }

            v_flex()
                .relative()
                .overflow_hidden()
                .flex_1()
                .min_w(px(0.))
                .gap(px(6.))
                .pl(if highlighted { px(12.) } else { px(10.) })
                .pr(px(10.))
                .py(px(8.))
                .rounded(px(10.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_fill).border_color(hover_border))
                .when(highlighted, |s| s.child(accent_bar))
                .child(
                    h_flex()
                        .w_full()
                        .min_w(px(0.))
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_sm()
                                .font_medium()
                                .text_ellipsis()
                                .text_color(ink(cx))
                                .child(node.name),
                        )
                        .when(selecting, |row| row.child(widgets::spin()))
                        .children(chain_badge)
                        .children(pin_badge),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .flex_wrap()
                                .gap(px(4.))
                                .items_center()
                                .children(caps),
                        )
                        .child(delay_view),
                )
                .on_mouse_down(MouseButton::Left, choose)
                .into_any_element()
        } else {
            h_flex()
                .relative()
                .overflow_hidden()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .gap(px(6.))
                .pl(if highlighted { px(12.) } else { px(10.) })
                .pr(px(8.))
                .py(px(6.))
                .rounded(px(9.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_fill).border_color(hover_border))
                .when(highlighted, |s| s.child(accent_bar))
                .when(selecting, |row| row.child(widgets::spin()))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .font_medium()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(node.name),
                )
                .children(chain_badge)
                .children(pin_badge)
                .child(delay_view)
                .on_mouse_down(MouseButton::Left, choose)
                .into_any_element()
        }
    }
}

fn group_kind_color(kind: &str, cx: &gpui_kit::App) -> Hsla {
    match kind.to_ascii_lowercase().as_str() {
        "urltest" | "url-test" => success_color(),
        "fallback" => warning_color(),
        "loadbalance" | "load-balance" => info_color(),
        _ => accent(cx),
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
        return "—".into();
    }
    let secs = chrono::DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|time| time.timestamp())
        .or_else(|| {
            let value = raw.parse::<i64>().ok()?;
            Some(if value > 10_000_000_000 {
                value / 1000
            } else {
                value
            })
        });
    let Some(secs) = secs else {
        return raw.to_string();
    };
    let now = chrono::Utc::now().timestamp();
    let delta = (now - secs).max(0);
    if delta < 45 {
        return if english {
            "just now".into()
        } else {
            "刚刚".into()
        };
    }
    if delta < 3600 {
        let n = (delta / 60).max(1);
        return if english {
            format!("{n} min ago")
        } else {
            format!("{n} 分钟前")
        };
    }
    if delta < 86_400 {
        let n = delta / 3600;
        return if english {
            format!("{n} hr ago")
        } else {
            format!("{n} 小时前")
        };
    }
    let n = delta / 86_400;
    if english {
        format!("{n} d ago")
    } else {
        format!("{n} 天前")
    }
}

fn group_icon_view(
    app: &VergeApp,
    group: &ProxyGroup,
    cx: &mut Context<VergeApp>,
) -> Option<AnyElement> {
    if !app.snap.verge.enable_group_icon {
        return None;
    }
    let raw = group.icon.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(asset) = crate::bridge::cached_icon_asset(raw) {
        let picture = if asset.ends_with(".svg") {
            gpui_kit::svg()
                .path(asset)
                .w(px(30.))
                .h(px(30.))
                .text_color(ink(cx))
                .into_any_element()
        } else {
            gpui_kit::img(asset)
                .w(px(30.))
                .h(px(30.))
                .into_any_element()
        };
        return Some(
            div()
                .w(px(32.))
                .h(px(32.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .overflow_hidden()
                .bg(well_bg(cx))
                .border_1()
                .border_color(line(cx))
                .child(picture)
                .into_any_element(),
        );
    }
    let text = group_icon_text(group)?;
    Some(
        div()
            .w(px(32.))
            .h(px(32.))
            .flex_shrink_0()
            .rounded(px(8.))
            .bg(well_bg(cx))
            .border_1()
            .border_color(line(cx))
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .font_medium()
            .text_color(ink(cx))
            .child(text)
            .into_any_element(),
    )
}

fn sort_icon(mode: &str) -> IconName {
    match mode {
        "delay" => IconName::ArrowDown01,
        "name" => IconName::ArrowDownAZ,
        _ => IconName::ArrowUpDown,
    }
}

fn sort_label(app: &VergeApp, mode: &str) -> String {
    match mode {
        "delay" => app.say("按延迟排序", "Sort by delay").to_string(),
        "name" => app.say("按名称排序", "Sort by name").to_string(),
        _ => app.say("默认排序", "Default order").to_string(),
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

fn node_passes_filter(
    app: &VergeApp,
    node: &ProxyNode,
    head: &ProxyHeadState,
    search: &crate::widgets::TextSearch,
) -> bool {
    let query = head.filter.trim();
    if query.is_empty() {
        return true;
    }
    if let Some((symbol, token)) = delay_query(query) {
        let Some(delay) = app.delay_of(&node.name) else {
            return false;
        };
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
        let Ok(value) = token.parse::<i64>() else {
            return false;
        };
        return match symbol {
            '=' => delay == value,
            '<' => delay <= value,
            '>' => delay >= value,
            _ => false,
        };
    }
    if let Some(kind) = type_query(query) {
        return node
            .kind
            .to_ascii_lowercase()
            .contains(&kind.to_ascii_lowercase());
    }
    search.hit(&node.name)
}

fn delay_query(query: &str) -> Option<(char, &str)> {
    if query.len() < 6
        || !query.is_char_boundary(5)
        || !query[..5].eq_ignore_ascii_case("delay")
    {
        return None;
    }
    let rest = &query[5..];
    let symbol = rest.chars().next()?;
    if !matches!(symbol, '=' | '<' | '>') {
        return None;
    }
    let token = rest[symbol.len_utf8()..].trim();
    if token.is_empty() {
        None
    } else {
        Some((symbol, token))
    }
}

fn type_query(query: &str) -> Option<&str> {
    if query.len() >= 5
        && query.is_char_boundary(5)
        && query[..5].eq_ignore_ascii_case("type=")
    {
        let kind = query[5..].trim();
        if kind.is_empty() { None } else { Some(kind) }
    } else {
        None
    }
}

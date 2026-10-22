use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::style::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::ElementExt as _;
use gpui_kit::base::Popup;
use gpui_kit::{div, px, relative, rgb, Anchor, Bounds, Context, Global, InteractiveElement as _, IntoElement, MouseButton, ParentElement, Pixels, SharedString, StatefulInteractiveElement as _};

use crate::app::VergeApp;
use crate::bridge::open_url;
use crate::model::*;
use crate::widgets::{self, accent, bytes, card, card_bg, dark, delay_color, ink, kv, line, muted, page_frame, stamp};

const HOME_PAIR_MIN: f32 = 236.;

impl VergeApp {
    pub(crate) fn home_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.snap.verge.home_cards.clone();
        let mut top: Vec<gpui_kit::AnyElement> = Vec::new();
        if cards.profile {
            top.push(self.profile_card(cx).into_any_element());
        }
        if cards.proxy {
            top.push(self.proxy_card(cx).into_any_element());
        }
        if cards.network {
            top.push(self.network_card(cx).into_any_element());
        }
        if cards.mode {
            top.push(self.mode_card(cx).into_any_element());
        }
        let traffic = if cards.traffic { Some(self.traffic_card(cx).into_any_element()) } else { None };
        let mut below: Vec<gpui_kit::AnyElement> = Vec::new();
        if cards.test {
            below.push(self.test_card(cx).into_any_element());
        }
        if cards.ip {
            below.push(self.ip_card(cx).into_any_element());
        }
        if cards.clashinfo {
            below.push(self.clash_card(cx).into_any_element());
        }
        if cards.systeminfo {
            below.push(self.system_card(cx).into_any_element());
        }

        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("home-lite")
                    .ghost()
                    .small()
                    .label(self.say("轻量模式", "Lite mode"))
                    .on_click(|_, _, _| crate::tray::enter_lightweight()),
            )
            .child(
                Button::new("manual")
                    .ghost()
                    .small()
                    .label(self.say("使用手册", "Manual"))
                    .on_click(|_, _, _| open_url("https://clash-verge-rev.github.io/index.html")),
            )
            .child(
                Button::new("home-settings")
                    .ghost()
                    .small()
                    .label(self.say("首页设置", "Home Settings"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_mark("home-draft", this.home_card_draft());
                        cx.notify();
                    })),
            );

        let body = v_flex()
            .w_full()
            .min_w(px(0.))
            .child(div().w_full().flex().flex_row().flex_wrap().items_stretch().children(top))
            .children(traffic.map(|card| div().w_full().px(px(6.)).py(px(6.)).child(card)))
            .child(div().w_full().flex().flex_row().flex_wrap().items_stretch().children(below));

        let dialog = if self.mark_text("home-draft").is_empty() {
            None
        } else {
            Some(self.home_cards_dialog(cx).into_any_element())
        };
        let page = page_frame(cx, self.say("首页", "Home"), actions, body);
        div().relative().size_full().min_w(px(0.)).min_h(px(0.)).child(page).children(dialog)
    }

    fn tile(&self, cx: &mut Context<Self>, title: &str, body: impl IntoElement) -> impl IntoElement {
        self.slot(widgets::fill_card(cx, title, body, None))
    }

    fn equal_tile(&self, cx: &mut Context<Self>, title: &str, body: impl IntoElement) -> impl IntoElement {
        self.slot(widgets::fill_card(cx, title, body, Some(HOME_PAIR_MIN)))
    }

    fn slot(&self, child: impl IntoElement) -> impl IntoElement {
        div().w(relative(0.5)).min_w(px(280.)).p(px(6.)).flex().flex_col().child(child)
    }

    fn proxy_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.snap.verge.mode.to_lowercase();
        let show_picker = mode == "direct" || mode == "global" || !self.selector_groups().is_empty();
        let target = self.current_node_name();
        let can_delay = !target.is_empty();
        let sort = match self.mark_text("proxy-sort").as_str() {
            "1" => 1,
            "2" => 2,
            _ => 0,
        };
        let sort_label = match sort {
            1 => self.say("按延迟排序", "Sort by delay"),
            2 => self.say("按名称排序", "Sort by name"),
            _ => self.say("默认排序", "Sort by default"),
        };
        let delay_target = target.clone();
        let actions = h_flex()
            .gap_1()
            .items_center()
            .child(
                Button::new("home-delay")
                    .xsmall()
                    .ghost()
                    .loading(self.busy(&format!("delay:{target}")))
                    .label(self.say("延迟测试", "Delay check"))
                    .disabled(!can_delay)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if delay_target.is_empty() || this.snap.verge.mode.eq_ignore_ascii_case("direct") {
                            return;
                        }
                        let group = this.active_proxy_group();
                        let url = this.group_test_url(&group);
                        this.request(format!("delay:{delay_target}"), Cmd::DelayOne { name: delay_target.clone(), url });
                        cx.notify();
                    })),
            )
            .child(
                Button::new("home-sort")
                    .xsmall()
                    .ghost()
                    .label(sort_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = match sort {
                            0 => "1",
                            1 => "2",
                            _ => "0",
                        };
                        this.set_mark("proxy-sort", next);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("home-proxies")
                    .xsmall()
                    .ghost()
                    .label(self.say("代 理", "Proxies"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Proxies;
                        cx.notify();
                    })),
            );
        let body = if show_picker {
            self.proxy_picker(cx).into_any_element()
        } else {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .py(px(18.))
                .child(div().text_sm().text_color(muted(cx)).child(self.say("暂无激活的代理节点", "No active proxy node")))
                .into_any_element()
        };
        self.slot(widgets::open_card_with_action(cx, self.say("当前节点", "Current Node"), actions, body, Some(HOME_PAIR_MIN)))
    }

    fn proxy_picker(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let mode = self.snap.verge.mode.to_lowercase();
        let direct = mode == "direct";
        let global = mode == "global";
        let mut groups = self.selector_groups();
        if global {
            if let Some(group) = self.snap.groups.iter().find(|group| group.name == "GLOBAL") {
                if !groups.iter().any(|item| item.name == "GLOBAL") {
                    groups.insert(0, group.clone());
                }
            }
        }
        let selected = if direct {
            "DIRECT".to_string()
        } else if global {
            groups.iter().find(|group| group.name == "GLOBAL").map(|group| group.name.clone()).unwrap_or_else(|| "GLOBAL".into())
        } else {
            self.preferred_group(&groups)
        };
        let group = groups.iter().find(|group| group.name == selected).cloned();
        let now = if direct {
            self.snap.groups.iter().flat_map(|group| group.nodes.iter()).find(|node| node.name == "DIRECT").map(|node| node.name.clone()).unwrap_or_default()
        } else {
            group.as_ref().map(|group| group.now.clone()).unwrap_or_default()
        };
        let node = if now.is_empty() {
            None
        } else {
            self.snap.groups.iter().flat_map(|group| group.nodes.iter()).find(|item| item.name == now).cloned()
        };
        let delay = self.delay_of(&now);
        let testing = self.testing(&now);
        let empty = self.say("暂无激活的代理节点", "No active proxy node").to_string();
        let name = if now.is_empty() { empty.clone() } else { now.clone() };
        let kind = node.as_ref().map(|item| item.kind.clone()).unwrap_or_default();
        let udp = node.as_ref().is_some_and(|item| item.udp);
        let group_options: Vec<HomeMenuOption> = groups.iter().map(|group| HomeMenuOption { name: group.name.clone(), delay: None, pinned: false }).collect();
        let node_options: Vec<HomeMenuOption> = if direct {
            Vec::new()
        } else {
            group.as_ref().map(|group| {
                self.sort_nodes(&group.nodes).into_iter().map(|item| {
                    let delay = self.delay_of(&item.name);
                    HomeMenuOption { name: item.name.clone(), delay, pinned: group.fixed == item.name && !group.fixed.is_empty() }
                }).collect()
            }).unwrap_or_default()
        };
        let group_current = selected.clone();
        let node_current = now.clone();
        let has_now = !now.is_empty();
        let group_value = if selected.is_empty() { empty.clone() } else { selected };
        let node_value = if has_now { now } else { empty };

        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(accent(cx).opacity(0.08))
                    .border_1()
                    .border_color(accent(cx).opacity(0.18))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(div().text_sm().font_semibold().text_ellipsis().text_color(ink(cx)).child(name))
                            .child(
                                h_flex()
                                    .gap_1()
                                    .flex_wrap()
                                    .when(!kind.is_empty(), |this| this.child(proto_tag(kind, cx)))
                                    .when(udp, |this| this.child(proto_tag("UDP".into(), cx)))
                                    .when(global, |this| this.child(proto_tag(self.say("全局模式", "Global Mode").to_string(), cx)))
                                    .when(direct, |this| this.child(proto_tag(self.say("直连模式", "Direct Mode").to_string(), cx))),
                            ),
                    )
                    .when(has_now && !direct, |this| {
                        this.child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(delay_color(delay).opacity(0.12))
                                .text_xs()
                                .font_semibold()
                                .text_color(delay_color(delay))
                                .when(testing, |this| this.child(widgets::spin()))
                                .child(self.delay_label(delay, testing)),
                        )
                    }),
            )
            .child(self.pick_field(self.say("代理组", "Group"), &group_value, "group", direct || global, group_options, &group_current, "", cx))
            .child(self.pick_field(self.say("节点", "Proxy"), &node_value, "node", direct, node_options, &node_current, &group_current, cx))
            .into_any_element()
    }

    fn pick_field(
        &mut self,
        label: &str,
        value: &str,
        menu: &str,
        disabled: bool,
        options: Vec<HomeMenuOption>,
        current: &str,
        group: &str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let open = !disabled && self.mark_text("home-menu") == menu;
        let menu_key = menu.to_string();
        let bounds_key = menu_key.clone();
        let width = cx
            .try_global::<HomePickState>()
            .and_then(|state| state.bounds.get(menu).copied())
            .map(|bounds| bounds.size.width)
            .filter(|width| *width > px(80.) && *width < px(640.))
            .unwrap_or(px(260.));
        let trigger = h_flex()
            .id(SharedString::from(format!("home-field-{menu}")))
            .relative()
            .w_full()
            .h(px(36.))
            .px(px(8.))
            .items_center()
            .gap_2()
            .rounded(px(8.))
            .border_1()
            .border_color(if open { accent(cx) } else { line(cx) })
            .bg(card_bg(cx))
            .when(!disabled, |this| this.cursor_pointer())
            .child(div().w(px(64.)).flex_shrink_0().text_xs().text_color(muted(cx)).child(label.to_string()))
            .child(div().flex_1().min_w(px(0.)).text_sm().text_ellipsis().child(value.to_string()))
            .child(div().text_color(muted(cx)).child(Icon::new(IconName::ChevronDown).xsmall()))
            .on_prepaint(move |bounds, _, cx| {
                cx.default_global::<HomePickState>().bounds.insert(bounds_key, bounds);
            })
            .when(!disabled, |this| {
                let menu_key = menu_key.clone();
                this.on_click(cx.listener(move |app, _, _, cx| {
                    let next = if app.mark_text("home-menu") == menu_key { "" } else { menu_key.as_str() };
                    app.set_mark("home-menu", next);
                    cx.notify();
                }))
            });
        let popup_id: &'static str = if menu == "group" { "home-pick-group" } else { "home-pick-node" };
        let mut popup = Popup::new(popup_id, trigger).relative().w_full().anchor(Anchor::TopLeft).offset(px(4.));
        if open {
            popup = popup.content(self.proxy_menu(menu, group, current, &options, width, cx));
        }
        popup.into_any_element()
    }

    fn proxy_menu(
        &mut self,
        menu: &str,
        group: &str,
        current: &str,
        options: &[HomeMenuOption],
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let menu_key = menu.to_string();
        let rows: Vec<gpui_kit::AnyElement> = options.iter().map(|option| {
            let picked = option.name == current;
            let choice = option.name.clone();
            let group_name = group.to_string();
            let kind = menu.to_string();
            let delay = option.delay;
            let pinned = option.pinned;
            let testing = self.testing(&option.name);
            h_flex()
                .w_full()
                .flex_shrink_0()
                .h(px(34.))
                .px(px(8.))
                .items_center()
                .gap_2()
                .rounded(px(6.))
                .cursor_pointer()
                .bg(if picked { accent(cx).opacity(0.16) } else { card_bg(cx) })
                .when(kind == "node" && self.busy(&format!("select:{group_name}:{choice}")), |this| this.child(widgets::spin()))
                .child(div().flex_1().min_w(px(0.)).text_sm().text_ellipsis().text_color(ink(cx)).child(option.name.clone()))
                .when(option.pinned, |row| row.child(div().text_xs().child("📌")))
                .when(kind == "node", |this| {
                    this.child(
                        h_flex()
                            .flex_shrink_0()
                            .gap_1()
                            .items_center()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(delay_color(delay).opacity(0.12))
                            .text_xs()
                            .font_semibold()
                            .text_color(delay_color(delay))
                            .when(testing, |this| this.child(widgets::spin()))
                            .child(self.delay_label(delay, testing)),
                    )
                })
                .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    if kind == "group" {
                        app.set_mark("home-group", choice.clone());
                    } else {
                        if pinned {
                            app.request(format!("select:{group_name}:{choice}"), Cmd::UnfixProxy { group: group_name.clone() });
                        } else {
                            app.request(format!("select:{group_name}:{choice}"), Cmd::SelectProxy { group: group_name.clone(), name: choice.clone() });
                        }
                    }
                    app.set_mark("home-menu", "");
                    cx.notify();
                }))
                .into_any_element()
        }).collect();
        let placeholder = self.say("暂无可选项", "Nothing to choose").to_string();
        let rows_h = options.len() as f32 * 34. + 10.;
        let menu_h = if options.is_empty() { 36. } else { rows_h.min(280.) };
        let list = v_flex()
            .w_full()
            .p(px(4.))
            .when(options.is_empty(), |this| {
                this.child(div().px(px(8.)).py(px(6.)).text_sm().text_color(muted(cx)).child(placeholder))
            })
            .children(rows);
        // Height cap stays on the shell. overflow_y_scrollbar copies max height
        // onto its wrapper and also leaves it on the content, so the list never
        // exceeds the viewport and there is nothing for the wheel to scroll.
        v_flex()
            .id(SharedString::from(format!("home-proxy-shell-{menu}")))
            .w(width)
            .h(px(menu_h))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(line(cx))
            .bg(card_bg(cx))
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(move |app, event: &gpui_kit::MouseDownEvent, _, cx| {
                let inside = cx
                    .try_global::<HomePickState>()
                    .and_then(|state| state.bounds.get(&menu_key).copied())
                    .is_some_and(|bounds| bounds.contains(&event.position));
                if inside || app.mark_text("home-menu") != menu_key {
                    return;
                }
                app.set_mark("home-menu", "");
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .id(SharedString::from(format!("home-proxy-menu-{menu}")))
                    .child(list),
            )
            .into_any_element()
    }

    fn network_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = if self.mark_text("net-tab") == "tun" { "tun" } else { "system" };
        let proxy_on = self.snap.verge.system_proxy;
        let service = self.snap.service_running;
        let tun_on = self.snap.core_ok && self.snap.verge.tun;
        let gear = self.mark_text("net-gear");
        let (status, tip) = if tab == "system" {
            if proxy_on {
                (
                    self.say("系统代理已启用，您的应用将通过代理访问网络", "System Proxy Enabled"),
                    self.say("修改操作系统的代理设置，如果开启失败，可手动修改操作系统的代理设置", "System Proxy Info"),
                )
            } else {
                (
                    self.say("系统代理已关闭，建议大多数用户打开此选项", "System Proxy Disabled"),
                    self.say("修改操作系统的代理设置，如果开启失败，可手动修改操作系统的代理设置", "System Proxy Info"),
                )
            }
        } else if !service {
            (
                self.say("TUN 模式需要服务模式，请先安装服务", "TUN Mode Service Required"),
                self.say("TUN 模式可以接管所有应用流量，适用于特殊不遵循系统代理设置的应用", "TUN Mode Intercept Info"),
            )
        } else if tun_on {
            (
                self.say("TUN 模式已启用，应用将通过虚拟网卡访问网络", "TUN Mode Enabled"),
                self.say("TUN 模式可以接管所有应用流量，适用于特殊不遵循系统代理设置的应用", "TUN Mode Intercept Info"),
            )
        } else {
            (
                self.say("TUN 模式已关闭，适用于特殊应用", "TUN Mode Disabled"),
                self.say("TUN 模式可以接管所有应用流量，适用于特殊不遵循系统代理设置的应用", "TUN Mode Intercept Info"),
            )
        };
        let warn = if tab == "tun" && !service {
            self.say("TUN 模式需要安装服务模式或管理员模式", "TUN requires Service Mode or Admin Mode")
        } else {
            ""
        };
        let row = if tab == "system" {
            self.net_controller("system", self.say("系统代理", "System Proxy"), warn, IconName::Monitor, proxy_on, gear == "system", cx)
        } else {
            self.net_controller("tun", self.say("虚拟网卡模式", "Tun Mode"), warn, IconName::EthernetPort, tun_on, gear == "tun", cx)
        };
        let body = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .child(self.net_tab("system", self.say("系统代理", "System Proxy"), IconName::Monitor, tab == "system", proxy_on, cx))
                    .child(self.net_tab("tun", self.say("虚拟网卡模式", "Tun Mode"), IconName::EthernetPort, tab == "tun", tun_on, cx)),
            )
            .child(
                v_flex()
                    .w_full()
                    .items_center()
                    .gap_1()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(accent(cx))
                    .bg(card_bg(cx))
                    .child(div().text_xs().text_center().text_color(muted(cx)).child(status.to_string()))
                    .child(div().text_xs().text_center().text_color(muted(cx)).child(tip.to_string())),
            )
            .child(row);
        self.equal_tile(cx, self.say("网络设置", "Network Settings"), body)
    }

    fn net_controller(
        &mut self,
        id: &str,
        title: &str,
        desc: &str,
        icon: IconName,
        on: bool,
        gear_open: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let id_owned = id.to_string();
        let gear_key = id.to_string();
        let service = self.snap.service_running;
        let installed = self.snap.service_installed;
        let uninstall_label = self.say("卸载服务", "Uninstall Service").to_string();

        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .px(px(10.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(if on { accent(cx).opacity(0.08) } else { if dark(cx) { rgb(0x232532).into() } else { rgb(0xF4F4F6).into() } })
            .border_1()
            .border_color(if on { accent(cx).opacity(0.24) } else { line(cx) })
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(30.))
                            .h(px(30.))
                            .rounded(px(15.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if on { accent(cx).opacity(0.16) } else { muted(cx).opacity(0.12) })
                            .text_color(if on { accent(cx) } else { muted(cx) })
                            .child(Icon::new(icon).small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(1.))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().text_sm().font_semibold().text_color(ink(cx)).child(title.to_string()))
                                    .when(on, |this| {
                                        this.child(
                                            div()
                                                .w(px(6.))
                                                .h(px(6.))
                                                .rounded(px(3.))
                                                .bg(rgb(0x34C759)),
                                        )
                                    }),
                            )
                            .when(!desc.is_empty(), |this| this.child(div().text_xs().text_color(muted(cx)).text_ellipsis().child(desc.to_string()))),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .w(px(26.))
                            .h(px(26.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(if gear_open { accent(cx) } else { muted(cx) })
                            .bg(if gear_open { accent(cx).opacity(0.12) } else { rgb(0x000000).opacity(0.0).into() })
                            .child(Icon::new(IconName::Settings).xsmall())
                            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                let next = if app.mark_text("net-gear") == gear_key { "" } else { gear_key.as_str() };
                                app.set_mark("net-gear", next);
                                cx.notify();
                            })),
                    )
                    .when(id_owned == "tun" && installed, |this| {
                        this.child(
                            Button::new("home-uninstall-service")
                                .xsmall()
                                .ghost()
                                .loading(self.busy("service"))
                                .label(uninstall_label.clone())
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.request("service", Cmd::UninstallService);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(if id_owned == "system" {
                        let busy = self.busy("sysproxy");
                        self.hold("sysproxy", Switch::new("home-sysproxy").checked(on).disabled(busy).on_change(cx.listener(|app, on, _, cx| {
                                app.request("sysproxy", Cmd::SetSystemProxy(*on));
                                cx.notify();
                            })))
                    } else {
                        let busy = self.busy("tun");
                        self.hold("tun", Switch::new("home-tun").checked(on).disabled(busy).on_change(cx.listener(move |app, on, _, cx| {
                                if *on && !service {
                                    app.toast(false, app.say("TUN 模式需要服务模式，请先安装服务", "TUN Mode Service Required"));
                                    cx.notify();
                                    return;
                                }
                                app.request("tun", Cmd::SetTun(*on));
                                cx.notify();
                            })))
                    }),
            )
            .into_any_element()
    }

    fn net_gear(&mut self, tab: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if tab == "system" {
            let verge = self.snap.verge.clone();
            v_flex()
                .gap_2()
                .child(div().text_xs().text_color(muted(cx)).child(self.say("代理主机", "Proxy Host")))
                .child(Input::new(&self.host_input).small())
                .child(widgets::setting_row(
                    self.say("使用 PAC 模式", "Use PAC Mode"),
                    self.hold("pac", Switch::new("home-pac").checked(verge.proxy_auto_config).disabled(self.busy("pac")).on_change(cx.listener(|app, on, _, cx| {
                        app.request("pac", Cmd::PatchVergeBool { key: "proxy_auto_config".into(), on: *on });
                        cx.notify();
                    }))),
                    cx,
                ))
                .child(widgets::setting_row(
                    self.say("系统代理守卫", "Proxy Guard"),
                    self.hold("proxy-guard", Switch::new("home-proxy-guard").checked(verge.enable_proxy_guard).disabled(self.busy("proxy-guard")).on_change(cx.listener(|app, on, _, cx| {
                        app.request("proxy-guard", Cmd::PatchVergeBool { key: "enable_proxy_guard".into(), on: *on });
                        cx.notify();
                    }))),
                    cx,
                ))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("代理守卫间隔", "Guard Duration")))
                .child(self.guard_choices(verge.proxy_guard_duration, cx))
                .child(widgets::setting_row(
                    self.say("始终使用默认绕过", "Always use Default Bypass"),
                    self.hold("default-bypass", Switch::new("home-default-bypass").checked(verge.use_default_bypass).disabled(self.busy("default-bypass")).on_change(cx.listener(|app, on, _, cx| {
                        app.request("default-bypass", Cmd::PatchVergeBool { key: "use_default_bypass".into(), on: *on });
                        cx.notify();
                    }))),
                    cx,
                ))
                .child(widgets::setting_row(
                    self.say("验证代理绕过格式", "Validate Proxy Bypass Format"),
                    self.hold("bypass-check", Switch::new("home-bypass-check").checked(verge.enable_bypass_check).disabled(self.busy("bypass-check")).on_change(cx.listener(|app, on, _, cx| {
                        app.request("bypass-check", Cmd::PatchVergeBool { key: "enable_bypass_check".into(), on: *on });
                        cx.notify();
                    }))),
                    cx,
                ))
                .when(!verge.use_default_bypass, |this| {
                    this.child(div().text_xs().text_color(muted(cx)).child(self.say("当前绕过：", "Bypass: ")))
                        .child(Input::new(&self.bypass_input).small())
                })
                .child(div().text_xs().text_color(muted(cx)).child(self.say("当前系统代理", "Current system proxy")))
                .child(kv(cx, self.say("开启状态：", "Enabled:"), if self.snap.os_proxy_on { self.say("已开启", "On").to_string() } else { self.say("已关闭", "Off").to_string() }))
                .child(kv(cx, self.say("服务地址：", "Server:"), if self.snap.os_proxy_server.is_empty() { "-".into() } else { self.snap.os_proxy_server.clone() }))
                .child(kv(cx, self.say("PAC 地址：", "PAC URL:"), if self.snap.os_proxy_pac.is_empty() { "-".into() } else { self.snap.os_proxy_pac.clone() }))
                .child(Button::new("edit-pac").xsmall().ghost().label(self.say("编辑 PAC", "Edit PAC")).on_click(cx.listener(|app, _, _, cx| {
                    app.viewer_title = app.say("PAC 脚本", "PAC script").to_string();
                    app.viewer_uid = Some("__pac__".into());
                    app.viewer_cache = crate::bridge::pac_source(&app.snap.verge.pac_file_content);
                    app.viewer_open = true;
                    app.viewer_body = None;
                    app.set_mark("profile-editor", "");
                    app.marks.remove("editor-ready");
                    cx.notify();
                })))
                .child(
                    h_flex().w_full().justify_end().child(
                        Button::new("save-proxy-gear")
                            .small()
                            .primary()
                            .loading(self.busy("proxy-host") || self.busy("bypass"))
                            .label(self.say("保存", "Save"))
                            .on_click(cx.listener(|app, _, _, cx| {
                                let host = app.host_input.read(cx).value().to_string();
                                app.request("proxy-host", Cmd::PatchVergeText { key: "proxy_host".into(), value: host });
                                if !app.snap.verge.use_default_bypass {
                                    let bypass = app.bypass_input.read(cx).value().to_string();
                                    app.request("bypass", Cmd::SetBypass(bypass));
                                }
                                app.set_mark("net-gear", "");
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element()
        } else {
            let running = self.snap.service_running;
            let tun = self.snap.verge.tun_detail.clone();
            v_flex()
                .gap_2()
                .child(div().text_sm().text_color(muted(cx)).child(if !running {
                    self.say("虚拟网卡需要先安装服务", "Install the service before using TUN")
                } else if self.snap.verge.tun {
                    self.say("虚拟网卡已开启", "TUN is on")
                } else {
                    self.say("虚拟网卡已关闭", "TUN is off")
                }))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("TUN 模式堆栈", "TUN stack")))
                .child(self.tun_choices(&tun.stack, cx))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("虚拟网卡名称", "Device name")))
                .child(Input::new(&self.tun_device).small())
                .child(widgets::setting_row(self.say("自动设置全局路由", "Auto route"), Switch::new("tun-route").checked(self.tun_flag("route", tun.auto_route)).on_change(cx.listener(|this, on, _, cx| {
                    this.set_mark("tun-route", if *on { "1" } else { "0" });
                    if !*on {
                        this.set_mark("tun-redirect", "0");
                    }
                    cx.notify();
                })), cx))
                .child(self.tun_redirect_row(&tun, cx))
                .child(widgets::setting_row(self.say("严格路由", "Strict route"), Switch::new("tun-strict").checked(self.tun_flag("strict", tun.strict_route)).on_change(cx.listener(|this, on, _, cx| {
                    this.set_mark("tun-strict", if *on { "1" } else { "0" });
                    cx.notify();
                })), cx))
                .child(widgets::setting_row(self.say("自动选择流量出口接口", "Auto detect interface"), Switch::new("tun-detect").checked(self.tun_flag("detect", tun.auto_detect)).on_change(cx.listener(|this, on, _, cx| {
                    this.set_mark("tun-detect", if *on { "1" } else { "0" });
                    cx.notify();
                })), cx))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("DNS 劫持", "DNS hijack")))
                .child(Input::new(&self.tun_dns).small())
                .child(div().text_xs().text_color(muted(cx)).child(self.say("最大传输单元", "MTU")))
                .child(self.tun_mtu(tun.mtu, cx))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("排除自定义网段", "Excluded routes")))
                .child(Input::new(&self.tun_exclude).small())
                .child(div().text_xs().text_color(muted(cx)).child(self.tun_exclude_hint(cx)))
                .child(h_flex().gap_2().justify_end().when(!running, |this| {
                    this.child(Button::new("home-install-service").small().primary().loading(self.busy("service")).label(self.say("安装服务", "Install Service")).on_click(cx.listener(|app, _, _, cx| {
                        app.request("service", Cmd::InstallService);
                        cx.notify();
                    })))
                }).child(Button::new("save-tun").small().primary().loading(self.busy("tun-save")).label(self.say("保存", "Save")).on_click(cx.listener(|app, _, window, cx| {
                    let auto_route = app.tun_flag("route", app.snap.verge.tun_detail.auto_route);
                    let exclude = app.tun_exclude.read(cx).value().trim().to_string();
                    if auto_route && !valid_cidrs(&exclude) {
                        app.toast(false, app.say("请输入有效的 CIDR 网段", "Enter valid CIDR ranges"));
                        cx.notify();
                        return;
                    }
                    let mtu_text = app.tun_mtu_input.read(cx).value().trim().to_string();
                    let mtu = if mtu_text.is_empty() {
                        app.snap.verge.tun_detail.mtu
                    } else {
                        match mtu_text.parse::<u64>() {
                            Ok(value) if (576..=65535).contains(&value) => value,
                            _ => {
                                app.toast(false, app.say("请输入有效的最大传输单元", "Enter a valid MTU"));
                                cx.notify();
                                return;
                            }
                        }
                    };
                    let detail = TunView {
                        stack: { let stack = app.mark_text("tun-stack"); if stack.is_empty() { app.snap.verge.tun_detail.stack.clone() } else { stack } },
                        device: app.tun_device.read(cx).value().trim().to_string(),
                        auto_route,
                        auto_redirect: cfg!(target_os = "linux") && auto_route && app.tun_flag("redirect", app.snap.verge.tun_detail.auto_redirect),
                        auto_detect: app.tun_flag("detect", app.snap.verge.tun_detail.auto_detect),
                        strict_route: app.tun_flag("strict", app.snap.verge.tun_detail.strict_route),
                        dns_hijack: app.tun_dns.read(cx).value().trim().to_string(),
                        route_exclude: exclude,
                        mtu,
                    };
                    let _ = window;
                    app.request("tun-save", Cmd::SaveTun(detail));
                    app.set_mark("net-gear", "");
                    cx.notify();
                }))))
                .into_any_element()
        }
    }

    fn tun_redirect_row(&mut self, tun: &TunView, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if !cfg!(target_os = "linux") {
            return div().into_any_element();
        }
        let enabled = self.tun_flag("route", tun.auto_route);
        v_flex()
            .gap_1()
            .child(widgets::setting_row(
                self.say("自动重定向", "Auto redirect"),
                Switch::new("tun-redirect")
                    .checked(enabled && self.tun_flag("redirect", tun.auto_redirect))
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, on, _, cx| {
                        if this.tun_flag("route", this.snap.verge.tun_detail.auto_route) {
                            this.set_mark("tun-redirect", if *on { "1" } else { "0" });
                        }
                        cx.notify();
                    })),
                cx,
            ))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say(
                "自动配置 nftables/iptables 的 TCP 重定向",
                "Configure nftables or iptables TCP redirect automatically",
            )))
            .into_any_element()
    }

    fn tun_exclude_hint(&self, cx: &mut Context<Self>) -> String {
        let exclude = self.tun_exclude.read(cx).value();
        let auto_route = self.tun_flag("route", self.snap.verge.tun_detail.auto_route);
        if auto_route && !valid_cidrs(&exclude) {
            self.say("请输入有效的 CIDR 网段", "Enter valid CIDR ranges").to_string()
        } else {
            self.say("仅支持 IPv4/IPv6 CIDR，例如 192.168.0.0/16 或 fd00::/8", "IPv4 or IPv6 CIDR, such as 192.168.0.0/16 or fd00::/8").to_string()
        }
    }

    fn tun_flag(&self, key: &str, fallback: bool) -> bool {
        match self.mark_text(&format!("tun-{key}")).as_str() {
            "1" => true,
            "0" => false,
            _ => fallback,
        }
    }

    fn tun_choices(&mut self, current: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let current = if self.mark_text("tun-stack").is_empty() { current.to_string() } else { self.mark_text("tun-stack") };
        let items = [("system", "System"), ("gvisor", "gVisor"), ("mixed", "Mixed"), ("mips", "Mips")];
        h_flex().gap_1().flex_wrap().children(items.into_iter().map(|(stack, label)| {
            let selected = current.eq_ignore_ascii_case(stack);
            let stack_owned = stack.to_string();
            let mut button = Button::new(SharedString::from(format!("tun-stack-{stack}"))).xsmall().label(label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.set_mark("tun-stack", stack_owned.clone());
                cx.notify();
            }))
        })).into_any_element()
    }

    fn tun_mtu(&mut self, current: u64, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let typed = self.tun_mtu_input.read(cx).value().trim().parse::<u64>().unwrap_or(current);
        h_flex().gap_1().flex_wrap().items_center()
            .child(div().w(px(120.)).child(Input::new(&self.tun_mtu_input).small()))
            .children([1500u64, 1400, 9000].into_iter().map(|mtu| {
                let selected = typed == mtu;
                let mut button = Button::new(SharedString::from(format!("tun-mtu-{mtu}"))).xsmall().label(mtu.to_string());
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, window, cx| {
                    set_home_input(&this.tun_mtu_input, &mtu.to_string(), window, cx);
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    fn guard_choices(&mut self, current: u64, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let items = [
            ("home-guard-30", self.say("30 秒", "30s").to_string(), 30i64),
            ("home-guard-60", self.say("60 秒", "60s").to_string(), 60),
            ("home-guard-300", self.say("5 分钟", "5 min").to_string(), 300),
        ];
        h_flex()
            .gap_1()
            .flex_wrap()
            .children(items.into_iter().map(|(id, label, value)| {
                let selected = current as i64 == value;
                let mut button = Button::new(id).xsmall().loading(self.busy(&format!("guard:{value}"))).label(label);
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.request(format!("guard:{value}"), Cmd::PatchVergeNumber { key: "proxy_guard_duration".into(), value });
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    pub(crate) fn net_settings_layer(&mut self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let gear = self.mark_text("net-gear");
        if gear != "system" && gear != "tun" {
            return None;
        }
        let title = if gear == "system" {
            self.say("系统代理设置", "System Proxy Setting").to_string()
        } else {
            self.say("虚拟网卡模式", "Tun Mode").to_string()
        };
        let body = self.net_gear(&gear, cx);
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x000000).opacity(0.45))
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.set_mark("net-gear", "");
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .w(px(440.))
                        .max_h(px(560.))
                        .bg(card_bg(cx))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(line(cx))
                        .shadow_lg()
                        .p(px(16.))
                        .gap_3()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .child(div().font_semibold().text_color(ink(cx)).child(title))
                                .child(
                                    Button::new("close-net-settings")
                                        .ghost()
                                        .small()
                                        .label(self.say("关闭", "Close"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_mark("net-gear", "");
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(div().w_full().max_h(px(460.)).overflow_y_scrollbar().id("net-settings-body").child(body)),
                )
                .into_any_element(),
        )
    }

    fn mode_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.snap.verge.mode.to_lowercase();
        let detail = if !self.snap.core_ok {
            self.say("内核通信错误，请重启电脑再试", "Core communication error, please restart your computer and try again")
        } else {
            match current.as_str() {
                "global" => self.say("所有流量均通过代理服务器，适用于需要全局科学上网的场景", "Forward all network requests through the selected proxy."),
                "direct" => self.say("所有流量不经过代理节点，但经过 Clash 内核转发连接目标服务器，适用于需要通过内核进行分流的特定场景", "Bypass the proxy and connect to the internet directly."),
                "rule" => self.say("基于预设规则智能判断流量走向，提供灵活的代理策略", "Automatically choose proxies according to the rule set."),
                _ => self.say("内核通信错误，请重启电脑再试", "Core communication error, please restart your computer and try again"),
            }
        };

        let body = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .p(px(3.))
                    .rounded(px(8.))
                    .bg(if dark(cx) { rgb(0x232532) } else { rgb(0xF2F2F5) })
                    .border_1()
                    .border_color(line(cx))
                    .gap_1()
                    .child(self.mode_pill("rule", self.say("规则", "Rule"), IconName::Route, current == "rule", cx))
                    .child(self.mode_pill("global", self.say("全局", "Global"), IconName::Globe, current == "global", cx))
                    .child(self.mode_pill("direct", self.say("直连", "Direct"), IconName::Unplug, current == "direct", cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(accent(cx).opacity(0.06))
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_xs()
                            .text_center()
                            .text_color(muted(cx))
                            .child(detail),
                    ),
            );

        self.equal_tile(cx, self.say("代理模式", "Proxy Mode"), body)
    }

    fn mode_pill(&mut self, mode: &str, label: &str, icon: IconName, selected: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let mode_name = mode.to_string();
        let fg = if selected { rgb(0xffffff).into() } else { ink(cx) };

        h_flex()
            .flex_1()
            .h(px(36.))
            .rounded(px(6.))
            .items_center()
            .justify_center()
            .gap_1()
            .cursor_pointer()
            .bg(if selected { accent(cx) } else { rgb(0x000000).opacity(0.0).into() })
            .text_color(fg)
            .when(self.busy(&format!("mode:{mode}")), |this| this.child(widgets::spin()))
            .when(!self.busy(&format!("mode:{mode}")), |this| this.child(Icon::new(icon).small()))
            .child(div().text_sm().font_semibold().child(label.to_string()))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                app.request(format!("mode:{mode_name}"), Cmd::SetMode(mode_name.clone()));
                cx.notify();
            }))
            .into_any_element()
    }

    fn profile_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.snap.profiles.iter().find(|item| item.current).cloned();
        if let Some(profile) = current {
            let uid = profile.uid.clone();
            let host = if profile.url.is_empty() {
                String::new()
            } else {
                let parsed = source_host(&profile.url);
                if parsed.is_empty() { "local".into() } else { parsed }
            };
            let home = profile.home.clone();
            let used = profile.upload.saturating_add(profile.download);
            let total = profile.total;
            let percent = if total == 0 { 0.0 } else { (used as f32 / total as f32 * 100.0).clamp(0.0, 100.0) };
            let updated = profile.updated;
            let expire = profile.expire;
            let action = Button::new("home-profiles")
                .xsmall()
                .ghost()
                .label(self.say("订 阅", "Profiles"))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.page = Page::Profiles;
                    cx.notify();
                }));
            let from_label = self.say("来自", "From").to_string();
            let update_label = self.say("更新时间", "Update Time").to_string();
            let usage_label = self.say("已使用 / 总量", "Used / Total").to_string();
            let expire_label = self.say("到期时间", "Expire Time").to_string();
            let body = v_flex()
                .gap_2()
                .when(!host.is_empty(), |this| {
                    let home = home.clone();
                    let linked = home.starts_with("http");
                    let host = host.clone();
                    this.child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .min_w(px(0.))
                            .when(linked, |row| row.cursor_pointer())
                            .child(div().text_xs().text_color(muted(cx)).child(format!("{from_label}:")))
                            .child(div().flex_1().min_w(px(0.)).text_xs().text_ellipsis().text_color(if linked { accent(cx) } else { ink(cx) }).child(host))
                            .when(linked, |row| row.on_mouse_down(MouseButton::Left, move |_, _, _| open_url(&home))),
                    )
                })
                .when(updated.is_some(), |this| {
                    let uid = uid.clone();
                    this.child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .text_xs()
                            .text_color(muted(cx))
                            .cursor_pointer()
                            .when(self.busy(&format!("profile:{uid}")), |this| this.child(widgets::spin()))
                            .child(format!("{update_label}: {}", stamp(updated)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                app.request(format!("profile:{uid}"), Cmd::UpdateProfile { uid: uid.clone(), via: "saved".into() });
                                cx.notify();
                            })),
                    )
                })
                .when(used > 0 || total > 0, |this| {
                    this.child(div().text_xs().text_color(muted(cx)).child(format!("{usage_label}: {} / {}", bytes(used), bytes(total))))
                })
                .when(total > 0, |this| {
                    let color: gpui_kit::Hsla = if percent >= 90.0 { rgb(0xFF453A).into() } else { accent(cx) };
                    this.child(div().text_xs().text_color(muted(cx)).child(format!("{percent:.0}%"))).child(Progress::new("home-usage").value(percent).color(color).h(px(8.)))
                })
                .when(expire > 0, |this| this.child(div().text_xs().text_color(muted(cx)).child(format!("{expire_label}: {}", day_text(expire)))));
            self.slot(widgets::fill_card_with_action(cx, profile.name.clone(), action, body, Some(HOME_PAIR_MIN))).into_any_element()
        } else {
            let body = v_flex()
                .gap_1()
                .items_center()
                .justify_center()
                .py(px(16.))
                .cursor_pointer()
                .rounded(px(8.))
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    app.page = Page::Profiles;
                    cx.notify();
                }))
                .child(div().text_sm().font_semibold().child(format!("{} {}", self.say("导入", "Import"), self.say("订阅", "Profiles"))))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("点击导入订阅", "Click to import subscription")));
            self.equal_tile(cx, self.say("订阅", "Profiles"), body).into_any_element()
        }
    }

    fn traffic_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let minutes = match self.mark_text("traffic-minutes").as_str() {
            "1" => 1usize,
            "5" => 5,
            _ => 10,
        };
        let history = self.graph_history();
        let samples = widgets::traffic_window(&history, minutes);
        let (up_n, up_u) = widgets::speed_parts(self.traffic_up);
        let (down_n, down_u) = widgets::speed_parts(self.traffic_down);
        let (up_total_n, up_total_u) = widgets::byte_parts(self.snap.upload_total);
        let (down_total_n, down_total_u) = widgets::byte_parts(self.snap.download_total);
        let (mem_n, mem_u) = if self.memory == 0 { ("—".into(), String::new()) } else { widgets::byte_parts(self.memory) };
        let range_label = if self.en() { format!("{minutes} Minutes") } else { format!("{minutes} 分钟") };
        let next_mark = match minutes {
            1 => "5",
            5 => "10",
            _ => "1",
        };
        let upload_name = self.say("上传", "Upload").to_string();
        let download_name = self.say("下载", "Download").to_string();
        let smooth = self.mark_text("traffic-style") != "line";
        let style_name = if smooth { self.say("平滑", "Smooth") } else { self.say("线性", "Linear") }.to_string();
        let body = v_flex()
            .gap_2()
            .when(self.snap.verge.traffic_graph, |this| {
                this.child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(130.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(line(cx))
                        .overflow_hidden()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                            let next = if app.mark_text("traffic-style") == "line" { "" } else { "line" };
                            app.set_mark("traffic-style", next);
                            cx.notify();
                        }))
                        .child(widgets::traffic_plot("home", &samples, 130.0, false, "", "", smooth))
                        .child(
                            div()
                                .absolute()
                                .top(px(6.))
                                .left(px(8.))
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .cursor_pointer()
                                .bg(rgb(0x000000).opacity(0.06))
                                .text_xs()
                                .font_semibold()
                                .text_color(muted(cx))
                                .child(range_label)
                                .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                    cx.stop_propagation();
                                    app.set_mark("traffic-minutes", next_mark);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(px(6.))
                                .right(px(8.))
                                .child(legend(rgb(0xFF9F0A), &upload_name, cx))
                                .child(legend(rgb(0x0A84FF), &download_name, cx)),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(6.))
                                .right(px(8.))
                                .text_xs()
                                .text_color(muted(cx))
                                .cursor_pointer()
                                .child(style_name)
                                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                                    cx.stop_propagation();
                                    let next = if app.mark_text("traffic-style") == "line" { "" } else { "line" };
                                    app.set_mark("traffic-style", next);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(stat(IconName::ArrowUp, self.say("上传速度", "Upload Speed"), up_n, up_u, rgb(0xFF9F0A), cx))
                    .child(stat(IconName::ArrowDown, self.say("下载速度", "Download Speed"), down_n, down_u, accent(cx), cx))
                    .child(stat(IconName::Link, self.say("活跃连接", "Active Connections"), self.snap.connections.len().to_string(), String::new(), rgb(0x34C759), cx))
                    .child(stat(IconName::CloudUpload, self.say("上传量", "Uploaded"), up_total_n, up_total_u, rgb(0xFF9F0A), cx))
                    .child(stat(IconName::CloudDownload, self.say("下载量", "Downloaded"), down_total_n, down_total_u, accent(cx), cx))
                    .when(self.snap.verge.enable_memory, |this| this.child(stat(IconName::MemoryStick, self.say("内核占用", "Core Usage"), mem_n, mem_u, rgb(0xFF453A), cx))),
            );
        div().w_full().child(card(cx, self.say("流量统计", "Traffic Stats"), body))
    }

    fn test_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let sites = self.website_tests();
        let editing = self.marked("test-edit");
        let action = h_flex().gap_1()
            .child(Button::new("home-test-edit").xsmall().ghost().label(if editing { self.say("完成", "Done") } else { self.say("编辑", "Edit") }).on_click(cx.listener(|this, _, _, cx| {
                this.toggle_mark("test-edit");
                cx.notify();
            })))
            .child(Button::new("home-test-all").xsmall().ghost().loading(self.busy_prefix("site:")).label(self.say("测试全部", "Test All")).on_click(cx.listener(|this, _, _, cx| {
                for site in this.website_tests() {
                    this.request(format!("site:{}", site.name), Cmd::TestSite { name: site.name, url: site.url });
                }
                cx.notify();
            })));
        let test_label = self.say("测试", "Test").to_string();
        let mut body = v_flex().w_full().min_h(px(0.)).gap_2().child(div().w_full().max_h(px(280.)).overflow_y_scrollbar().id("home-site-tests").child(div().w_full().flex().flex_row().flex_wrap().gap_2().children(sites.iter().map(|site| {
            let name = site.name.clone();
            let url = site.url.clone();
            let icon = site.icon.clone();
            let uid = site.uid.clone();
            let again_name = name.clone();
            let again_url = url.clone();
            let remove_uid = uid.clone();
            let edit_uid = uid.clone();
            let edit_name = name.clone();
            let edit_url = url.clone();
            let edit_icon = icon.clone();
            let result = self.sites.get(&name).cloned();
            let site_busy = self.busy(&format!("site:{name}"));
            let test_label = test_label.clone();
            v_flex()
                .w(px(92.))
                .max_w(px(92.))
                .min_w(px(0.))
                .min_h(px(74.))
                .overflow_hidden()
                .items_center()
                .justify_center()
                .gap_1()
                .px(px(4.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .children(test_icon_view(&icon, cx))
                .child(div().text_xs().font_semibold().text_ellipsis().child(name.clone()))
                .child(if site_busy {
                    widgets::spin()
                } else if let Some(text) = result {
                    div().text_xs().text_color(accent(cx)).cursor_pointer().child(text)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.request(format!("site:{again_name}"), Cmd::TestSite { name: again_name.clone(), url: again_url.clone() });
                            cx.notify();
                        })).into_any_element()
                } else {
                    Button::new(SharedString::from(format!("site-{name}"))).xsmall().ghost().label(test_label).on_click(cx.listener(move |this, _, _, cx| {
                        this.request(format!("site:{name}"), Cmd::TestSite { name: name.clone(), url: url.clone() });
                        cx.notify();
                    })).into_any_element()
                })
                .when(editing, |this| this.child(h_flex().gap_1()
                    .child(Button::new(SharedString::from(format!("site-edit-{edit_uid}"))).xsmall().ghost().label(self.say("编辑", "Edit")).on_click(cx.listener(move |this, _, window, cx| {
                        set_home_input(&this.test_name, &edit_name, window, cx);
                        set_home_input(&this.test_url, &edit_url, window, cx);
                        set_home_input(&this.test_icon, &edit_icon, window, cx);
                        this.set_mark("test-edit-uid", edit_uid.clone());
                        cx.notify();
                    })))
                    .child(Button::new(SharedString::from(format!("site-del-{remove_uid}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                        let mut tests = this.website_tests();
                        tests.retain(|item| item.uid != remove_uid);
                        if this.mark_text("test-edit-uid") == remove_uid {
                            this.set_mark("test-edit-uid", "");
                        }
                        this.request("tests", Cmd::SaveTests(tests));
                        cx.notify();
                    })))))
        }))));
        if editing {
            let saving = !self.mark_text("test-edit-uid").is_empty();
            body = body.child(div().text_xs().text_color(muted(cx)).child(self.say("名称", "Name")))
                .child(Input::new(&self.test_name).small())
                .child(div().text_xs().text_color(muted(cx)).child(self.say("图标", "Icon")))
                .child(Input::new(&self.test_icon).small())
                .child(div().text_xs().text_color(muted(cx)).child(self.say("测试地址", "URL")))
                .child(Input::new(&self.test_url).small())
                .child(Button::new("site-add").xsmall().primary().label(if saving { self.say("保存", "Save") } else { self.say("添加", "Add") }).on_click(cx.listener(|this, _, window, cx| {
                    let name = this.test_name.read(cx).value().trim().to_string();
                    let url = this.test_url.read(cx).value().trim().to_string();
                    let icon = this.test_icon.read(cx).value().trim().to_string();
                    if name.is_empty() {
                        this.toast(false, this.say("请输入名称", "Enter a name"));
                    } else if !(url.starts_with("http://") || url.starts_with("https://")) {
                        this.toast(false, this.say("请输入测试链接", "Enter a test URL"));
                    } else {
                        let editing_uid = this.mark_text("test-edit-uid");
                        let mut tests = this.website_tests();
                        if editing_uid.is_empty() {
                            let uid = format!("{name}-{}", SystemTime::now().duration_since(UNIX_EPOCH).map(|item| item.as_millis()).unwrap_or(0));
                            tests.push(TestSite { uid, name, url, icon });
                        } else if let Some(item) = tests.iter_mut().find(|item| item.uid == editing_uid) {
                            item.name = name;
                            item.url = url;
                            item.icon = icon;
                        } else {
                            let uid = editing_uid.clone();
                            tests.push(TestSite { uid, name, url, icon });
                        }
                        this.set_mark("test-edit-uid", "");
                        set_home_input(&this.test_name, "", window, cx);
                        set_home_input(&this.test_url, "", window, cx);
                        set_home_input(&this.test_icon, "", window, cx);
                        this.request("tests", Cmd::SaveTests(tests));
                    }
                    cx.notify();
                })));
        }
        self.slot(widgets::fill_card_with_action(cx, self.say("网站测试", "Website Tests"), action, body, None))
    }

    fn website_tests(&self) -> Vec<TestSite> {
        if self.snap.verge.test_list_set {
            self.snap.verge.test_list.clone()
        } else {
            ["Apple|https://www.apple.com", "GitHub|https://www.github.com", "Google|https://www.google.com", "YouTube|https://www.youtube.com"]
                .into_iter()
                .map(|item| {
                    let (name, url) = item.split_once('|').unwrap_or(("", ""));
                    TestSite { uid: name.into(), name: name.into(), url: url.into(), icon: String::new() }
                })
                .collect()
        }
    }

    fn ip_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.touch_ip();
        let info = self.ip.clone();
        let unknown = self.say("未知", "Unknown").to_string();
        let show = self.marked("ip-show");
        let text_of = |raw: &str, unknown: &str| {
            let trimmed = raw.trim();
            if trimmed.is_empty() { unknown.to_string() } else { trimmed.to_string() }
        };
        let ip_raw = info.as_ref().map(|item| item.ip.as_str()).unwrap_or("");
        let ip_text = if ip_raw.is_empty() {
            unknown.clone()
        } else if show {
            ip_raw.to_string()
        } else {
            "••••••••••".into()
        };
        let asn_raw = info.as_ref().map(|item| item.asn.trim().to_string()).unwrap_or_default();
        let asn = if asn_raw.is_empty() {
            "N/A".into()
        } else if asn_raw.to_ascii_uppercase().starts_with("AS") {
            asn_raw
        } else {
            format!("AS{asn_raw}")
        };
        let now = unix_now();
        let last = self.mark_text("ip-at").parse::<u64>().unwrap_or(0);
        let auto = self.marked("ip-auto");
        let auto_name = self.say("自动刷新", "Auto refresh");
        let auto_text = if !auto {
            auto_name.to_string()
        } else if last == 0 || now.saturating_sub(last) >= 300 {
            format!("{auto_name}...")
        } else {
            format!("{auto_name}: {}s", 300 - now.saturating_sub(last))
        };
        let country = info.as_ref().map(|item| text_of(&item.country, &unknown)).unwrap_or_else(|| unknown.clone());
        let action = Button::new("refresh-ip")
            .ghost()
            .xsmall()
            .loading(self.busy("ip"))
            .label(self.say("刷新", "Refresh"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_mark("ip-at", unix_now().to_string());
                this.request("ip", Cmd::RefreshIp);
                cx.notify();
            }));
        let body = v_flex()
            .gap_1()
            .child(div().text_sm().font_semibold().text_ellipsis().child(country))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(muted(cx)).child("IP:"))
                    .child(div().flex_1().min_w(px(0.)).text_xs().text_ellipsis().child(ip_text))
                    .child(
                        Button::new("ip-toggle")
                            .ghost()
                            .xsmall()
                            .label(if show { self.say("隐藏", "Hide") } else { self.say("显示", "Show") })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_mark("ip-show");
                                cx.notify();
                            })),
                    ),
            )
            .child(kv(cx, self.say("自治域", "ASN"), asn))
            .child(kv(cx, self.say("服务商", "ISP"), info.as_ref().map(|item| text_of(&item.isp, &unknown)).unwrap_or_else(|| unknown.clone())))
            .child(kv(cx, self.say("组织", "ORG"), info.as_ref().map(|item| text_of(&item.org, &unknown)).unwrap_or_else(|| unknown.clone())))
            .child(kv(cx, self.say("位置", "Location"), info.as_ref().map(|item| text_of(&item.city, &unknown)).unwrap_or_else(|| unknown.clone())))
            .child(kv(cx, self.say("时区", "Timezone"), info.as_ref().map(|item| text_of(&item.timezone, &unknown)).unwrap_or_else(|| unknown.clone())))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .pt(px(4.))
                    .child(div().text_xs().text_color(muted(cx)).child(auto_text))
                    .child(
                        Switch::new("ip-auto")
                            .checked(auto)
                            .label(auto_name)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.set_mark("ip-auto", if *on { "1" } else { "0" });
                                if *on {
                                    this.set_mark("ip-at", unix_now().to_string());
                                    this.request("ip", Cmd::RefreshIp);
                                }
                                cx.notify();
                            })),
                    ),
            );
        self.slot(widgets::fill_card_with_action(cx, self.say("IP 信息", "IP Information"), action, body, None))
    }

    fn clash_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let verge = self.snap.verge.clone();
        let host = if verge.proxy_host.trim().is_empty() { "127.0.0.1".to_string() } else { verge.proxy_host.clone() };
        let body = v_flex()
            .gap_1()
            .child(kv(cx, self.say("内核版本", "Core Version"), if verge.version.is_empty() { "-".into() } else { verge.version }))
            .child(kv(cx, self.say("系统代理地址", "System Proxy Address"), format!("{host}:{}", verge.mixed_port)))
            .child(kv(cx, self.say("混合代理端口", "Mixed Port"), verge.mixed_port.to_string()))
            .child(kv(cx, self.say("规则数量", "Rules Count"), self.snap.rules.len().to_string()))
            .child(kv(cx, self.say("运行时间", "Uptime"), uptime_text(self.booted)));
        self.tile(cx, self.say("Clash 信息", "Clash Info"), body)
    }

    fn system_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let launch = self.snap.verge.auto_launch;
        let mode = if !self.snap.core_ok {
            self.say("内核未运行", "Core Not Running")
        } else if self.snap.service_running && is_elevated() {
            self.say("管理员 + 服务模式", "Admin + Service")
        } else if self.snap.service_running {
            self.say("服务模式", "Service Mode")
        } else {
            self.say("用户模式", "User Mode")
        };
        let can_install = self.snap.core_ok && !self.snap.service_running;
        let launch_label = if launch { self.say("已启用", "Enabled") } else { self.say("未启用", "Disabled") };
        let mut launch_button = Button::new("home-autolaunch").xsmall().loading(self.busy("autolaunch")).label(launch_label);
        launch_button = if launch { launch_button.primary() } else { launch_button.ghost() };
        let launch_button = launch_button.on_click(cx.listener(move |app, _, _, cx| {
            app.request("autolaunch", Cmd::SetAutoLaunch(!launch));
            cx.notify();
        }));
        let action = Button::new("goto-settings")
            .ghost()
            .xsmall()
            .label(self.say("设置", "Settings"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.page = Page::Settings;
                cx.notify();
            }));
        let body = v_flex()
            .gap_2()
            .child(kv(cx, self.say("操作系统信息", "OS Info"), format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(muted(cx)).child(self.say("开机自启", "Auto Launch")))
                    .child(launch_button),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .when(can_install, |this| this.cursor_pointer())
                    .child(div().text_xs().text_color(muted(cx)).child(self.say("运行模式", "Running Mode")))
                    .child(div().text_xs().text_color(if can_install { accent(cx) } else { ink(cx) }).child(mode.to_string()))
                    .when(can_install, |this| {
                        this.on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                            app.request("service", Cmd::InstallService);
                            cx.notify();
                        }))
                    }),
            )
            .child(kv(cx, self.say("最后检查更新", "Last Check Update"), self.snap.last_check.clone()))
            .child(kv(cx, self.say("Verge 版本", "Verge Version"), "v2.5.9"))
            .when(self.snap.service_installed && !self.snap.core_ok, |this| {
                this.child(h_flex().gap_2().flex_wrap()
                    .child(Button::new("home-repair").xsmall().ghost().loading(self.busy("service")).label(self.say("修复服务", "Repair service")).on_click(cx.listener(|app, _, _, cx| {
                        app.request("service", Cmd::RepairService);
                        cx.notify();
                    })))
                    .child(Button::new("home-sidecar").xsmall().primary().loading(self.busy("service")).label(self.say("继续使用 Sidecar", "Continue with Sidecar")).on_click(cx.listener(|app, _, _, cx| {
                        app.request("service", Cmd::ContinueSidecar);
                        cx.notify();
                    }))))
            });
        self.slot(widgets::fill_card_with_action(cx, self.say("系统信息", "System Info"), action, body, None))
    }

    fn net_tab(&mut self, id: &str, label: &str, icon: IconName, active: bool, on: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let id_owned = id.to_string();
        h_flex()
            .flex_1()
            .h(px(36.))
            .relative()
            .rounded(px(8.))
            .items_center()
            .justify_center()
            .gap_1()
            .cursor_pointer()
            .bg(if active { accent(cx) } else { card_bg(cx) })
            .border_1()
            .border_color(if active { accent(cx) } else { line(cx) })
            .text_color(if active { rgb(0xffffff).into() } else { ink(cx) })
            .child(Icon::new(icon).small())
            .child(div().text_sm().font_semibold().child(label.to_string()))
            .when(on, |this| {
                this.child(div().absolute().top(px(6.)).right(px(6.)).w(px(6.)).h(px(6.)).rounded(px(3.)).bg(if active { rgb(0xffffff) } else { rgb(0x34C759) }))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                app.set_mark("net-tab", id_owned.clone());
                cx.notify();
            }))
            .into_any_element()
    }

    fn home_card_draft(&self) -> String {
        let cards = &self.snap.verge.home_cards;
        let bit = |on: bool| if on { "1" } else { "0" };
        format!(
            "profile:{}|proxy:{}|network:{}|mode:{}|traffic:{}|test:{}|ip:{}|clashinfo:{}|systeminfo:{}",
            bit(cards.profile), bit(cards.proxy), bit(cards.network), bit(cards.mode), bit(cards.traffic), bit(cards.test), bit(cards.ip), bit(cards.clashinfo), bit(cards.systeminfo),
        )
    }

    fn home_cards_dialog(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = draft_cards(&self.mark_text("home-draft"));
        let rows = cards.into_iter().map(|card| {
            let key = card.key;
            Checkbox::new(SharedString::from(format!("home-card-{key}")))
                .checked(card.on)
                .label(self.say(card.zh, card.en))
                .on_change(cx.listener(move |this, checked, _, cx| {
                    let mut next = draft_cards(&this.mark_text("home-draft"));
                    if let Some(item) = next.iter_mut().find(|item| item.key == key) {
                        item.on = *checked;
                    }
                    this.set_mark("home-draft", encode_draft(&next));
                    cx.notify();
                }))
                .into_any_element()
        });
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x000000).opacity(0.45))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.set_mark("home-draft", "");
                cx.notify();
            }))
            .child(
                v_flex()
                    .w(px(360.))
                    .max_h(px(560.))
                    .bg(card_bg(cx))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(line(cx))
                    .shadow_lg()
                    .p(px(16.))
                    .gap_2()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(div().font_semibold().text_color(ink(cx)).child(self.say("首页设置", "Home Settings")))
                    .child(div().w_full().max_h(px(420.)).overflow_y_scrollbar().id("home-card-draft").children(rows))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("home-draft-cancel").ghost().small().label(self.say("取消", "Cancel")).on_click(cx.listener(|this, _, _, cx| {
                                    this.set_mark("home-draft", "");
                                    cx.notify();
                                })),
                            )
                            .child(
                                Button::new("home-draft-save").primary().small().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                                    let draft = draft_cards(&this.mark_text("home-draft"));
                                    let now = this.snap.verge.home_cards.clone();
                                    for card in draft {
                                        let current = match card.key {
                                            "profile" => now.profile,
                                            "proxy" => now.proxy,
                                            "network" => now.network,
                                            "mode" => now.mode,
                                            "traffic" => now.traffic,
                                            "test" => now.test,
                                            "ip" => now.ip,
                                            "clashinfo" => now.clashinfo,
                                            "systeminfo" => now.systeminfo,
                                            _ => continue,
                                        };
                                        if current != card.on {
                                            this.send(Cmd::SetHomeCard { key: card.key.to_string(), on: card.on });
                                        }
                                    }
                                    this.set_mark("home-draft", "");
                                    cx.notify();
                                })),
                            ),
                    ),
            )
    }

    fn selector_groups(&self) -> Vec<ProxyGroup> {
        self.snap.groups.iter().filter(|group| matches!(group.kind.as_str(), "Selector" | "URLTest")).cloned().collect()
    }

    fn preferred_group(&self, groups: &[ProxyGroup]) -> String {
        let saved = self.mark_text("home-group");
        if groups.iter().any(|group| group.name == saved) {
            return saved;
        }
        const KEYS: [&str; 5] = ["auto", "select", "proxy", "节点选择", "自动选择"];
        if let Some(group) = groups.iter().find(|group| {
            let name = group.name.to_lowercase();
            KEYS.iter().any(|key| name.contains(&key.to_lowercase()))
        }) {
            return group.name.clone();
        }
        groups.first().map(|group| group.name.clone()).unwrap_or_default()
    }

    pub(crate) fn active_proxy_group(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("direct") {
            return String::new();
        }
        if self.snap.verge.mode.eq_ignore_ascii_case("global") {
            return self.snap.groups.iter().find(|group| group.name == "GLOBAL").map(|group| group.name.clone()).unwrap_or_else(|| "GLOBAL".into());
        }
        self.preferred_group(&self.selector_groups())
    }

    pub(crate) fn group_test_url(&self, group: &str) -> String {
        self.snap.profiles.iter().find(|item| item.current).and_then(|item| item.latency_urls.get(group).cloned()).filter(|url| !url.trim().is_empty()).unwrap_or_else(|| self.snap.verge.latency_url.clone())
    }

    pub(crate) fn current_node_name(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("direct") {
            return String::new();
        }
        let selected = if self.snap.verge.mode.eq_ignore_ascii_case("global") {
            self.snap.groups.iter().find(|group| group.name == "GLOBAL").map(|group| group.name.clone()).unwrap_or_else(|| "GLOBAL".into())
        } else {
            self.preferred_group(&self.selector_groups())
        };
        self.snap.groups.iter().find(|group| group.name == selected).map(|group| group.now.clone()).unwrap_or_default()
    }

    fn sort_nodes(&self, nodes: &[ProxyNode]) -> Vec<ProxyNode> {
        let mut nodes = nodes.to_vec();
        match self.mark_text("proxy-sort").as_str() {
            "2" => nodes.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase())),
            "1" => nodes.sort_by(|left, right| {
                let rank = |name: &str| self.delay_of(name).filter(|value| *value > 0).unwrap_or(i64::MAX);
                rank(&left.name).cmp(&rank(&right.name)).then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            }),
            _ => {}
        }
        nodes
    }

    fn delay_label(&self, ms: Option<i64>, testing: bool) -> String {
        if testing {
            return self.say("测试中", "Testing").to_string();
        }
        match ms {
            Some(value) if value > 0 => format!("{value} ms"),
            Some(_) => self.say("超时", "Timeout").to_string(),
            None => self.say("未测试", "Not tested").to_string(),
        }
    }

    fn touch_ip(&mut self) {
        if !self.marked("ip-auto") {
            return;
        }
        let now = unix_now();
        let last = self.mark_text("ip-at").parse::<u64>().unwrap_or(0);
        if now.saturating_sub(last) >= 300 {
            self.set_mark("ip-at", now.to_string());
            self.request("ip", Cmd::RefreshIp);
        }
    }
}


#[derive(Clone, Debug)]
struct HomeMenuOption {
    name: String,
    delay: Option<i64>,
    pinned: bool,
}

#[derive(Default)]
struct HomePickState {
    bounds: HashMap<String, Bounds<Pixels>>,
}

impl Global for HomePickState {}

struct DraftCard {
    key: &'static str,
    zh: &'static str,
    en: &'static str,
    on: bool,
}

fn draft_cards(raw: &str) -> Vec<DraftCard> {
    const SPEC: &[(&str, &str, &str)] = &[
        ("profile", "订阅卡", "Profile Card"),
        ("proxy", "当前代理卡", "Current Proxy Card"),
        ("network", "网络设置卡", "Network Settings Card"),
        ("mode", "代理模式卡", "Proxy Mode Card"),
        ("traffic", "流量统计卡", "Traffic Stats Card"),
        ("test", "网站测试卡", "Website Tests Card"),
        ("ip", "IP 信息卡", "IP Information Card"),
        ("clashinfo", "Clash 信息卡", "Clash Info Cards"),
        ("systeminfo", "系统信息卡", "System Info Cards"),
    ];
    SPEC.iter().map(|(key, zh, en)| DraftCard {
        key,
        zh,
        en,
        on: raw.split('|').any(|part| part == format!("{key}:1")),
    }).collect()
}

fn encode_draft(cards: &[DraftCard]) -> String {
    cards.iter().map(|card| format!("{}:{}", card.key, if card.on { "1" } else { "0" })).collect::<Vec<_>>().join("|")
}

fn day_text(value: u64) -> String {
    let text = stamp(Some(value as i64));
    if text.len() >= 10 && text.as_bytes().get(4) == Some(&b'-') { text[..10].to_string() } else { text }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn source_host(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let rest = trimmed.split("://").nth(1).unwrap_or(trimmed);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

fn proto_tag(text: String, cx: &mut Context<VergeApp>) -> impl IntoElement {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(line(cx))
        .text_xs()
        .text_color(muted(cx))
        .child(text)
}

fn legend(color: impl Into<gpui_kit::Hsla>, name: &str, cx: &mut Context<VergeApp>) -> impl IntoElement {
    let color = color.into();
    h_flex()
        .items_center()
        .gap_1()
        .child(div().w(px(8.)).h(px(8.)).rounded(px(2.)).bg(color))
        .child(div().text_xs().text_color(muted(cx)).child(name.to_string()))
}

fn stat(icon: IconName, name: &str, number: String, unit: String, color: impl Into<gpui_kit::Hsla>, cx: &mut Context<VergeApp>) -> impl IntoElement {
    let color = color.into();
    h_flex()
        .flex_1()
        .min_w(px(140.))
        .items_center()
        .gap_2()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(color.opacity(0.08))
        .border_1()
        .border_color(color.opacity(0.18))
        .child(
            div()
                .w(px(26.))
                .h(px(26.))
                .rounded(px(13.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(color.opacity(0.12))
                .text_color(color)
                .child(Icon::new(icon).small()),
        )
        .child(
            v_flex()
                .min_w(px(0.))
                .gap(px(1.))
                .child(div().text_xs().text_color(muted(cx)).text_ellipsis().child(name.to_string()))
                .child(
                    h_flex()
                        .items_end()
                        .gap_1()
                        .child(div().text_sm().font_semibold().text_color(ink(cx)).child(number))
                        .child(div().text_xs().text_color(muted(cx)).child(unit)),
                ),
        )
}

fn uptime_text(start: SystemTime) -> String {
    let secs = start.elapsed().map(|item| item.as_secs()).unwrap_or(0);
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn IsUserAnAdmin() -> i32;
        }
        unsafe { IsUserAnAdmin() != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn set_home_input(input: &gpui_kit::Entity<gpui_kit::component::input::InputState>, value: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    input.update(cx, |state, cx| state.set_value(value.to_string(), window, cx));
}


fn valid_cidrs(text: &str) -> bool {
    text.split([',', '\n', ';']).map(str::trim).filter(|item| !item.is_empty()).all(valid_cidr)
}

fn valid_cidr(text: &str) -> bool {
    let Some((addr, prefix)) = text.rsplit_once('/') else { return false };
    let Ok(prefix) = prefix.parse::<u8>() else { return false };
    if addr.contains(':') {
        prefix <= 128 && valid_ipv6(addr)
    } else {
        prefix <= 32 && valid_ipv4(addr)
    }
}

fn valid_ipv4(text: &str) -> bool {
    let parts: Vec<_> = text.split('.').collect();
    parts.len() == 4 && parts.iter().all(|part| part.parse::<u8>().is_ok() && !(part.len() > 1 && part.starts_with('0')))
}

fn valid_ipv6(text: &str) -> bool {
    if text.matches("::").count() > 1 {
        return false;
    }
    let (left, right) = text.split_once("::").unwrap_or((text, ""));
    fn groups(side: &str) -> Vec<&str> {
        side.split(':').filter(|item| !item.is_empty()).collect()
    }
    let left = groups(left);
    let right = groups(right);
    let count = left.len() + right.len();
    if text.contains("::") {
        if count >= 8 { return false; }
    } else if count != 8 {
        return false;
    }
    left.into_iter().chain(right).all(|group| (1..=4).contains(&group.len()) && group.chars().all(|ch| ch.is_ascii_hexdigit()))
}

fn test_icon_view(icon: &str, _cx: &mut Context<VergeApp>) -> Option<gpui_kit::AnyElement> {
    let icon = icon.trim();
    if icon.is_empty() {
        return None;
    }
    let asset = if icon.to_ascii_lowercase().starts_with("<svg") {
        crate::bridge::store_inline_svg(icon)
    } else {
        crate::bridge::cached_icon_asset(icon)
    };
    if let Some(asset) = asset {
        let picture = if asset.ends_with(".svg") {
            gpui_kit::svg().path(asset).w(px(20.)).h(px(20.)).into_any_element()
        } else {
            gpui_kit::img(asset).w(px(20.)).h(px(20.)).into_any_element()
        };
        return Some(div().w(px(20.)).h(px(20.)).overflow_hidden().flex_shrink_0().child(picture).into_any_element());
    }
    if icon.starts_with("http://") || icon.starts_with("https://") || icon.starts_with("<") {
        return None;
    }
    if icon.chars().count() > 4 {
        return None;
    }
    Some(div().text_sm().child(icon.to_string()).into_any_element())
}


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
use gpui_kit::{div, px, relative, rgb, Bounds, Context, Global, InteractiveElement as _, IntoElement, MouseButton, ParentElement, Pixels, SharedString, Window};

use crate::app::VergeApp;
use crate::bridge::open_url;
use crate::model::*;
use crate::widgets::{self, accent, bytes, card, card_bg, dark, delay_color, ink, kv, line, muted, page_frame, stamp};

const HOME_PAIR_MIN: f32 = 236.;

impl VergeApp {
    pub(crate) fn home_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        cx.default_global::<HomePickState>().menu = None;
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
                    .label(self.say("延迟测试", "Delay check"))
                    .disabled(!can_delay)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if delay_target.is_empty() || this.snap.verge.mode.eq_ignore_ascii_case("direct") {
                            return;
                        }
                        this.testing.insert(delay_target.clone(), true);
                        this.send(Cmd::DelayOne { name: delay_target.clone() });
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
        self.slot(widgets::fill_card_with_action(cx, self.say("当前节点", "Current Node"), actions, body, Some(HOME_PAIR_MIN)))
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
        let open = self.mark_text("home-menu");
        let empty = self.say("暂无激活的代理节点", "No active proxy node").to_string();
        let name = if now.is_empty() { empty.clone() } else { now.clone() };
        let kind = node.as_ref().map(|item| item.kind.clone()).unwrap_or_default();
        let udp = node.as_ref().is_some_and(|item| item.udp);
        let group_names: Vec<String> = groups.iter().map(|group| group.name.clone()).collect();
        let node_options = if direct {
            Vec::new()
        } else {
            group.as_ref().map(|group| {
                self.sort_nodes(&group.nodes).into_iter().map(|item| {
                    let delay = self.delay_of(&item.name);
                    HomeMenuOption { name: item.name, delay }
                }).collect()
            }).unwrap_or_default()
        };
        cx.default_global::<HomePickState>().menu = if !direct && !global && open == "group" {
            Some(HomeMenu { kind: "group".into(), group: String::new(), current: selected.clone(), options: group_names.into_iter().map(|name| HomeMenuOption { name, delay: None }).collect() })
        } else if !direct && open == "node" {
            Some(HomeMenu { kind: "node".into(), group: selected.clone(), current: now.clone(), options: node_options })
        } else {
            None
        };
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
                            div()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(delay_color(delay).opacity(0.12))
                                .text_xs()
                                .font_semibold()
                                .text_color(delay_color(delay))
                                .child(self.delay_label(delay, testing)),
                        )
                    }),
            )
            .child(self.pick_field(self.say("代理组", "Group"), &group_value, "group", direct || global, cx))
            .child(self.pick_field(self.say("节点", "Proxy"), &node_value, "node", direct, cx))
            .into_any_element()
    }

    fn pick_field(&mut self, label: &str, value: &str, menu: &str, disabled: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let open = self.mark_text("home-menu") == menu;
        let menu_key = menu.to_string();
        let bounds_key = menu_key.clone();
        h_flex()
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
                this.on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    let next = if app.mark_text("home-menu") == menu_key { "" } else { menu_key.as_str() };
                    app.set_mark("home-menu", next);
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    fn network_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = if self.mark_text("net-tab") == "tun" { "tun" } else { "system" };
        let proxy_on = self.snap.verge.system_proxy;
        let service = self.snap.service_running;
        let tun_on = self.snap.verge.tun && service;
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
        } else if self.snap.verge.tun {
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
                                .label(uninstall_label.clone())
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.send(Cmd::UninstallService);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(if id_owned == "system" {
                        Switch::new("home-sysproxy")
                            .checked(on)
                            .on_change(cx.listener(|app, on, _, cx| {
                                if *on && !app.snap.core_ok {
                                    app.toast(false, app.say(
                                        "无法开启系统代理：内核尚未运行。请先启动内核（或安装/修复 Clash Verge 服务）后重试。",
                                        "The system proxy could not be enabled because the core is not running. Start the core (or install/repair the Clash Verge service) and try again.",
                                    ));
                                    cx.notify();
                                    return;
                                }
                                app.send(Cmd::SetSystemProxy(*on));
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        Switch::new("home-tun")
                            .checked(on)
                            .on_change(cx.listener(move |app, on, _, cx| {
                                if *on && !service {
                                    app.toast(false, app.say("TUN 模式需要服务模式，请先安装服务", "TUN Mode Service Required"));
                                    cx.notify();
                                    return;
                                }
                                app.send(Cmd::SetTun(*on));
                                cx.notify();
                            }))
                            .into_any_element()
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
                    Switch::new("home-pac").checked(verge.proxy_auto_config).on_change(cx.listener(|app, on, _, cx| {
                        app.send(Cmd::PatchVergeBool { key: "proxy_auto_config".into(), on: *on });
                        cx.notify();
                    })),
                    cx,
                ))
                .child(widgets::setting_row(
                    self.say("系统代理守卫", "Proxy Guard"),
                    Switch::new("home-proxy-guard").checked(verge.enable_proxy_guard).on_change(cx.listener(|app, on, _, cx| {
                        app.send(Cmd::PatchVergeBool { key: "enable_proxy_guard".into(), on: *on });
                        cx.notify();
                    })),
                    cx,
                ))
                .child(div().text_xs().text_color(muted(cx)).child(self.say("代理守卫间隔", "Guard Duration")))
                .child(self.guard_choices(verge.proxy_guard_duration, cx))
                .child(widgets::setting_row(
                    self.say("始终使用默认绕过", "Always use Default Bypass"),
                    Switch::new("home-default-bypass").checked(verge.use_default_bypass).on_change(cx.listener(|app, on, _, cx| {
                        app.send(Cmd::PatchVergeBool { key: "use_default_bypass".into(), on: *on });
                        cx.notify();
                    })),
                    cx,
                ))
                .child(widgets::setting_row(
                    self.say("验证代理绕过格式", "Validate Proxy Bypass Format"),
                    Switch::new("home-bypass-check").checked(verge.enable_bypass_check).on_change(cx.listener(|app, on, _, cx| {
                        app.send(Cmd::PatchVergeBool { key: "enable_bypass_check".into(), on: *on });
                        cx.notify();
                    })),
                    cx,
                ))
                .when(!verge.use_default_bypass, |this| {
                    this.child(div().text_xs().text_color(muted(cx)).child(self.say("当前绕过：", "Bypass: ")))
                        .child(Input::new(&self.bypass_input).small())
                })
                .child(
                    h_flex().w_full().justify_end().child(
                        Button::new("save-proxy-gear")
                            .small()
                            .primary()
                            .label(self.say("保存", "Save"))
                            .on_click(cx.listener(|app, _, _, cx| {
                                let host = app.host_input.read(cx).value().to_string();
                                app.send(Cmd::PatchVergeText { key: "proxy_host".into(), value: host });
                                if !app.snap.verge.use_default_bypass {
                                    let bypass = app.bypass_input.read(cx).value().to_string();
                                    app.send(Cmd::SetBypass(bypass));
                                }
                                app.set_mark("net-gear", "");
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element()
        } else {
            let running = self.snap.service_running;
            v_flex()
                .gap_2()
                .child(div().text_sm().text_color(muted(cx)).child(if !running {
                    self.say("TUN 模式需要服务模式，请先安装服务", "TUN Mode Service Required")
                } else if self.snap.verge.tun {
                    self.say("TUN 模式已启用，应用将通过虚拟网卡访问网络", "TUN Mode Enabled")
                } else {
                    self.say("TUN 模式已关闭，适用于特殊应用", "TUN Mode Disabled")
                }))
                .child(
                    h_flex().gap_2().justify_end().when(!running, |this| {
                        this.child(
                            Button::new("home-install-service")
                                .small()
                                .primary()
                                .label(self.say("安装服务", "Install Service"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.send(Cmd::InstallService);
                                    cx.notify();
                                })),
                        )
                    }).child(
                        Button::new("home-net-settings")
                            .small()
                            .ghost()
                            .label(self.say("设置", "Settings"))
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.page = Page::Settings;
                                app.set_mark("net-gear", "");
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element()
        }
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
                let mut button = Button::new(id).xsmall().label(label);
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.send(Cmd::PatchVergeNumber { key: "proxy_guard_duration".into(), value });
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
            .child(Icon::new(icon).small())
            .child(div().text_sm().font_semibold().child(label.to_string()))
            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                app.send(Cmd::SetMode(mode_name.clone()));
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
                        div()
                            .text_xs()
                            .text_color(muted(cx))
                            .cursor_pointer()
                            .child(format!("{update_label}: {}", stamp(updated)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                                app.send(Cmd::UpdateProfile(uid.clone()));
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
        let history: Vec<(u64, u64)> = self.history.iter().copied().collect();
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
        let style_name = self.say("线性", "Linear").to_string();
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
                        .child(widgets::traffic_plot("home", &samples, 130.0, false, "", ""))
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
                                .child(style_name),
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
        let sites = [
            ("Apple", "https://www.apple.com"),
            ("GitHub", "https://www.github.com"),
            ("Google", "https://www.google.com"),
            ("YouTube", "https://www.youtube.com"),
        ];
        let action = Button::new("home-test-all")
            .xsmall()
            .ghost()
            .label(self.say("测试全部", "Test All"))
            .on_click(cx.listener(|this, _, _, cx| {
                for (name, url) in [
                    ("Apple", "https://www.apple.com"),
                    ("GitHub", "https://www.github.com"),
                    ("Google", "https://www.google.com"),
                    ("YouTube", "https://www.youtube.com"),
                ] {
                    this.send(Cmd::TestSite { name: name.into(), url: url.into() });
                }
                cx.notify();
            }));
        let test_label = self.say("测试", "Test").to_string();
        let body = div().w_full().flex().flex_row().flex_wrap().gap_2().children(sites.into_iter().map(|(name, url)| {
            let name_owned = name.to_string();
            let url_owned = url.to_string();
            let again_name = name_owned.clone();
            let again_url = url_owned.clone();
            let result = self.sites.get(name).cloned();
            let test_label = test_label.clone();
            v_flex()
                .w(px(92.))
                .min_h(px(74.))
                .items_center()
                .justify_center()
                .gap_1()
                .px(px(4.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(card_bg(cx))
                .border_1()
                .border_color(line(cx))
                .child(div().text_xs().font_semibold().text_ellipsis().child(name_owned.clone()))
                .child(if let Some(text) = result {
                    div()
                        .text_xs()
                        .text_color(accent(cx))
                        .cursor_pointer()
                        .child(text)
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.send(Cmd::TestSite { name: again_name.clone(), url: again_url.clone() });
                            cx.notify();
                        }))
                        .into_any_element()
                } else {
                    Button::new(SharedString::from(format!("site-{name}")))
                        .xsmall()
                        .ghost()
                        .label(test_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.send(Cmd::TestSite { name: name_owned.clone(), url: url_owned.clone() });
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .into_any_element()
        }));
        self.slot(widgets::fill_card_with_action(cx, self.say("网站测试", "Website Tests"), action, body, None))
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
            .label(self.say("刷新", "Refresh"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_mark("ip-at", unix_now().to_string());
                this.send(Cmd::RefreshIp);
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
                                    this.send(Cmd::RefreshIp);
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
            .child(kv(cx, self.say("规则数量", "Rules Count"), self.snap.rules.len().to_string()));
        self.tile(cx, self.say("Clash 信息", "Clash Info"), body)
    }

    fn system_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let launch = self.snap.verge.auto_launch;
        let mode = if !self.snap.core_ok {
            self.say("内核未运行", "Core Not Running")
        } else if self.snap.service_running {
            self.say("服务模式", "Service Mode")
        } else {
            self.say("用户模式", "User Mode")
        };
        let can_install = self.snap.core_ok && !self.snap.service_running;
        let launch_label = if launch { self.say("已启用", "Enabled") } else { self.say("未启用", "Disabled") };
        let mut launch_button = Button::new("home-autolaunch").xsmall().label(launch_label);
        launch_button = if launch { launch_button.primary() } else { launch_button.ghost() };
        let launch_button = launch_button.on_click(cx.listener(move |app, _, _, cx| {
            app.send(Cmd::SetAutoLaunch(!launch));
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
                            app.send(Cmd::InstallService);
                            cx.notify();
                        }))
                    }),
            )
            .child(kv(cx, self.say("Verge 版本", "Verge Version"), "v2.5.9"));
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

    fn current_node_name(&self) -> String {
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
            self.send(Cmd::RefreshIp);
        }
    }

pub(crate) fn home_menu_layer(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.page != crate::model::Page::Home {
            return None;
        }
        let (menu, bounds) = {
            let state = cx.try_global::<HomePickState>()?;
            let menu = state.menu.clone()?;
            let bounds = *state.bounds.get(&menu.kind)?;
            (menu, bounds)
        };
        let row_count = menu.options.len().max(1) as f32;
        let wanted = px((row_count * 34. + 8.).clamp(40., 360.));
        let space_below = window.viewport_size().height - (bounds.origin.y + bounds.size.height + px(12.));
        let open_up = space_below < wanted && bounds.origin.y > space_below;
        let height = if open_up {
            if bounds.origin.y - px(12.) < wanted { bounds.origin.y - px(12.) } else { wanted }
        } else if space_below < wanted {
            if space_below < px(40.) { px(40.) } else { space_below }
        } else {
            wanted
        };
        let top = if open_up { bounds.origin.y - height - px(4.) } else { bounds.origin.y + bounds.size.height + px(4.) };
        let rows = menu.options.iter().map(|option| {
            let picked = option.name == menu.current;
            let choice = option.name.clone();
            let group_name = menu.group.clone();
            let kind = menu.kind.clone();
            let delay = option.delay;
            let testing = self.testing(&option.name);
            h_flex()
                .w_full()
                .h(px(34.))
                .px(px(8.))
                .items_center()
                .gap_2()
                .rounded(px(6.))
                .cursor_pointer()
                .bg(if picked { accent(cx).opacity(0.16) } else { card_bg(cx) })
                .child(div().flex_1().min_w(px(0.)).text_sm().text_ellipsis().text_color(ink(cx)).child(option.name.clone()))
                .when(kind == "node", |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(delay_color(delay).opacity(0.12))
                            .text_xs()
                            .font_semibold()
                            .text_color(delay_color(delay))
                            .child(self.delay_label(delay, testing)),
                    )
                })
                .on_mouse_down(MouseButton::Left, cx.listener(move |app, _, _, cx| {
                    cx.stop_propagation();
                    if kind == "group" {
                        app.set_mark("home-group", choice.clone());
                    } else {
                        app.send(Cmd::SelectProxy { group: group_name.clone(), name: choice.clone() });
                    }
                    app.set_mark("home-menu", "");
                    cx.notify();
                }))
                .into_any_element()
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|app, _, _, cx| {
                    app.set_mark("home-menu", "");
                    cx.notify();
                }))
                .child(
                    div()
                        .absolute()
                        .left(bounds.origin.x)
                        .top(top)
                        .w(bounds.size.width)
                        .h(height)
                        .rounded(px(8.))
                        .border_1()
                        .border_color(line(cx))
                        .bg(card_bg(cx))
                        .shadow_lg()
                        .p(px(4.))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .overflow_y_scrollbar()
                        .id("home-proxy-menu")
                        .children(rows),
                )
                .into_any_element(),
        )
    }
}




#[derive(Clone, Debug)]
struct HomeMenu {
    kind: String,
    group: String,
    current: String,
    options: Vec<HomeMenuOption>,
}

#[derive(Clone, Debug)]
struct HomeMenuOption {
    name: String,
    delay: Option<i64>,
}

#[derive(Default)]
struct HomePickState {
    bounds: HashMap<String, Bounds<Pixels>>,
    menu: Option<HomeMenu>,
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

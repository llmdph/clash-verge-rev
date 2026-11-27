use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::assets::IconName;
use gpui_kit::base::Popup;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, ElementExt as _, Icon, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, Bounds, ClickEvent, ClipboardItem, Context, Global, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement as _, div, px, relative, rgb, transparent_black,
};

use crate::app::VergeApp;
use crate::bridge::open_url;
use crate::model::*;
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, accent, bytes, card_bg, danger_color, delay_color, delay_text_i18n, hover_bg, icon_card,
    info_color, ink, kv, line, line_strong, modal_shell, muted, page_frame, proto_badge,
    segmented_tabs, setting_row, skeleton_line, status_pill, subtle, success_color,
    traffic_area_chart, warning_color, well_bg,
};

const HOME_PAIR_MIN: f32 = 244.;
const SELECTABLE_GROUP_TYPES: [&str; 3] = ["Selector", "URLTest", "Fallback"];

impl VergeApp {
    pub(crate) fn home_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.snap.verge.home_cards.clone();
        let mut top: Vec<AnyElement> = Vec::new();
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
        let traffic = if cards.traffic {
            Some(self.traffic_card(cx).into_any_element())
        } else {
            None
        };
        let mut below: Vec<AnyElement> = Vec::new();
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
            .gap_1()
            .items_center()
            .child(
                Button::new("home-lite")
                    .ghost()
                    .small()
                    .icon(IconName::Feather)
                    .label(self.say("轻量模式", "Lite Mode"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.try_enter_lightweight();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("manual")
                    .ghost()
                    .small()
                    .icon(IconName::BookOpen)
                    .label(self.say("使用手册", "Manual"))
                    .on_click(|_, _, _| open_url("https://clash-verge-rev.github.io/index.html")),
            )
            .child(
                Button::new("home-settings")
                    .ghost()
                    .small()
                    .icon(IconName::SlidersHorizontal)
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
            Some(self.home_cards_dialog(cx))
        };
        let page = page_frame(cx, self.say("首页", "Home"), actions, body);
        div().relative().size_full().min_w(px(0.)).min_h(px(0.)).child(page).children(dialog)
    }

    fn slot(&self, child: impl IntoElement) -> impl IntoElement {
        div().w(relative(0.5)).min_w(px(280.)).p(px(6.)).flex().flex_col().child(child)
    }

    // ── Profile Card ─────────────────────────────────────────────────────────

    fn profile_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.snap.profiles.iter().find(|item| item.current).cloned();
        let purple: Hsla = rgb(0x8B5CF6).into();

        if let Some(profile) = current {
            let uid = profile.uid.clone();
            let host = if profile.url.is_empty() {
                String::new()
            } else {
                let parsed = source_host(&profile.url);
                if parsed.is_empty() {
                    self.say("本地", "Local").to_string()
                } else {
                    parsed
                }
            };
            let home = profile.home.clone();
            let used = profile.upload.saturating_add(profile.download);
            let total = profile.total;
            let percent = if total == 0 {
                0.0
            } else {
                (used as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
            };
            let updated = profile.updated;
            let expire = profile.expire;
            let updating = self.busy(&format!("profile:{uid}"));

            let action = Button::new("home-profiles")
                .xsmall()
                .ghost()
                .label(self.say("订阅", "Profiles"))
                .on_click(cx.listener(|app, _, _, cx| {
                    app.switch_page(Page::Profiles);
                    cx.notify();
                }))
                .into_any_element();

            let from_label = self.say("来自", "From").to_string();
            let update_label = self.say("更新时间", "Update Time").to_string();
            let usage_label = self.say("已使用 / 总量", "Used / Total").to_string();
            let expire_label = self.say("到期时间", "Expire Time").to_string();

            let bar_color = if percent >= 90.0 {
                danger_color()
            } else if percent >= 75.0 {
                warning_color()
            } else {
                accent(cx)
            };

            let body = v_flex()
                .w_full()
                .gap_2()
                .when(!host.is_empty(), |col| {
                    let home = home.clone();
                    let linked = home.starts_with("http");
                    let host = host.clone();
                    col.child(
                        h_flex()
                            .w_full()
                            .min_w(px(0.))
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px(px(6.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .when(linked, |row| {
                                row.cursor_pointer()
                                    .hover(|s| s.bg(hover_bg(cx)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, _| open_url(&home))
                            })
                            .child(div().flex_shrink_0().text_xs().text_color(muted(cx)).child(from_label))
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .justify_end()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .min_w(px(0.))
                                            .text_xs()
                                            .font_medium()
                                            .text_ellipsis()
                                            .text_color(if linked { accent(cx) } else { ink(cx) })
                                            .child(host),
                                    )
                                    .when(linked, |row| {
                                        row.child(Icon::new(IconName::ExternalLink).xsmall().text_color(accent(cx)))
                                    }),
                            ),
                    )
                })
                .when(updated.is_some(), |col| {
                    let uid_click = uid.clone();
                    let spin_id = SharedString::from(format!("home-prof-spin-{uid}"));
                    col.child(
                        h_flex()
                            .w_full()
                            .min_w(px(0.))
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px(px(6.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(hover_bg(cx)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |app, _, _, cx| {
                                    app.request(
                                        format!("profile:{uid_click}"),
                                        Cmd::UpdateProfile {
                                            uid: uid_click.clone(),
                                            via: "saved".into(),
                                        },
                                    );
                                    cx.notify();
                                }),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(if updating {
                                        motion::spinning_icon(spin_id, IconName::RefreshCw, accent(cx))
                                    } else {
                                        Icon::new(IconName::RefreshCw)
                                            .xsmall()
                                            .text_color(muted(cx))
                                            .into_any_element()
                                    })
                                    .child(div().text_xs().text_color(muted(cx)).child(update_label)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(ink(cx))
                                    .child(widgets::stamp(updated)),
                            ),
                    )
                })
                .when(used > 0 || total > 0, |col| {
                    col.child(
                        v_flex()
                            .w_full()
                            .gap_2()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(well_bg(cx).opacity(0.72))
                            .border_1()
                            .border_color(line(cx))
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .gap(px(2.))
                                            .child(div().text_size(px(11.)).text_color(muted(cx)).child(usage_label))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_ellipsis()
                                                    .text_color(ink(cx))
                                                    .child(format!("{} / {}", bytes(used), bytes(total))),
                                            ),
                                    )
                                    .when(total > 0, |row| {
                                        row.child(status_pill(format!("{percent:.0}%"), bar_color))
                                    }),
                            )
                            .when(total > 0, |box_el| {
                                box_el.child(Progress::new("home-usage").value(percent).color(bar_color).h(px(7.)))
                            }),
                    )
                })
                .when(expire > 0, |col| {
                    let now = unix_now();
                    let expired = expire <= now;
                    let soon = !expired && expire.saturating_sub(now) <= 7 * 86_400;
                    let badge = if expired {
                        status_pill(day_text(expire), danger_color())
                    } else if soon {
                        status_pill(day_text(expire), warning_color())
                    } else {
                        proto_badge(day_text(expire), cx)
                    };
                    col.child(
                        h_flex()
                            .w_full()
                            .px(px(6.))
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(div().text_xs().text_color(muted(cx)).child(expire_label))
                            .child(badge),
                    )
                });

            self.slot(icon_card(
                cx,
                IconName::Layers,
                purple,
                profile.name.clone(),
                Some(action),
                body,
                Some(HOME_PAIR_MIN),
                true,
            ))
            .into_any_element()
        } else {
            let body = v_flex()
                .w_full()
                .flex_1()
                .min_h(px(150.))
                .gap_2()
                .p(px(16.))
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .bg(well_bg(cx).opacity(0.6))
                .border_1()
                .border_color(line_strong(cx))
                .cursor_pointer()
                .hover(|s| s.bg(hover_bg(cx)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|app, _, _, cx| {
                        app.switch_page(Page::Profiles);
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(40.))
                        .h(px(40.))
                        .rounded(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(purple.opacity(0.14))
                        .text_color(purple)
                        .child(Icon::new(IconName::Plus).small()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(ink(cx))
                        .child(self.say("导入订阅", "Import Profile")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("点击前往订阅页导入配置", "Click to import a profile")),
                );

            self.slot(icon_card(
                cx,
                IconName::Layers,
                purple,
                self.say("订阅", "Profiles"),
                None,
                body,
                Some(HOME_PAIR_MIN),
                true,
            ))
            .into_any_element()
        }
    }

    // ── Current Node Card (Upstream v2.6.0 Parity) ───────────────────────────

    fn proxy_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.snap.verge.mode.to_lowercase();
        let direct = mode == "direct";
        let global = mode == "global";
        let entries = self.rule_entries();
        let (selected_group_name, selected_entry) = self.selected_entry_group(&entries);
        let levels = if direct {
            Vec::new()
        } else {
            self.snap
                .groups
                .iter()
                .find(|group| group.name == selected_group_name)
                .map(|group| self.resolve_chain(group))
                .unwrap_or_default()
        };

        let show_picker = direct || !levels.is_empty() || !entries.is_empty();
        let open_menu = self.mark_text("home-menu");
        let delay_group_target = if direct {
            String::new()
        } else {
            open_menu
                .strip_prefix("level:")
                .filter(|name| levels.iter().any(|lvl| lvl.group.name == *name))
                .map(str::to_string)
                .or_else(|| levels.last().map(|lvl| lvl.group.name.clone()))
                .unwrap_or_default()
        };

        let group_busy = !delay_group_target.is_empty()
            && self.busy(&format!("delay-group:{delay_group_target}"));
        let can_delay = !direct && !delay_group_target.is_empty();

        let sort = match self.mark_text("proxy-sort").as_str() {
            "1" => 1,
            "2" => 2,
            _ => 0,
        };
        let (sort_icon, sort_tip) = match sort {
            1 => (IconName::Clock, self.say("按延迟排序", "Sort by delay")),
            2 => (IconName::ArrowDownAZ, self.say("按名称排序", "Sort by name")),
            _ => (IconName::ArrowUpDown, self.say("默认排序", "Sort by default")),
        };

        let delay_btn_group = delay_group_target.clone();
        let delay_button = h_flex()
            .id("home-delay-group-btn")
            .h(px(26.))
            .px(px(7.))
            .rounded(px(6.))
            .items_center()
            .gap(px(4.))
            .when(can_delay, |el| {
                el.cursor_pointer()
                    .hover(|s| s.bg(hover_bg(cx)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if delay_btn_group.is_empty()
                                || this.snap.verge.mode.eq_ignore_ascii_case("direct")
                            {
                                return;
                            }
                            let extra: Vec<String> = this
                                .snap
                                .groups
                                .iter()
                                .find(|g| g.name == delay_btn_group)
                                .map(|g| {
                                    g.nodes
                                        .iter()
                                        .filter(|n| !is_builtin_direct(&n.name))
                                        .map(|n| format!("delay:{}", n.name))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let url = this.group_test_url(&delay_btn_group);
                            this.request_with(
                                format!("delay-group:{delay_btn_group}"),
                                extra,
                                Cmd::DelayGroup {
                                    group: delay_btn_group.clone(),
                                    url,
                                },
                            );
                            cx.notify();
                        }),
                    )
            })
            .when(!can_delay, |el| el.opacity(0.4))
            .child(if group_busy {
                motion::spinning_icon("home-group-delay-spin", IconName::RefreshCw, accent(cx))
            } else {
                Icon::new(IconName::Gauge).xsmall().text_color(muted(cx)).into_any_element()
            })
            .child(
                div()
                    .text_xs()
                    .text_color(if group_busy { accent(cx) } else { muted(cx) })
                    .child(self.say("测速", "Delay")),
            );

        let actions = h_flex()
            .gap_1()
            .items_center()
            .child(delay_button)
            .child(
                Button::new("home-sort")
                    .xsmall()
                    .ghost()
                    .icon(sort_icon)
                    .tooltip(sort_tip)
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
                    .label(self.say("代理", "Proxies"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.switch_page(Page::Proxies);
                        cx.notify();
                    })),
            )
            .into_any_element();

        let body = if show_picker {
            self.proxy_picker(
                direct,
                global,
                &entries,
                &selected_group_name,
                selected_entry.as_ref(),
                &levels,
                cx,
            )
        } else {
            v_flex()
                .w_full()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .py(px(24.))
                .child(Icon::new(IconName::WifiOff).small().text_color(subtle(cx)))
                .child(
                    div()
                        .text_sm()
                        .text_color(muted(cx))
                        .child(self.say("暂无激活的代理节点", "No active proxy node")),
                )
                .into_any_element()
        };

        self.slot(icon_card(
            cx,
            IconName::Wifi,
            accent(cx),
            self.say("当前节点", "Current Node"),
            Some(actions),
            body,
            Some(HOME_PAIR_MIN),
            false,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn proxy_picker(
        &mut self,
        direct: bool,
        global: bool,
        entries: &[RuleEntry],
        selected_group_name: &str,
        selected_entry: Option<&RuleEntry>,
        levels: &[ChainLevel],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let english = self.en();
        let leaf_level = levels.last();
        let leaf_group_name = leaf_level.map(|lvl| lvl.group.name.clone()).unwrap_or_default();
        let leaf_name = if direct {
            "DIRECT".to_string()
        } else {
            leaf_level.map(|lvl| lvl.current_name.clone()).unwrap_or_default()
        };
        let leaf_node = if leaf_name.is_empty() {
            None
        } else {
            leaf_level
                .and_then(|lvl| lvl.group.nodes.iter().find(|n| n.name == leaf_name).cloned())
                .or_else(|| {
                    self.snap
                        .groups
                        .iter()
                        .flat_map(|g| g.nodes.iter())
                        .find(|n| n.name == leaf_name)
                        .cloned()
                })
        };

        let delay = if direct { None } else { self.delay_of(&leaf_name) };
        let testing = !direct && !leaf_name.is_empty() && self.testing(&leaf_name);
        let has_now = !leaf_name.is_empty();
        let empty = self.say("暂无激活的代理节点", "No active proxy node").to_string();
        let display_name = if has_now { leaf_name.clone() } else { empty.clone() };

        let (sig_icon, sig_color) = signal_indicator(has_now && !direct, delay, cx);
        let kind = leaf_node.as_ref().map(|n| n.kind.clone()).unwrap_or_default();
        let udp = leaf_node.as_ref().is_some_and(|n| n.udp);
        let tfo = leaf_node.as_ref().is_some_and(|n| n.tfo);
        let xudp = leaf_node.as_ref().is_some_and(|n| n.xudp);
        let mptcp = leaf_node.as_ref().is_some_and(|n| n.mptcp);
        let smux = leaf_node.as_ref().is_some_and(|n| n.smux);

        let chain_hint = if !direct && levels.len() > 1 {
            let mut hops: Vec<&str> = levels.iter().map(|lvl| lvl.group.name.as_str()).collect();
            if has_now {
                hops.push(leaf_name.as_str());
            }
            Some(hops.join(" → "))
        } else {
            None
        };

        let can_test_leaf = has_now && !direct && !is_builtin_direct(&leaf_name);
        let hero_leaf_name = leaf_name.clone();
        let hero_leaf_group = leaf_group_name.clone();

        let hero = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(10.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.78))
            .border_1()
            .border_color(line(cx))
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
                            .rounded(px(8.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(sig_color.opacity(0.14))
                            .text_color(sig_color)
                            .child(if testing {
                                motion::spinning_icon("home-hero-sig-spin", IconName::RefreshCw, accent(cx))
                            } else {
                                Icon::new(sig_icon).small().into_any_element()
                            }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_ellipsis()
                                    .text_color(ink(cx))
                                    .child(display_name),
                            )
                            .when_some(chain_hint, |col, path| {
                                col.child(
                                    div()
                                        .text_size(px(11.))
                                        .text_ellipsis()
                                        .text_color(subtle(cx))
                                        .child(path),
                                )
                            })
                            .child(
                                h_flex()
                                    .gap_1()
                                    .flex_wrap()
                                    .items_center()
                                    .when(!kind.is_empty(), |row| row.child(proto_badge(kind, cx)))
                                    .when(global, |row| {
                                        row.child(status_pill(
                                            self.say("全局模式", "Global"),
                                            accent(cx),
                                        ))
                                    })
                                    .when(direct, |row| {
                                        row.child(status_pill(
                                            self.say("直连模式", "Direct"),
                                            success_color(),
                                        ))
                                    })
                                    .when(udp, |row| row.child(proto_badge("UDP", cx)))
                                    .when(tfo, |row| row.child(proto_badge("TFO", cx)))
                                    .when(xudp, |row| row.child(proto_badge("XUDP", cx)))
                                    .when(mptcp, |row| row.child(proto_badge("MPTCP", cx)))
                                    .when(smux, |row| row.child(proto_badge("SMUX", cx))),
                            ),
                    ),
            )
            .when(has_now && !direct, |row| {
                let color = delay_color(delay, cx);
                row.child(
                    h_flex()
                        .id("home-hero-delay-pill")
                        .flex_shrink_0()
                        .gap_1()
                        .items_center()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(999.))
                        .bg(color.opacity(0.14))
                        .border_1()
                        .border_color(color.opacity(0.28))
                        .text_xs()
                        .font_semibold()
                        .text_color(color)
                        .when(can_test_leaf, |pill| {
                            pill.cursor_pointer()
                                .hover(move |s| s.bg(color.opacity(0.24)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        let url = this.group_test_url(&hero_leaf_group);
                                        this.request(
                                            format!("delay:{hero_leaf_name}"),
                                            Cmd::DelayOne {
                                                name: hero_leaf_name.clone(),
                                                url,
                                            },
                                        );
                                        cx.notify();
                                    }),
                                )
                        })
                        .when(testing, |pill| {
                            pill.child(motion::spinning_icon(
                                "home-hero-delay-spin",
                                IconName::RefreshCw,
                                color,
                            ))
                        })
                        .child(delay_text_i18n(delay, testing, english)),
                )
            });

        // Entry group dropdown options (rule-anchored, with active leaf preview & rule badges)
        let entry_options: Vec<HomeMenuOption> = entries
            .iter()
            .map(|entry| {
                let resolved_leaf = self
                    .resolve_chain(&entry.group)
                    .last()
                    .map(|lvl| lvl.current_name.clone())
                    .filter(|s| !s.is_empty());
                HomeMenuOption {
                    name: entry.group.name.clone(),
                    subtitle: resolved_leaf.map(|leaf| format!("→ {leaf}")),
                    delay: None,
                    pinned: false,
                    is_default: entry.is_default,
                    rule_count: entry.rule_count,
                }
            })
            .collect();

        let entry_label = if selected_entry.is_some_and(|e| e.rule_count > 0) {
            self.say("规则目标", "Rule Target")
        } else {
            self.say("代理组", "Group")
        };
        let entry_value = if selected_group_name.is_empty() {
            empty.clone()
        } else {
            selected_group_name.to_string()
        };
        let entry_badge = selected_entry.filter(|e| e.rule_count > 0).map(|e| {
            let count = if english {
                format!("{} rules", e.rule_count)
            } else {
                format!("{} 条规则", e.rule_count)
            };
            if e.is_default {
                format!("{} · {count}", self.say("默认", "Default"))
            } else {
                count
            }
        });

        let entry_field = self.pick_field(
            entry_label,
            &entry_value,
            entry_badge.as_deref(),
            None,
            false,
            "entry",
            direct || global,
            entry_options,
            selected_group_name,
            "",
            cx,
        );

        // Display up to 3 chain levels cleanly, always keeping the leaf level reachable.
        let visible_levels: Vec<&ChainLevel> = if levels.len() <= 3 {
            levels.iter().collect()
        } else {
            vec![&levels[0], &levels[1], &levels[levels.len() - 1]]
        };

        let mut picker_rows: Vec<AnyElement> = Vec::new();
        picker_rows.push(entry_field);

        if direct {
            picker_rows.push(self.pick_field(
                self.say("节点", "Proxy"),
                "DIRECT",
                None,
                None,
                false,
                "level:DIRECT",
                true,
                Vec::new(),
                "DIRECT",
                "DIRECT",
                cx,
            ));
        } else {
            let last_idx = visible_levels.len().saturating_sub(1);
            for (idx, level) in visible_levels.into_iter().enumerate() {
                let is_leaf = idx == last_idx;
                let field_label: String = if is_leaf {
                    self.say("节点", "Proxy").to_string()
                } else {
                    self.say("下级组", "Subgroup").to_string()
                };
                let menu_key = format!("level:{}", level.group.name);
                let current_choice = level.current_name.clone();
                let current_val = if current_choice.is_empty() {
                    empty.clone()
                } else {
                    current_choice.clone()
                };
                let current_pinned =
                    !level.group.fixed.is_empty() && level.group.fixed == current_choice;
                let current_delay = if is_builtin_direct(&current_choice) || current_choice.is_empty() {
                    None
                } else {
                    Some(self.delay_of(&current_choice))
                };

                let options: Vec<HomeMenuOption> = self
                    .sort_nodes(&level.group.nodes)
                    .into_iter()
                    .map(|item| {
                        let d = if is_builtin_direct(&item.name) {
                            None
                        } else {
                            self.delay_of(&item.name)
                        };
                        let pinned = !level.group.fixed.is_empty() && level.group.fixed == item.name;
                        HomeMenuOption {
                            name: item.name,
                            subtitle: None,
                            delay: d,
                            pinned,
                            is_default: false,
                            rule_count: 0,
                        }
                    })
                    .collect();

                picker_rows.push(self.pick_field(
                    &field_label,
                    &current_val,
                    None,
                    current_delay,
                    current_pinned,
                    &menu_key,
                    false,
                    options,
                    &current_choice,
                    &level.group.name,
                    cx,
                ));
            }
        }

        v_flex()
            .w_full()
            .gap_2()
            .child(hero)
            .children(picker_rows)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn pick_field(
        &mut self,
        label: &str,
        value: &str,
        meta_badge: Option<&str>,
        delay_pill: Option<Option<i64>>,
        pinned: bool,
        menu: &str,
        disabled: bool,
        options: Vec<HomeMenuOption>,
        current: &str,
        group: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = !disabled && self.mark_text("home-menu") == menu;
        let menu_key = menu.to_string();
        let bounds_key = menu_key.clone();
        let english = self.en();
        let width = cx
            .try_global::<HomePickState>()
            .and_then(|state| state.bounds.get(menu).copied())
            .map(|bounds| bounds.size.width)
            .filter(|width| *width > px(80.))
            .map(|width| width.min(px(640.)))
            .unwrap_or(px(280.));

        let trigger = h_flex()
            .id(SharedString::from(format!("home-field-{menu}")))
            .relative()
            .w_full()
            .h(px(34.))
            .px(px(10.))
            .items_center()
            .gap_2()
            .rounded(px(8.))
            .border_1()
            .border_color(if open { accent(cx) } else { line(cx) })
            .bg(if disabled { well_bg(cx).opacity(0.55) } else { card_bg(cx) })
            .when(!disabled, |el| el.cursor_pointer().hover(|s| s.bg(hover_bg(cx))))
            .child(
                div()
                    .w(px(76.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted(cx))
                    .text_ellipsis()
                    .child(label.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_xs()
                    .font_medium()
                    .text_ellipsis()
                    .text_color(if disabled { muted(cx) } else { ink(cx) })
                    .child(value.to_string()),
            )
            .when(pinned, |row| {
                row.child(Icon::new(IconName::Pin).xsmall().text_color(accent(cx)))
            })
            .when_some(meta_badge, |row, badge| {
                row.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(subtle(cx))
                        .child(badge.to_string()),
                )
            })
            .when_some(delay_pill, |row, delay| {
                let testing = self.testing(current);
                let color = delay_color(delay, cx);
                row.child(
                    div()
                        .flex_shrink_0()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(color.opacity(0.12))
                        .text_size(px(11.))
                        .font_medium()
                        .text_color(color)
                        .child(delay_text_i18n(delay, testing, english)),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(if open { accent(cx) } else { subtle(cx) })
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .on_prepaint(move |bounds, _, cx| {
                cx.default_global::<HomePickState>().bounds.insert(bounds_key, bounds);
            })
            .when(!disabled, |el| {
                let menu_key = menu_key.clone();
                el.on_click(cx.listener(move |app, _, _, cx| {
                    let next = if app.mark_text("home-menu") == menu_key {
                        ""
                    } else {
                        menu_key.as_str()
                    };
                    app.set_mark("home-menu", next);
                    cx.notify();
                }))
            });

        let popup_id = SharedString::from(format!("home-pick-{menu}"));
        let mut popup = Popup::new(popup_id, trigger)
            .relative()
            .w_full()
            .anchor(Anchor::TopLeft)
            .offset(px(4.));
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
    ) -> AnyElement {
        let menu_key = menu.to_string();
        let is_entry = menu == "entry";
        let english = self.en();
        let row_h = if is_entry { 42. } else { 34. };

        let rows: Vec<AnyElement> = options
            .iter()
            .map(|option| {
                let picked = option.name == current;
                let choice = option.name.clone();
                let group_name = group.to_string();
                let delay = option.delay;
                let pinned = option.pinned;
                let testing = !is_entry && self.testing(&option.name);
                let selecting = !is_entry && self.busy(&format!("select:{group_name}:{choice}"));
                let show_delay = !is_entry && !is_builtin_direct(&option.name);

                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .min_h(px(row_h))
                    .px(px(8.))
                    .py(px(4.))
                    .items_center()
                    .gap_2()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .bg(if picked { accent(cx).opacity(0.13) } else { transparent_black() })
                    .hover(|s| {
                        if picked {
                            s.bg(accent(cx).opacity(0.18))
                        } else {
                            s.bg(hover_bg(cx))
                        }
                    })
                    .child(
                        div()
                            .w(px(14.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(selecting, |slot| slot.child(widgets::spin()))
                            .when(!selecting && picked, |slot| {
                                slot.child(Icon::new(IconName::Check).xsmall().text_color(accent(cx)))
                            }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_xs()
                                    .when(picked, |t| t.font_semibold())
                                    .text_ellipsis()
                                    .text_color(if picked { accent(cx) } else { ink(cx) })
                                    .child(option.name.clone()),
                            )
                            .when_some(option.subtitle.clone(), |col, sub| {
                                col.child(
                                    div()
                                        .text_size(px(11.))
                                        .text_ellipsis()
                                        .text_color(subtle(cx))
                                        .child(sub),
                                )
                            }),
                    )
                    .when(is_entry && option.is_default, |row| {
                        row.child(status_pill(self.say("默认", "Default"), accent(cx)))
                    })
                    .when(is_entry && option.rule_count > 0, |row| {
                        let count = if english {
                            format!("{}", option.rule_count)
                        } else {
                            format!("{} 条", option.rule_count)
                        };
                        row.child(proto_badge(count, cx))
                    })
                    .when(pinned, |row| {
                        row.child(
                            Icon::new(IconName::Pin)
                                .xsmall()
                                .text_color(if picked { accent(cx) } else { subtle(cx) }),
                        )
                    })
                    .when(show_delay, |row| {
                        let color = delay_color(delay, cx);
                        row.child(
                            h_flex()
                                .flex_shrink_0()
                                .gap_1()
                                .items_center()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(color.opacity(0.12))
                                .text_size(px(11.))
                                .font_medium()
                                .text_color(color)
                                .when(testing, |pill| pill.child(widgets::spin()))
                                .child(delay_text_i18n(delay, testing, english)),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |app, _, _, cx| {
                            cx.stop_propagation();
                            if is_entry {
                                let scoped = app.home_group_mark_key();
                                app.set_mark(scoped, choice.clone());
                                app.set_mark("home-group", choice.clone());
                            } else if pinned {
                                app.request(
                                    format!("select:{group_name}:{choice}"),
                                    Cmd::UnfixProxy {
                                        group: group_name.clone(),
                                    },
                                );
                            } else {
                                app.request(
                                    format!("select:{group_name}:{choice}"),
                                    Cmd::SelectProxy {
                                        group: group_name.clone(),
                                        name: choice.clone(),
                                    },
                                );
                            }
                            app.set_mark("home-menu", "");
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect();

        let placeholder = self.say("暂无可选项", "Nothing to choose").to_string();
        let rows_h = options.len() as f32 * row_h + 12.;
        let menu_h = if options.is_empty() { 40. } else { rows_h.min(290.) };
        let list = v_flex()
            .w_full()
            .p(px(4.))
            .gap(px(2.))
            .when(options.is_empty(), |col| {
                col.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(placeholder),
                )
            })
            .children(rows);

        // Height cap stays on the shell so the inner scroll container can actually overflow and scroll.
        let shell = v_flex()
            .id(SharedString::from(format!("home-proxy-shell-{menu}")))
            .w(width)
            .h(px(menu_h))
            .overflow_hidden()
            .rounded(px(10.))
            .border_1()
            .border_color(line_strong(cx))
            .bg(card_bg(cx))
            .shadow_xl()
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
            );

        motion::popover_enter(shell, SharedString::from(format!("home-pop-anim-{menu}")))
    }

    // ── Network Settings Card & Modal ────────────────────────────────────────

    fn network_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = if self.mark_text("net-tab") == "tun" { "tun" } else { "system" };
        let selected_idx = if tab == "tun" { 1 } else { 0 };
        let proxy_on = self.snap.verge.system_proxy;
        let service = self.snap.service_running;
        let tun_on = self.snap.core_ok && self.snap.verge.tun;
        let gear = self.mark_text("net-gear");

        let (status, tip) = if tab == "system" {
            if proxy_on {
                (
                    self.say("系统代理已启用，应用将通过代理访问网络", "System Proxy Enabled"),
                    self.say(
                        "修改操作系统的代理设置，如开启失败可手动检查系统网络代理",
                        "Manages OS proxy settings for system-aware applications.",
                    ),
                )
            } else {
                (
                    self.say("系统代理已关闭，建议大多数用户打开此选项", "System Proxy Disabled"),
                    self.say(
                        "修改操作系统的代理设置，如开启失败可手动检查系统网络代理",
                        "Manages OS proxy settings for system-aware applications.",
                    ),
                )
            }
        } else if !service {
            (
                self.say("TUN 模式需要服务模式，请先安装服务", "TUN Mode Requires Service Mode"),
                self.say(
                    "TUN 模式可接管所有应用流量，适用于不遵循系统代理的应用",
                    "Intercepts all traffic via a virtual network interface.",
                ),
            )
        } else if tun_on {
            (
                self.say("TUN 模式已启用，应用将通过虚拟网卡访问网络", "TUN Mode Enabled"),
                self.say(
                    "TUN 模式可接管所有应用流量，适用于不遵循系统代理的应用",
                    "Intercepts all traffic via a virtual network interface.",
                ),
            )
        } else {
            (
                self.say("TUN 模式已关闭，适用于特殊应用", "TUN Mode Disabled"),
                self.say(
                    "TUN 模式可接管所有应用流量，适用于不遵循系统代理的应用",
                    "Intercepts all traffic via a virtual network interface.",
                ),
            )
        };

        let warn = if tab == "tun" && !service {
            self.say("需要安装服务模式或管理员权限", "Requires Service Mode or Admin Mode")
        } else {
            ""
        };

        let tabs = segmented_tabs(
            "home-net-tabs",
            vec![
                SharedString::from(self.say("系统代理", "System Proxy")),
                SharedString::from(self.say("虚拟网卡模式", "TUN Mode")),
            ],
            selected_idx,
            cx.listener(|app, idx: &usize, _, cx| {
                app.set_mark("net-tab", if *idx == 1 { "tun" } else { "system" });
                cx.notify();
            }),
        );

        let info_well = v_flex()
            .w_full()
            .gap(px(3.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.75))
            .border_1()
            .border_color(line(cx))
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .whitespace_normal()
                    .text_color(ink(cx))
                    .child(status.to_string()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .whitespace_normal()
                    .text_color(muted(cx))
                    .child(tip.to_string()),
            );

        let control = if tab == "system" {
            self.net_controller(
                "system",
                self.say("系统代理", "System Proxy"),
                warn,
                IconName::Monitor,
                proxy_on,
                gear == "system",
                cx,
            )
        } else {
            self.net_controller(
                "tun",
                self.say("虚拟网卡模式", "TUN Mode"),
                warn,
                IconName::EthernetPort,
                tun_on,
                gear == "tun",
                cx,
            )
        };

        let body = v_flex().w_full().gap_2().child(tabs).child(info_well).child(control);

        self.slot(icon_card(
            cx,
            IconName::Shield,
            success_color(),
            self.say("网络设置", "Network Settings"),
            None,
            body,
            Some(HOME_PAIR_MIN),
            true,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn net_controller(
        &mut self,
        id: &str,
        title: &str,
        desc: &str,
        icon: IconName,
        on: bool,
        gear_open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id_owned = id.to_string();
        let gear_key = id.to_string();
        let service = self.snap.service_running;
        let dot_color = if on { success_color() } else { subtle(cx) };

        h_flex()
            .w_full()
            .min_w(px(0.))
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(12.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(if on {
                success_color().opacity(0.08)
            } else {
                well_bg(cx).opacity(0.65)
            })
            .border_1()
            .border_color(if on { success_color().opacity(0.24) } else { line(cx) })
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(9.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if on {
                                success_color().opacity(0.15)
                            } else {
                                muted(cx).opacity(0.12)
                            })
                            .text_color(if on { success_color() } else { muted(cx) })
                            .child(Icon::new(icon).small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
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
                                            .font_semibold()
                                            .text_ellipsis()
                                            .text_color(ink(cx))
                                            .child(title.to_string()),
                                    )
                                    .child(motion::pulsing_dot(
                                        SharedString::from(format!("net-dot-{id}")),
                                        dot_color,
                                        on,
                                    )),
                            )
                            .when(!desc.is_empty(), |col| {
                                col.child(
                                    div()
                                        .w_full()
                                        .min_w(px(0.))
                                        .text_size(px(11.))
                                        .text_color(widgets::warning_text(cx))
                                        .text_ellipsis()
                                        .child(desc.to_string()),
                                )
                            }),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("net-gear-{id}")))
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(if gear_open { accent(cx) } else { muted(cx) })
                            .bg(if gear_open {
                                accent(cx).opacity(0.14)
                            } else {
                                transparent_black()
                            })
                            .hover(|s| s.bg(hover_bg(cx)))
                            .child(Icon::new(IconName::Settings).xsmall())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |app, _, _, cx| {
                                    let next = if app.mark_text("net-gear") == gear_key {
                                        ""
                                    } else {
                                        gear_key.as_str()
                                    };
                                    app.set_mark("net-gear", next);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(if id_owned == "system" {
                        let busy = self.busy("sysproxy");
                        self.hold(
                            "sysproxy",
                            Switch::new("home-sysproxy")
                                .checked(on)
                                .disabled(busy)
                                .on_change(cx.listener(|app, on, _, cx| {
                                    app.request("sysproxy", Cmd::SetSystemProxy(*on));
                                    cx.notify();
                                })),
                        )
                    } else {
                        let busy = self.busy("tun");
                        self.hold(
                            "tun",
                            Switch::new("home-tun")
                                .checked(on)
                                .disabled(busy)
                                .on_change(cx.listener(move |app, on, _, cx| {
                                    if *on && !service {
                                        app.toast(
                                            false,
                                            app.say(
                                                "TUN 模式需要服务模式，请先安装服务",
                                                "TUN Mode Service Required",
                                            ),
                                        );
                                        cx.notify();
                                        return;
                                    }
                                    app.request("tun", Cmd::SetTun(*on));
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn net_settings_layer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let gear = self.mark_text("net-gear");
        if gear != "system" && gear != "tun" {
            return None;
        }
        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("net-gear", "");
            cx.notify();
        });

        if gear == "system" {
            let verge = self.snap.verge.clone();
            let guard_idx = match verge.proxy_guard_duration {
                60 => 1,
                300 => 2,
                _ => 0,
            };

            let body = v_flex()
                .w_full()
                .gap_3()
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(div().text_xs().font_medium().text_color(muted(cx)).child(self.say("代理主机", "Proxy Host")))
                        .child(Input::new(&self.host_input).small()),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(2.))
                        .p(px(6.))
                        .rounded(px(10.))
                        .bg(well_bg(cx).opacity(0.55))
                        .border_1()
                        .border_color(line(cx))
                        .child(setting_row(
                            self.say("使用 PAC 模式", "Use PAC Mode"),
                            self.hold(
                                "pac",
                                Switch::new("home-pac")
                                    .checked(verge.proxy_auto_config)
                                    .disabled(self.busy("pac"))
                                    .on_change(cx.listener(|app, on, _, cx| {
                                        app.request(
                                            "pac",
                                            Cmd::PatchVergeBool {
                                                key: "proxy_auto_config".into(),
                                                on: *on,
                                            },
                                        );
                                        cx.notify();
                                    })),
                            ),
                            cx,
                        ))
                        .child(setting_row(
                            self.say("系统代理守卫", "Proxy Guard"),
                            self.hold(
                                "proxy-guard",
                                Switch::new("home-proxy-guard")
                                    .checked(verge.enable_proxy_guard)
                                    .disabled(self.busy("proxy-guard"))
                                    .on_change(cx.listener(|app, on, _, cx| {
                                        app.request(
                                            "proxy-guard",
                                            Cmd::PatchVergeBool {
                                                key: "enable_proxy_guard".into(),
                                                on: *on,
                                            },
                                        );
                                        cx.notify();
                                    })),
                            ),
                            cx,
                        ))
                        .child(setting_row(
                            self.say("守卫检查间隔", "Guard Interval"),
                            segmented_tabs(
                                "home-guard-tabs",
                                vec![
                                    SharedString::from(self.say("30 秒", "30s")),
                                    SharedString::from(self.say("60 秒", "60s")),
                                    SharedString::from(self.say("5 分钟", "5m")),
                                ],
                                guard_idx,
                                cx.listener(|this, idx: &usize, _, cx| {
                                    let value = match *idx {
                                        1 => 60i64,
                                        2 => 300,
                                        _ => 30,
                                    };
                                    this.request(
                                        format!("guard:{value}"),
                                        Cmd::PatchVergeNumber {
                                            key: "proxy_guard_duration".into(),
                                            value,
                                        },
                                    );
                                    cx.notify();
                                }),
                            ),
                            cx,
                        ))
                        .child(setting_row(
                            self.say("始终使用默认绕过", "Always use Default Bypass"),
                            self.hold(
                                "default-bypass",
                                Switch::new("home-default-bypass")
                                    .checked(verge.use_default_bypass)
                                    .disabled(self.busy("default-bypass"))
                                    .on_change(cx.listener(|app, on, _, cx| {
                                        app.request(
                                            "default-bypass",
                                            Cmd::PatchVergeBool {
                                                key: "use_default_bypass".into(),
                                                on: *on,
                                            },
                                        );
                                        cx.notify();
                                    })),
                            ),
                            cx,
                        ))
                        .child(setting_row(
                            self.say("验证代理绕过格式", "Validate Bypass Format"),
                            self.hold(
                                "bypass-check",
                                Switch::new("home-bypass-check")
                                    .checked(verge.enable_bypass_check)
                                    .disabled(self.busy("bypass-check"))
                                    .on_change(cx.listener(|app, on, _, cx| {
                                        app.request(
                                            "bypass-check",
                                            Cmd::PatchVergeBool {
                                                key: "enable_bypass_check".into(),
                                                on: *on,
                                            },
                                        );
                                        cx.notify();
                                    })),
                            ),
                            cx,
                        )),
                )
                .when(!verge.use_default_bypass, |col| {
                    col.child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted(cx))
                                    .child(self.say("自定义绕过规则", "Custom Bypass")),
                            )
                            .child(Input::new(&self.bypass_input).small()),
                    )
                })
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(well_bg(cx).opacity(0.75))
                        .border_1()
                        .border_color(line(cx))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .pb(px(4.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(ink(cx))
                                        .child(self.say("当前系统代理状态", "Live OS Proxy Status")),
                                )
                                .child(status_pill(
                                    if self.snap.os_proxy_on {
                                        self.say("已开启", "Active")
                                    } else {
                                        self.say("已关闭", "Inactive")
                                    },
                                    if self.snap.os_proxy_on {
                                        success_color()
                                    } else {
                                        subtle(cx)
                                    },
                                )),
                        )
                        .child(kv(
                            cx,
                            self.say("服务地址", "Server"),
                            if self.snap.os_proxy_server.is_empty() {
                                "—".into()
                            } else {
                                self.snap.os_proxy_server.clone()
                            },
                        ))
                        .child(kv(
                            cx,
                            self.say("PAC 地址", "PAC URL"),
                            if self.snap.os_proxy_pac.is_empty() {
                                "—".into()
                            } else {
                                self.snap.os_proxy_pac.clone()
                            },
                        )),
                );

            let footer = h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    Button::new("edit-pac")
                        .small()
                        .ghost()
                        .icon(IconName::Pencil)
                        .label(self.say("编辑 PAC", "Edit PAC"))
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.set_mark("net-gear", "");
                            app.viewer_title = app.say("PAC 脚本", "PAC Script").to_string();
                            app.viewer_uid = Some("__pac__".into());
                            app.viewer_cache =
                                crate::bridge::pac_source(&app.snap.verge.pac_file_content);
                            app.viewer_open = true;
                            app.viewer_body = None;
                            app.set_mark("profile-editor", "");
                            app.marks.remove("editor-ready");
                            cx.notify();
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("cancel-proxy-gear")
                                .small()
                                .ghost()
                                .label(self.say("取消", "Cancel"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.set_mark("net-gear", "");
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("save-proxy-gear")
                                .small()
                                .primary()
                                .loading(self.busy("proxy-host") || self.busy("bypass"))
                                .label(self.say("保存", "Save"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    let host = app.host_input.read(cx).value().to_string();
                                    app.request(
                                        "proxy-host",
                                        Cmd::PatchVergeText {
                                            key: "proxy_host".into(),
                                            value: host,
                                        },
                                    );
                                    if !app.snap.verge.use_default_bypass {
                                        let bypass = app.bypass_input.read(cx).value().to_string();
                                        app.request("bypass", Cmd::SetBypass(bypass));
                                    }
                                    app.set_mark("net-gear", "");
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element();

            Some(modal_shell(
                "net-system",
                460.0,
                450.0,
                self.say("系统代理设置", "System Proxy Settings"),
                Some((IconName::Monitor, accent(cx))),
                move |window, cx| on_close(&(), window, cx),
                body,
                Some(footer),
                cx,
            ))
        } else {
            let running = self.snap.service_running;
            let tun = self.snap.verge.tun_detail.clone();
            let current_stack = {
                let s = self.mark_text("tun-stack");
                if s.is_empty() { tun.stack.clone() } else { s }
            };
            let stack_idx = match current_stack.to_ascii_lowercase().as_str() {
                "system" => 0,
                "gvisor" => 1,
                "mixed" => 2,
                "mips" => 3,
                _ => 1,
            };
            let dns_mode_val = self.mark_text("tun-dns-mode");
            let dns_mode_idx = match dns_mode_val.to_ascii_lowercase().as_str() {
                "disabled" => 1,
                "native" => 2,
                "hijack" => 3,
                _ => 0,
            };

            let exclude_raw = self.tun_exclude.read(cx).value().to_string();
            let auto_route_now = self.tun_flag("route", tun.auto_route);
            let cidr_invalid = auto_route_now && !valid_cidrs(&exclude_raw);
            let exclude_hint = if cidr_invalid {
                self.say("请输入有效的 CIDR 网段", "Enter valid CIDR ranges")
            } else {
                self.say(
                    "仅支持 IPv4/IPv6 CIDR，例如 192.168.0.0/16 或 fd00::/8",
                    "IPv4/IPv6 CIDR, e.g. 192.168.0.0/16 or fd00::/8",
                )
            };

            let status_color = if !running {
                warning_color()
            } else if self.snap.verge.tun {
                success_color()
            } else {
                subtle(cx)
            };
            let status_text = if !running {
                self.say("虚拟网卡需要先安装服务", "Install the service before enabling TUN")
            } else if self.snap.verge.tun {
                self.say("虚拟网卡运行中", "TUN interface is active")
            } else {
                self.say("虚拟网卡已关闭", "TUN interface is off")
            };

            let installed = self.snap.service_installed;
            let body = v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .bg(well_bg(cx).opacity(0.75))
                        .border_1()
                        .border_color(line(cx))
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .items_center()
                                .gap_2()
                                .child(motion::pulsing_dot(
                                    "tun-modal-dot",
                                    status_color,
                                    running && self.snap.verge.tun,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(ink(cx))
                                        .child(status_text),
                                ),
                        )
                        .when(!running, |row| {
                            row.child(
                                Button::new("home-install-service")
                                    .xsmall()
                                    .ghost()
                                    .loading(self.busy("service"))
                                    .label(self.say("安装服务", "Install Service"))
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.request("service", Cmd::InstallService);
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(installed, |row| {
                            row.child(
                                Button::new("home-uninstall-service")
                                    .xsmall()
                                    .ghost()
                                    .loading(self.busy("service"))
                                    .label(self.say("卸载服务", "Uninstall Service"))
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.request("service", Cmd::UninstallService);
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(muted(cx))
                                        .child(self.say("网络堆栈", "TUN Stack")),
                                )
                                .child(segmented_tabs(
                                    "tun-stack-tabs",
                                    vec![
                                        "System".into(),
                                        "gVisor".into(),
                                        "Mixed".into(),
                                        "Mips".into(),
                                    ],
                                    stack_idx,
                                    cx.listener(|this, idx: &usize, _, cx| {
                                        let next = match *idx {
                                            0 => "system",
                                            2 => "mixed",
                                            3 => "mips",
                                            _ => "gvisor",
                                        };
                                        this.set_mark("tun-stack", next);
                                        cx.notify();
                                    }),
                                )),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(muted(cx))
                                        .child(self.say("DNS 模式", "DNS Mode")),
                                )
                                .child(segmented_tabs(
                                    "tun-dns-mode-tabs",
                                    vec![
                                        SharedString::from(self.say("自动", "Auto")),
                                        SharedString::from(self.say("禁用", "Disabled")),
                                        SharedString::from(self.say("原生", "Native")),
                                        SharedString::from(self.say("劫持", "Hijack")),
                                    ],
                                    dns_mode_idx,
                                    cx.listener(|this, idx: &usize, _, cx| {
                                        let next = match *idx {
                                            1 => "disabled",
                                            2 => "native",
                                            3 => "hijack",
                                            _ => "",
                                        };
                                        this.set_mark("tun-dns-mode", next);
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("虚拟网卡名称", "Device Name")),
                        )
                        .child(Input::new(&self.tun_device).small()),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(2.))
                        .p(px(6.))
                        .rounded(px(10.))
                        .bg(well_bg(cx).opacity(0.55))
                        .border_1()
                        .border_color(line(cx))
                        .child(setting_row(
                            self.say("自动设置全局路由", "Auto Route"),
                            Switch::new("tun-route")
                                .checked(auto_route_now)
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.set_mark("tun-route", if *on { "1" } else { "0" });
                                    if !*on {
                                        this.set_mark("tun-redirect", "0");
                                    }
                                    cx.notify();
                                })),
                            cx,
                        ))
                        .child(self.tun_redirect_row(&tun, cx))
                        .child(setting_row(
                            self.say("严格路由", "Strict Route"),
                            Switch::new("tun-strict")
                                .checked(self.tun_flag("strict", tun.strict_route))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.set_mark("tun-strict", if *on { "1" } else { "0" });
                                    cx.notify();
                                })),
                            cx,
                        ))
                        .child(setting_row(
                            self.say("自动选择出口接口", "Auto Detect Interface"),
                            Switch::new("tun-detect")
                                .checked(self.tun_flag("detect", tun.auto_detect))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.set_mark("tun-detect", if *on { "1" } else { "0" });
                                    cx.notify();
                                })),
                            cx,
                        )),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("DNS 劫持", "DNS Hijack")),
                        )
                        .child(Input::new(&self.tun_dns).small()),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("最大传输单元 (MTU)", "MTU")),
                        )
                        .child(self.tun_mtu(tun.mtu, cx)),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("排除自定义网段", "Excluded Routes")),
                        )
                        .child(Input::new(&self.tun_exclude).small())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(if cidr_invalid { danger_color() } else { subtle(cx) })
                                .child(exclude_hint),
                        ),
                );

            let footer = h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    Button::new("reset-tun")
                        .small()
                        .ghost()
                        .icon(IconName::RotateCcw)
                        .label(self.say("重置默认", "Reset"))
                        .on_click(cx.listener(|app, _, window, cx| {
                            let default_device = if cfg!(target_os = "macos") {
                                "utun1024"
                            } else {
                                "Mihomo"
                            };
                            set_home_input(&app.tun_device, default_device, window, cx);
                            set_home_input(&app.tun_dns, "any:53", window, cx);
                            set_home_input(&app.tun_exclude, "", window, cx);
                            set_home_input(&app.tun_mtu_input, "1500", window, cx);
                            app.set_mark("tun-stack", "gvisor");
                            app.set_mark("tun-dns-mode", "");
                            app.set_mark("tun-route", "1");
                            app.set_mark("tun-redirect", "0");
                            app.set_mark("tun-detect", "1");
                            app.set_mark("tun-strict", "0");
                            app.toast(
                                true,
                                app.say(
                                    "已恢复默认参数，点击保存以生效",
                                    "Defaults loaded — click Save to apply",
                                ),
                            );
                            cx.notify();
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("cancel-tun")
                                .small()
                                .ghost()
                                .label(self.say("取消", "Cancel"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.set_mark("net-gear", "");
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("save-tun")
                                .small()
                                .primary()
                                .loading(self.busy("tun-save"))
                                .label(self.say("保存", "Save"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    let auto_route =
                                        app.tun_flag("route", app.snap.verge.tun_detail.auto_route);
                                    let exclude =
                                        app.tun_exclude.read(cx).value().trim().to_string();
                                    if auto_route && !valid_cidrs(&exclude) {
                                        app.toast(
                                            false,
                                            app.say(
                                                "请输入有效的 CIDR 网段",
                                                "Enter valid CIDR ranges",
                                            ),
                                        );
                                        cx.notify();
                                        return;
                                    }
                                    let mtu_text =
                                        app.tun_mtu_input.read(cx).value().trim().to_string();
                                    let mtu = if mtu_text.is_empty() {
                                        app.snap.verge.tun_detail.mtu
                                    } else {
                                        match mtu_text.parse::<u64>() {
                                            Ok(value) if (576..=65535).contains(&value) => value,
                                            _ => {
                                                app.toast(
                                                    false,
                                                    app.say(
                                                        "请输入有效的最大传输单元 (576-65535)",
                                                        "Enter a valid MTU (576-65535)",
                                                    ),
                                                );
                                                cx.notify();
                                                return;
                                            }
                                        }
                                    };
                                    let stack = {
                                        let s = app.mark_text("tun-stack");
                                        if s.is_empty() {
                                            app.snap.verge.tun_detail.stack.clone()
                                        } else {
                                            s
                                        }
                                    };
                                    let detail = TunView {
                                        stack,
                                        device: app.tun_device.read(cx).value().trim().to_string(),
                                        auto_route,
                                        auto_redirect: cfg!(target_os = "linux")
                                            && auto_route
                                            && app.tun_flag(
                                                "redirect",
                                                app.snap.verge.tun_detail.auto_redirect,
                                            ),
                                        auto_detect: app.tun_flag(
                                            "detect",
                                            app.snap.verge.tun_detail.auto_detect,
                                        ),
                                        strict_route: app.tun_flag(
                                            "strict",
                                            app.snap.verge.tun_detail.strict_route,
                                        ),
                                        dns_hijack: app.tun_dns.read(cx).value().trim().to_string(),
                                        dns_mode: app.mark_text("tun-dns-mode"),
                                        route_exclude: exclude,
                                        mtu,
                                    };
                                    app.request("tun-save", Cmd::SaveTun(detail));
                                    app.set_mark("net-gear", "");
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element();

            Some(modal_shell(
                "net-tun",
                480.0,
                450.0,
                self.say("虚拟网卡设置", "TUN Mode Settings"),
                Some((IconName::EthernetPort, success_color())),
                move |window, cx| on_close(&(), window, cx),
                body,
                Some(footer),
                cx,
            ))
        }
    }

    fn tun_redirect_row(&mut self, tun: &TunView, cx: &mut Context<Self>) -> AnyElement {
        if !cfg!(target_os = "linux") {
            return div().into_any_element();
        }
        let enabled = self.tun_flag("route", tun.auto_route);
        v_flex()
            .gap_1()
            .child(setting_row(
                self.say("自动重定向", "Auto Redirect"),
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
            .child(
                div()
                    .px(px(10.))
                    .text_size(px(11.))
                    .text_color(subtle(cx))
                    .child(self.say(
                        "自动配置 nftables/iptables 的 TCP 重定向",
                        "Configure nftables/iptables TCP redirect automatically",
                    )),
            )
            .into_any_element()
    }

    fn tun_flag(&self, key: &str, fallback: bool) -> bool {
        match self.mark_text(&format!("tun-{key}")).as_str() {
            "1" => true,
            "0" => false,
            _ => fallback,
        }
    }

    fn tun_mtu(&mut self, current: u64, cx: &mut Context<Self>) -> AnyElement {
        let typed = self.tun_mtu_input.read(cx).value().trim().parse::<u64>().unwrap_or(current);
        h_flex()
            .gap_1()
            .flex_wrap()
            .items_center()
            .child(div().w(px(120.)).child(Input::new(&self.tun_mtu_input).small()))
            .children([1500u64, 1400, 9000].into_iter().map(|mtu| {
                let selected = typed == mtu;
                let mut button = Button::new(SharedString::from(format!("tun-mtu-{mtu}")))
                    .xsmall()
                    .label(mtu.to_string());
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, window, cx| {
                    set_home_input(&this.tun_mtu_input, &mtu.to_string(), window, cx);
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    // ── Proxy Mode Card ──────────────────────────────────────────────────────

    fn mode_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.snap.verge.mode.to_lowercase();
        let selected_idx = match current.as_str() {
            "global" => 1,
            "direct" => 2,
            _ => 0,
        };
        let switching = self.busy_prefix("mode:");

        let (mode_icon, mode_color, mode_title, detail) = if !self.snap.core_ok {
            (
                IconName::CircleAlert,
                danger_color(),
                self.say("内核未连接", "Core Disconnected"),
                self.say(
                    "内核通信异常，请检查代理服务状态或重启核心",
                    "Core communication error, please check the service status or restart the core.",
                ),
            )
        } else {
            match current.as_str() {
                "global" => (
                    IconName::Globe,
                    accent(cx),
                    self.say("全局代理", "Global Proxy"),
                    self.say(
                        "所有流量均通过 GLOBAL 代理节点转发，适用于需要全局科学上网的场景",
                        "Forward all network traffic through the selected GLOBAL proxy.",
                    ),
                ),
                "direct" => (
                    IconName::Unplug,
                    success_color(),
                    self.say("直接连接", "Direct Connection"),
                    self.say(
                        "所有流量不经过代理节点，直接经由内核连接目标服务器",
                        "Bypass proxy nodes and connect directly to target servers.",
                    ),
                ),
                _ => (
                    IconName::Route,
                    info_color(),
                    self.say("规则分流", "Rule Routing"),
                    self.say(
                        "基于当前配置的规则集智能判断流量走向，兼顾速度与灵活性",
                        "Automatically route traffic according to your active rule set.",
                    ),
                ),
            }
        };

        let action = if switching {
            Some(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(motion::spinning_icon(
                        "home-mode-spin",
                        IconName::RefreshCw,
                        info_color(),
                    ))
                    .child(status_pill(self.say("切换中", "Switching"), info_color()))
                    .into_any_element(),
            )
        } else {
            None
        };

        let tabs = segmented_tabs(
            "home-mode-tabs",
            vec![
                SharedString::from(self.say("规则", "Rule")),
                SharedString::from(self.say("全局", "Global")),
                SharedString::from(self.say("直连", "Direct")),
            ],
            selected_idx,
            cx.listener(|app, idx: &usize, _, cx| {
                let target = match *idx {
                    1 => "global",
                    2 => "direct",
                    _ => "rule",
                };
                app.set_mark("home-menu", "");
                app.request(format!("mode:{target}"), Cmd::SetMode(target.into()));
                cx.notify();
            }),
        );

        let desc_well = h_flex()
            .w_full()
            .flex_1()
            .items_start()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.75))
            .border_1()
            .border_color(line(cx))
            .child(
                div()
                    .w(px(30.))
                    .h(px(30.))
                    .rounded(px(8.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(mode_color.opacity(0.14))
                    .text_color(mode_color)
                    .child(Icon::new(mode_icon).small()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(3.))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(ink(cx))
                            .child(mode_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(muted(cx))
                            .child(detail),
                    ),
            );

        let body = v_flex().w_full().gap_2().child(tabs).child(desc_well);

        self.slot(icon_card(
            cx,
            IconName::Route,
            info_color(),
            self.say("代理模式", "Proxy Mode"),
            action,
            body,
            Some(HOME_PAIR_MIN),
            true,
        ))
    }

    // ── Traffic Stats Card ───────────────────────────────────────────────────

    fn traffic_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let minutes = match self.mark_text("traffic-minutes").as_str() {
            "1" => 1usize,
            "5" => 5,
            _ => 10,
        };
        let range_idx = match minutes {
            1 => 0,
            5 => 1,
            _ => 2,
        };
        let history = self.graph_history();
        let samples = widgets::traffic_window(&history, minutes);
        let (up_n, up_u) = widgets::speed_parts(self.traffic_up);
        let (down_n, down_u) = widgets::speed_parts(self.traffic_down);
        let (up_total_n, up_total_u) = widgets::byte_parts(self.snap.upload_total);
        let (down_total_n, down_total_u) = widgets::byte_parts(self.snap.download_total);
        let (mem_n, mem_u) = if self.memory == 0 {
            ("—".into(), String::new())
        } else {
            widgets::byte_parts(self.memory)
        };
        let upload_name = self.say("上传", "Upload").to_string();
        let download_name = self.say("下载", "Download").to_string();
        let smooth = self.mark_text("traffic-style") != "line";
        let style_name = if smooth {
            self.say("平滑", "Smooth")
        } else {
            self.say("折线", "Linear")
        };

        let header_actions = h_flex()
            .gap_2()
            .items_center()
            .child(segmented_tabs(
                "home-traffic-range",
                vec!["1m".into(), "5m".into(), "10m".into()],
                range_idx,
                cx.listener(|app, idx: &usize, _, cx| {
                    let next = match *idx {
                        0 => "1",
                        1 => "5",
                        _ => "10",
                    };
                    app.set_mark("traffic-minutes", next);
                    cx.notify();
                }),
            ))
            .child(
                Button::new("home-traffic-style")
                    .xsmall()
                    .ghost()
                    .label(style_name)
                    .on_click(cx.listener(|app, _, _, cx| {
                        let next = if app.mark_text("traffic-style") == "line" {
                            ""
                        } else {
                            "line"
                        };
                        app.set_mark("traffic-style", next);
                        cx.notify();
                    })),
            )
            .into_any_element();

        let conn_count = self.snap.connections.len().to_string();
        let conn_tile = h_flex()
            .id("home-stat-connections")
            .flex_1()
            .min_w(px(148.))
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(10.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.68))
            .border_1()
            .border_color(line(cx))
            .cursor_pointer()
            .hover(|s| s.bg(hover_bg(cx)).border_color(line_strong(cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.switch_page(Page::Connections);
                    cx.notify();
                }),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(8.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(success_color().opacity(0.14))
                            .text_color(success_color())
                            .child(Icon::new(IconName::Link).small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(muted(cx))
                                    .text_ellipsis()
                                    .child(self.say("活跃连接", "Active Connections")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(ink(cx))
                                    .child(conn_count),
                            ),
                    ),
            )
            .child(Icon::new(IconName::ChevronRight).xsmall().text_color(subtle(cx)));

        let body = v_flex()
            .w_full()
            .gap_3()
            .when(self.snap.verge.traffic_graph, |col| {
                col.child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(well_bg(cx).opacity(0.45))
                        .border_1()
                        .border_color(line(cx))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .px(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(subtle(cx))
                                        .child(if self.en() {
                                            format!("Last {minutes} min")
                                        } else {
                                            format!("最近 {minutes} 分钟")
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .gap_3()
                                        .items_center()
                                        .child(legend(rgb(0xF59E0B), &upload_name, cx))
                                        .child(legend(accent(cx), &download_name, cx)),
                                ),
                        )
                        .child(traffic_area_chart(
                            "home-traffic-area",
                            &samples,
                            148.0,
                            minutes,
                            smooth,
                            &upload_name,
                            &download_name,
                            cx,
                        )),
                )
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(stat_tile(
                        IconName::ArrowUp,
                        self.say("上传速度", "Upload Speed"),
                        up_n,
                        up_u,
                        rgb(0xF59E0B),
                        cx,
                    ))
                    .child(stat_tile(
                        IconName::ArrowDown,
                        self.say("下载速度", "Download Speed"),
                        down_n,
                        down_u,
                        accent(cx),
                        cx,
                    ))
                    .child(conn_tile)
                    .child(stat_tile(
                        IconName::CloudUpload,
                        self.say("已上传", "Uploaded"),
                        up_total_n,
                        up_total_u,
                        rgb(0xF59E0B),
                        cx,
                    ))
                    .child(stat_tile(
                        IconName::CloudDownload,
                        self.say("已下载", "Downloaded"),
                        down_total_n,
                        down_total_u,
                        accent(cx),
                        cx,
                    ))
                    .when(self.snap.verge.enable_memory, |row| {
                        row.child(stat_tile(
                            IconName::MemoryStick,
                            self.say("内核内存", "Core Memory"),
                            mem_n,
                            mem_u,
                            danger_color(),
                            cx,
                        ))
                    }),
            );

        icon_card(
            cx,
            IconName::Activity,
            rgb(0x06B6D4).into(),
            self.say("流量统计", "Traffic Stats"),
            Some(header_actions),
            body,
            None,
            true,
        )
    }

    // ── Website Tests Card ───────────────────────────────────────────────────

    fn test_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let sites = self.website_tests();
        let editing = self.marked("test-edit");
        let english = self.en();

        let action = h_flex()
            .gap_1()
            .items_center()
            .child(
                Button::new("home-test-edit")
                    .xsmall()
                    .ghost()
                    .icon(if editing { IconName::Check } else { IconName::Pencil })
                    .label(if editing {
                        self.say("完成", "Done")
                    } else {
                        self.say("编辑", "Edit")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_mark("test-edit");
                        cx.notify();
                    })),
            )
            .child(
                Button::new("home-test-all")
                    .xsmall()
                    .ghost()
                    .icon(IconName::RefreshCw)
                    .loading(self.busy_prefix("site:"))
                    .label(self.say("测试全部", "Test All"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        for site in this.website_tests() {
                            this.request(
                                format!("site:{}", site.name),
                                Cmd::TestSite {
                                    name: site.name,
                                    url: site.url,
                                },
                            );
                        }
                        cx.notify();
                    })),
            )
            .into_any_element();

        let test_label = self.say("点击测试", "Test").to_string();
        let grid = div().w_full().flex().flex_row().flex_wrap().gap_2().children(
            sites.iter().map(|site| {
                let name = site.name.clone();
                let url = site.url.clone();
                let icon = site.icon.clone();
                let uid = site.uid.clone();
                let click_name = name.clone();
                let click_url = url.clone();
                let remove_uid = uid.clone();
                let edit_uid = uid.clone();
                let edit_name = name.clone();
                let edit_url = url.clone();
                let edit_icon = icon.clone();
                let result = self.sites.get(&name).cloned();
                let site_busy = self.busy(&format!("site:{name}"));
                let monogram = site_monogram(&name);
                let test_label = test_label.clone();

                let badge = if site_busy {
                    motion::spinning_icon(
                        SharedString::from(format!("site-spin-{uid}")),
                        IconName::RefreshCw,
                        accent(cx),
                    )
                } else if let Some(text) = result {
                    let parsed = parse_site_delay(&text);
                    let color = delay_color(parsed, cx);
                    let display = localize_site_result(&text, english);
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(999.))
                        .bg(color.opacity(0.14))
                        .text_size(px(11.))
                        .font_medium()
                        .text_color(color)
                        .child(display)
                        .into_any_element()
                } else {
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(999.))
                        .bg(well_bg(cx))
                        .text_size(px(11.))
                        .text_color(subtle(cx))
                        .child(test_label)
                        .into_any_element()
                };

                v_flex()
                    .id(SharedString::from(format!("home-site-tile-{uid}")))
                    .flex_1()
                    .min_w(px(96.))
                    .min_h(px(84.))
                    .overflow_hidden()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .px(px(8.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(well_bg(cx).opacity(0.6))
                    .border_1()
                    .border_color(line(cx))
                    .cursor_pointer()
                    .hover(|s| s.bg(hover_bg(cx)).border_color(line_strong(cx)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if this.marked("test-edit") {
                                return;
                            }
                            this.request(
                                format!("site:{click_name}"),
                                Cmd::TestSite {
                                    name: click_name.clone(),
                                    url: click_url.clone(),
                                },
                            );
                            cx.notify();
                        }),
                    )
                    .child(test_icon_view(&icon, cx).unwrap_or_else(|| {
                        div()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(warning_color().opacity(0.15))
                            .text_xs()
                            .font_semibold()
                            .text_color(warning_color())
                            .child(monogram)
                            .into_any_element()
                    }))
                    .child(
                        div()
                            .max_w_full()
                            .text_xs()
                            .font_semibold()
                            .text_color(ink(cx))
                            .text_ellipsis()
                            .child(name),
                    )
                    .child(badge)
                    .when(editing, |tile| {
                        tile.child(
                            h_flex()
                                .gap_1()
                                .pt(px(2.))
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "site-edit-{edit_uid}"
                                    )))
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Pencil)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        set_home_input(&this.test_name, &edit_name, window, cx);
                                        set_home_input(&this.test_url, &edit_url, window, cx);
                                        set_home_input(&this.test_icon, &edit_icon, window, cx);
                                        this.set_mark("test-edit-uid", edit_uid.clone());
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "site-del-{remove_uid}"
                                    )))
                                    .xsmall()
                                    .danger()
                                    .icon(IconName::Trash)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let mut tests = this.website_tests();
                                        tests.retain(|item| item.uid != remove_uid);
                                        if this.mark_text("test-edit-uid") == remove_uid {
                                            this.set_mark("test-edit-uid", "");
                                        }
                                        this.request("tests", Cmd::SaveTests(tests));
                                        cx.notify();
                                    })),
                                ),
                        )
                    })
            }),
        );

        let mut body = v_flex().w_full().min_h(px(0.)).gap_3().child(
            div()
                .w_full()
                .max_h(px(260.))
                .overflow_y_scrollbar()
                .id("home-site-tests")
                .child(grid),
        );

        if editing {
            let saving = !self.mark_text("test-edit-uid").is_empty();
            body = body.child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .p(px(10.))
                    .rounded(px(10.))
                    .bg(well_bg(cx).opacity(0.72))
                    .border_1()
                    .border_color(line(cx))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w(px(0.))
                            .gap_2()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(muted(cx))
                                            .child(self.say("名称", "Name")),
                                    )
                                    .child(Input::new(&self.test_name).small()),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(muted(cx))
                                            .child(self.say("图标 (可选)", "Icon (optional)")),
                                    )
                                    .child(Input::new(&self.test_icon).small()),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(muted(cx))
                                    .child(self.say("测试地址", "URL")),
                            )
                            .child(Input::new(&self.test_url).small()),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .when(saving, |row| {
                                row.child(
                                    Button::new("site-cancel-edit")
                                        .xsmall()
                                        .ghost()
                                        .label(self.say("取消编辑", "Cancel"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.set_mark("test-edit-uid", "");
                                            set_home_input(&this.test_name, "", window, cx);
                                            set_home_input(&this.test_url, "", window, cx);
                                            set_home_input(&this.test_icon, "", window, cx);
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("site-add")
                                    .xsmall()
                                    .primary()
                                    .icon(if saving { IconName::Check } else { IconName::Plus })
                                    .label(if saving {
                                        self.say("保存修改", "Save")
                                    } else {
                                        self.say("添加网站", "Add Site")
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let name = this.test_name.read(cx).value().trim().to_string();
                                        let url = this.test_url.read(cx).value().trim().to_string();
                                        let icon = this.test_icon.read(cx).value().trim().to_string();
                                        if name.is_empty() {
                                            this.toast(false, this.say("请输入名称", "Enter a name"));
                                        } else if !(url.starts_with("http://")
                                            || url.starts_with("https://"))
                                        {
                                            this.toast(
                                                false,
                                                this.say("请输入有效的测试链接", "Enter a valid test URL"),
                                            );
                                        } else {
                                            let editing_uid = this.mark_text("test-edit-uid");
                                            let mut tests = this.website_tests();
                                            if editing_uid.is_empty() {
                                                let uid = format!(
                                                    "{name}-{}",
                                                    SystemTime::now()
                                                        .duration_since(UNIX_EPOCH)
                                                        .map(|item| item.as_millis())
                                                        .unwrap_or(0)
                                                );
                                                tests.push(TestSite { uid, name, url, icon });
                                            } else if let Some(item) =
                                                tests.iter_mut().find(|item| item.uid == editing_uid)
                                            {
                                                item.name = name;
                                                item.url = url;
                                                item.icon = icon;
                                            } else {
                                                tests.push(TestSite {
                                                    uid: editing_uid,
                                                    name,
                                                    url,
                                                    icon,
                                                });
                                            }
                                            this.set_mark("test-edit-uid", "");
                                            set_home_input(&this.test_name, "", window, cx);
                                            set_home_input(&this.test_url, "", window, cx);
                                            set_home_input(&this.test_icon, "", window, cx);
                                            this.request("tests", Cmd::SaveTests(tests));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        self.slot(icon_card(
            cx,
            IconName::Zap,
            warning_color(),
            self.say("网站测试", "Website Tests"),
            Some(action),
            body,
            None,
            true,
        ))
    }

    fn website_tests(&self) -> Vec<TestSite> {
        if self.snap.verge.test_list_set {
            self.snap.verge.test_list.clone()
        } else {
            [
                "Apple|https://www.apple.com",
                "GitHub|https://www.github.com",
                "Google|https://www.google.com",
                "YouTube|https://www.youtube.com",
            ]
            .into_iter()
            .map(|item| {
                let (name, url) = item.split_once('|').unwrap_or(("", ""));
                TestSite {
                    uid: name.into(),
                    name: name.into(),
                    url: url.into(),
                    icon: String::new(),
                }
            })
            .collect()
        }
    }

    // ── IP Info Card ─────────────────────────────────────────────────────────

    fn ip_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.touch_ip();
        let info = self.ip.clone();
        let loading = self.busy("ip") && info.is_none();
        let sky: Hsla = rgb(0x0EA5E9).into();

        let action = Button::new("refresh-ip")
            .ghost()
            .xsmall()
            .icon(IconName::RefreshCw)
            .loading(self.busy("ip"))
            .label(self.say("刷新", "Refresh"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_mark("ip-at", unix_now().to_string());
                this.request("ip", Cmd::RefreshIp);
                cx.notify();
            }))
            .into_any_element();

        let body = if loading {
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(skeleton_line("ip-skel-country", 130.0, 18.0))
                        .child(skeleton_line("ip-skel-code", 34.0, 18.0)),
                )
                .child(skeleton_line("ip-skel-addr", 240.0, 30.0))
                .children((0..5).map(|idx| {
                    h_flex()
                        .w_full()
                        .h(px(24.))
                        .items_center()
                        .justify_between()
                        .child(skeleton_line(
                            SharedString::from(format!("ip-skel-k-{idx}")),
                            56.0,
                            12.0,
                        ))
                        .child(skeleton_line(
                            SharedString::from(format!("ip-skel-v-{idx}")),
                            128.0,
                            12.0,
                        ))
                }))
                .into_any_element()
        } else {
            let unknown = self.say("未知", "Unknown").to_string();
            let show = self.marked("ip-show");
            let text_of = |raw: &str| {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    unknown.clone()
                } else {
                    trimmed.to_string()
                }
            };
            let ip_raw = info.as_ref().map(|item| item.ip.trim()).unwrap_or("");
            let ip_text = if ip_raw.is_empty() {
                unknown.clone()
            } else if show {
                ip_raw.to_string()
            } else {
                "•••.•••.•••.•••".into()
            };
            let copy_ip = ip_raw.to_string();
            let country = info
                .as_ref()
                .map(|item| text_of(&item.country))
                .unwrap_or_else(|| unknown.clone());
            let country_code = info
                .as_ref()
                .map(|item| item.country_code.trim().to_ascii_uppercase())
                .unwrap_or_default();
            let asn_raw = info
                .as_ref()
                .map(|item| item.asn.trim().to_string())
                .unwrap_or_default();
            let asn = if asn_raw.is_empty() {
                self.say("暂无", "N/A").to_string()
            } else if asn_raw.to_ascii_uppercase().starts_with("AS") {
                asn_raw
            } else {
                format!("AS{asn_raw}")
            };
            let location = info
                .as_ref()
                .map(|item| format_location(&item.city, &item.region, &unknown))
                .unwrap_or_else(|| unknown.clone());
            let coords = info.as_ref().and_then(|item| match (item.longitude, item.latitude) {
                (Some(lon), Some(lat)) => {
                    if country_code.is_empty() {
                        Some(format!("{lon:.2}, {lat:.2}"))
                    } else {
                        Some(format!("{country_code} · {lon:.2}, {lat:.2}"))
                    }
                }
                _ => None,
            });

            let now = unix_now();
            let last = self.mark_text("ip-at").parse::<u64>().unwrap_or(0);
            let auto = self.marked("ip-auto");
            let auto_name = self.say("自动刷新", "Auto refresh");
            let auto_text = if !auto {
                auto_name.to_string()
            } else if last == 0 || now.saturating_sub(last) >= 300 {
                format!("{auto_name}...")
            } else {
                format!("{}s", 300 - now.saturating_sub(last))
            };
            let mono = cx.theme().mono_font_family.clone();

            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_sm()
                                .font_semibold()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(country),
                        )
                        .when(!country_code.is_empty(), |row| {
                            row.child(status_pill(country_code.clone(), sky))
                        }),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(well_bg(cx).opacity(0.75))
                        .border_1()
                        .border_color(line(cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .font_family(mono)
                                .text_xs()
                                .font_medium()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(ip_text),
                        )
                        .child(
                            h_flex()
                                .gap(px(2.))
                                .items_center()
                                .flex_shrink_0()
                                .child(
                                    Button::new("ip-toggle")
                                        .ghost()
                                        .xsmall()
                                        .icon(if show { IconName::EyeOff } else { IconName::Eye })
                                        .tooltip(if show {
                                            self.say("隐藏 IP", "Hide IP")
                                        } else {
                                            self.say("显示 IP", "Show IP")
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_mark("ip-show");
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("ip-copy")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Copy)
                                        .disabled(copy_ip.is_empty())
                                        .tooltip(self.say("复制 IP", "Copy IP"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !copy_ip.is_empty() {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    copy_ip.clone(),
                                                ));
                                                this.toast(
                                                    true,
                                                    this.say("已复制 IP 地址", "IP address copied"),
                                                );
                                                cx.notify();
                                            }
                                        })),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(1.))
                        .child(kv(cx, self.say("自治域", "ASN"), asn))
                        .child(kv(
                            cx,
                            self.say("服务商", "ISP"),
                            info.as_ref()
                                .map(|item| text_of(&item.isp))
                                .unwrap_or_else(|| unknown.clone()),
                        ))
                        .child(kv(
                            cx,
                            self.say("组织", "ORG"),
                            info.as_ref()
                                .map(|item| text_of(&item.org))
                                .unwrap_or_else(|| unknown.clone()),
                        ))
                        .child(kv(cx, self.say("位置", "Location"), location))
                        .child(kv(
                            cx,
                            self.say("时区", "Timezone"),
                            info.as_ref()
                                .map(|item| text_of(&item.timezone))
                                .unwrap_or_else(|| unknown.clone()),
                        )),
                )
                .child(
                    h_flex()
                        .w_full()
                        .min_w(px(0.))
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(line(cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(11.))
                                .text_color(subtle(cx))
                                .text_ellipsis()
                                .child(coords.unwrap_or_default()),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(muted(cx))
                                        .child(auto_name),
                                )
                                .when(auto, |row| {
                                    row.child(proto_badge(auto_text.clone(), cx))
                                })
                                .child(
                                    Switch::new("ip-auto").checked(auto).on_change(cx.listener(
                                        |this, on, _, cx| {
                                            this.set_mark("ip-auto", if *on { "1" } else { "0" });
                                            if *on {
                                                this.set_mark("ip-at", unix_now().to_string());
                                                this.request("ip", Cmd::RefreshIp);
                                            }
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                )
                .into_any_element()
        };

        self.slot(icon_card(
            cx,
            IconName::Globe,
            sky,
            self.say("IP 信息", "IP Information"),
            Some(action),
            body,
            None,
            true,
        ))
    }

    // ── Clash Info & System Info Cards ───────────────────────────────────────

    fn clash_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let verge = self.snap.verge.clone();
        let host = if verge.proxy_host.trim().is_empty() {
            "127.0.0.1".to_string()
        } else {
            verge.proxy_host.clone()
        };
        let body = v_flex()
            .w_full()
            .gap(px(2.))
            .child(kv(
                cx,
                self.say("内核版本", "Core Version"),
                if verge.version.is_empty() { "—".into() } else { verge.version },
            ))
            .child(kv(
                cx,
                self.say("系统代理地址", "System Proxy Address"),
                format!("{host}:{}", verge.mixed_port),
            ))
            .child(kv(
                cx,
                self.say("混合代理端口", "Mixed Port"),
                verge.mixed_port.to_string(),
            ))
            .child(kv(
                cx,
                self.say("规则数量", "Rules Count"),
                self.snap.rules.len().to_string(),
            ))
            .child(kv(
                cx,
                self.say("运行时间", "Uptime"),
                uptime_text(self.booted),
            ));

        self.slot(icon_card(
            cx,
            IconName::Cpu,
            rgb(0x6366F1).into(),
            self.say("Clash 信息", "Clash Info"),
            None,
            body,
            None,
            true,
        ))
    }

    fn system_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let launch = self.snap.verge.auto_launch;
        let (mode_label, mode_color) = if !self.snap.core_ok {
            (self.say("内核未运行", "Core Not Running"), danger_color())
        } else if self.snap.service_running && is_elevated() {
            (self.say("管理员 + 服务模式", "Admin + Service"), success_color())
        } else if self.snap.service_running {
            (self.say("服务模式", "Service Mode"), success_color())
        } else {
            (self.say("用户模式", "User Mode"), accent(cx))
        };
        let can_install = self.snap.core_ok && !self.snap.service_running;
        let launch_busy = self.busy("autolaunch");
        let launch_color = if launch { widgets::success_text(cx) } else { muted(cx) };
        let checking_update = self.update_busy || self.busy("check-update");
        let last_check = if self.snap.last_check.trim().is_empty() {
            "—".to_string()
        } else {
            self.snap.last_check.clone()
        };

        let action = Button::new("goto-settings")
            .ghost()
            .xsmall()
            .icon(IconName::Settings)
            .label(self.say("设置", "Settings"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.switch_page(Page::Settings);
                cx.notify();
            }))
            .into_any_element();

        let body = v_flex()
            .w_full()
            .min_w(px(0.))
            .gap(px(4.))
            .child(kv(
                cx,
                self.say("操作系统", "OS Info"),
                format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            ))
            .child(
                h_flex()
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(28.))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(self.say("开机自启", "Auto Launch")),
                    )
                    .child(
                        h_flex()
                            .id("home-autolaunch-pill")
                            .flex_shrink_0()
                            .items_center()
                            .gap_1()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(999.))
                            .bg(launch_color.opacity(0.14))
                            .border_1()
                            .border_color(launch_color.opacity(0.28))
                            .text_xs()
                            .font_medium()
                            .text_color(launch_color)
                            .cursor_pointer()
                            .hover(move |s| s.bg(launch_color.opacity(0.22)))
                            .when(launch_busy, |pill| {
                                pill.child(motion::spinning_icon(
                                    "home-autolaunch-spin",
                                    IconName::RefreshCw,
                                    launch_color,
                                ))
                            })
                            .child(if launch {
                                self.say("已启用", "Enabled")
                            } else {
                                self.say("未启用", "Disabled")
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |app, _, _, cx| {
                                    app.request("autolaunch", Cmd::SetAutoLaunch(!launch));
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .id("home-running-mode-row")
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(28.))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(muted(cx))
                            .child(self.say("运行模式", "Running Mode")),
                    )
                    .child(
                        h_flex()
                            .min_w(px(0.))
                            .flex_wrap()
                            .justify_end()
                            .items_center()
                            .gap_1()
                            .when(can_install, |row| {
                                row.child(
                                    Button::new("home-sys-install-service")
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Shield)
                                        .loading(self.busy("service"))
                                        .label(self.say("安装服务", "Install Service"))
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.request("service", Cmd::InstallService);
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(status_pill(mode_label, mode_color)),
                    ),
            )
            .child(
                h_flex()
                    .id("home-check-update-row")
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(28.))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(hover_bg(cx)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|app, _, _, cx| {
                            app.request("check-update", Cmd::CheckUpdate);
                            cx.notify();
                        }),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(5.))
                            .child(if checking_update {
                                motion::spinning_icon(
                                    "home-update-spin",
                                    IconName::RefreshCw,
                                    accent(cx),
                                )
                            } else {
                                Icon::new(IconName::RefreshCw)
                                    .xsmall()
                                    .text_color(muted(cx))
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .child(self.say("最后检查更新", "Last Check Update")),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_right()
                            .text_ellipsis()
                            .text_xs()
                            .font_medium()
                            .text_color(ink(cx))
                            .child(last_check),
                    ),
            )
            .child(kv(
                cx,
                self.say("Verge 版本", "Verge Version"),
                concat!("v", env!("CARGO_PKG_VERSION")),
            ))
            .when(self.snap.service_installed && !self.snap.core_ok, |col| {
                col.child(
                    h_flex()
                        .pt(px(6.))
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("home-repair")
                                .xsmall()
                                .ghost()
                                .loading(self.busy("service"))
                                .label(self.say("修复服务", "Repair Service"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.request("service", Cmd::RepairService);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("home-sidecar")
                                .xsmall()
                                .primary()
                                .loading(self.busy("service"))
                                .label(self.say("继续使用 Sidecar", "Continue with Sidecar"))
                                .on_click(cx.listener(|app, _, _, cx| {
                                    app.request("service", Cmd::ContinueSidecar);
                                    cx.notify();
                                })),
                        ),
                )
            });

        self.slot(icon_card(
            cx,
            IconName::Monitor,
            rgb(0x10B981).into(),
            self.say("系统信息", "System Info"),
            Some(action),
            body,
            None,
            true,
        ))
    }

    // ── Home Settings Dialog ─────────────────────────────────────────────────

    fn home_card_draft(&self) -> String {
        let cards = &self.snap.verge.home_cards;
        let bit = |on: bool| if on { "1" } else { "0" };
        format!(
            "profile:{}|proxy:{}|network:{}|mode:{}|traffic:{}|test:{}|ip:{}|clashinfo:{}|systeminfo:{}",
            bit(cards.profile),
            bit(cards.proxy),
            bit(cards.network),
            bit(cards.mode),
            bit(cards.traffic),
            bit(cards.test),
            bit(cards.ip),
            bit(cards.clashinfo),
            bit(cards.systeminfo),
        )
    }

    fn home_cards_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let cards = draft_cards(&self.mark_text("home-draft"));
        let rows: Vec<AnyElement> = cards
            .into_iter()
            .map(|card| {
                let key = card.key;
                setting_row(
                    self.say(card.zh, card.en),
                    Switch::new(SharedString::from(format!("home-card-{key}")))
                        .checked(card.on)
                        .on_change(cx.listener(move |this, checked, _, cx| {
                            let mut next = draft_cards(&this.mark_text("home-draft"));
                            if let Some(item) = next.iter_mut().find(|item| item.key == key) {
                                item.on = *checked;
                            }
                            this.set_mark("home-draft", encode_draft(&next));
                            cx.notify();
                        })),
                    cx,
                )
            })
            .collect();

        let body = v_flex().w_full().gap(px(2.)).children(rows);
        let footer = h_flex()
            .gap_2()
            .child(
                Button::new("home-draft-cancel")
                    .ghost()
                    .small()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.set_mark("home-draft", "");
                        cx.notify();
                    })),
            )
            .child(
                Button::new("home-draft-save")
                    .primary()
                    .small()
                    .label(self.say("保存", "Save"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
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
                                this.send(Cmd::SetHomeCard {
                                    key: card.key.to_string(),
                                    on: card.on,
                                });
                            }
                        }
                        this.set_mark("home-draft", "");
                        cx.notify();
                    })),
            )
            .into_any_element();

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("home-draft", "");
            cx.notify();
        });
        modal_shell(
            "home-cards",
            380.0,
            460.0,
            self.say("首页设置", "Home Settings"),
            Some((IconName::SlidersHorizontal, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            Some(footer),
            cx,
        )
    }

    // ── Proxy Chain & Rule Anchoring Helpers ─────────────────────────────────

    fn home_group_mark_key(&self) -> String {
        self.snap
            .profiles
            .iter()
            .find(|item| item.current)
            .map(|item| format!("home-group:{}", item.uid))
            .unwrap_or_else(|| "home-group".to_string())
    }

    fn rule_entries(&self) -> Vec<RuleEntry> {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let mut match_target: Option<&str> = None;
        for rule in &self.snap.rules {
            *counts.entry(rule.proxy.as_str()).or_insert(0) += 1;
            if match_target.is_none() && rule.kind.eq_ignore_ascii_case("Match") {
                match_target = Some(rule.proxy.as_str());
            }
        }

        let mut anchored: Vec<RuleEntry> = self
            .snap
            .groups
            .iter()
            .filter(|group| is_selectable_group(group))
            .filter_map(|group| {
                let count = counts.get(group.name.as_str()).copied().unwrap_or(0);
                (count > 0).then(|| RuleEntry {
                    is_default: match_target == Some(group.name.as_str()),
                    rule_count: count,
                    group: group.clone(),
                })
            })
            .collect();

        if !anchored.is_empty() {
            anchored.sort_by(|a, b| {
                b.is_default
                    .cmp(&a.is_default)
                    .then_with(|| b.rule_count.cmp(&a.rule_count))
            });
            return anchored;
        }

        self.snap
            .groups
            .iter()
            .filter(|group| is_selectable_group(group))
            .cloned()
            .map(|group| RuleEntry {
                group,
                rule_count: 0,
                is_default: false,
            })
            .collect()
    }

    fn selected_entry_group(&self, entries: &[RuleEntry]) -> (String, Option<RuleEntry>) {
        if self.snap.verge.mode.eq_ignore_ascii_case("direct") {
            return ("DIRECT".to_string(), None);
        }
        if self.snap.verge.mode.eq_ignore_ascii_case("global") {
            let name = self
                .snap
                .groups
                .iter()
                .find(|g| g.name == "GLOBAL")
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "GLOBAL".into());
            return (name, None);
        }

        let scoped_key = self.home_group_mark_key();
        let saved = self.mark_text(&scoped_key);
        let fallback_saved = self.mark_text("home-group");
        for candidate in [saved.as_str(), fallback_saved.as_str()] {
            if !candidate.is_empty() {
                if let Some(entry) = entries.iter().find(|e| e.group.name == candidate) {
                    return (entry.group.name.clone(), Some(entry.clone()));
                }
            }
        }

        if let Some(first) = entries.first() {
            if first.rule_count > 0 {
                return (first.group.name.clone(), Some(first.clone()));
            }
        }

        const KEYS: [&str; 5] = ["auto", "select", "proxy", "节点选择", "自动选择"];
        if let Some(entry) = entries.iter().find(|entry| {
            let lower = entry.group.name.to_lowercase();
            KEYS.iter().any(|key| lower.contains(&key.to_lowercase()))
        }) {
            return (entry.group.name.clone(), Some(entry.clone()));
        }

        entries
            .first()
            .map(|entry| (entry.group.name.clone(), Some(entry.clone())))
            .unwrap_or_else(|| (String::new(), None))
    }

    fn resolve_chain(&self, entry: &ProxyGroup) -> Vec<ChainLevel> {
        let mut levels = Vec::new();
        let mut visited = HashSet::new();
        let mut current = Some(entry.clone());

        while let Some(group) = current {
            if !visited.insert(group.name.clone()) || levels.len() >= 8 {
                break;
            }
            let current_name = group.now.clone();
            let next = if current_name.is_empty() {
                None
            } else {
                self.snap
                    .groups
                    .iter()
                    .find(|candidate| {
                        candidate.name == current_name && is_selectable_group(candidate)
                    })
                    .cloned()
            };
            levels.push(ChainLevel { group, current_name });
            current = next;
        }
        levels
    }

    pub(crate) fn active_proxy_group(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("direct") {
            return String::new();
        }
        let entries = self.rule_entries();
        let (entry_name, _) = self.selected_entry_group(&entries);
        if let Some(entry_group) = self.snap.groups.iter().find(|g| g.name == entry_name) {
            if let Some(leaf) = self.resolve_chain(entry_group).last() {
                return leaf.group.name.clone();
            }
        }
        entry_name
    }

    pub(crate) fn group_test_url(&self, group: &str) -> String {
        self.snap
            .profiles
            .iter()
            .find(|item| item.current)
            .and_then(|item| item.latency_urls.get(group).cloned())
            .filter(|url| !url.trim().is_empty())
            .unwrap_or_else(|| self.snap.verge.latency_url.clone())
    }

    pub(crate) fn current_node_name(&self) -> String {
        if self.snap.verge.mode.eq_ignore_ascii_case("direct") {
            return String::new();
        }
        let entries = self.rule_entries();
        let (entry_name, _) = self.selected_entry_group(&entries);
        let Some(entry_group) = self.snap.groups.iter().find(|g| g.name == entry_name) else {
            return String::new();
        };
        self.resolve_chain(entry_group)
            .last()
            .map(|lvl| lvl.current_name.clone())
            .unwrap_or_default()
    }

    fn sort_nodes(&self, nodes: &[ProxyNode]) -> Vec<ProxyNode> {
        let mut nodes = nodes.to_vec();
        match self.mark_text("proxy-sort").as_str() {
            "2" => nodes.sort_by(|left, right| {
                left.name.to_lowercase().cmp(&right.name.to_lowercase())
            }),
            "1" => nodes.sort_by(|left, right| {
                let rank = |name: &str| {
                    self.delay_of(name)
                        .filter(|value| *value > 0)
                        .unwrap_or(i64::MAX)
                };
                rank(&left.name)
                    .cmp(&rank(&right.name))
                    .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            }),
            _ => {}
        }
        nodes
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
struct RuleEntry {
    group: ProxyGroup,
    rule_count: usize,
    is_default: bool,
}

#[derive(Clone, Debug)]
struct ChainLevel {
    group: ProxyGroup,
    current_name: String,
}

#[derive(Clone, Debug)]
struct HomeMenuOption {
    name: String,
    subtitle: Option<String>,
    delay: Option<i64>,
    pinned: bool,
    is_default: bool,
    rule_count: usize,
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

fn is_selectable_group(group: &ProxyGroup) -> bool {
    SELECTABLE_GROUP_TYPES.contains(&group.kind.as_str())
}

fn is_builtin_direct(name: &str) -> bool {
    matches!(
        name,
        "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "PASS-RULE" | "COMPATIBLE"
    )
}

fn signal_indicator(active: bool, delay: Option<i64>, cx: &gpui_kit::App) -> (IconName, Hsla) {
    if !active {
        return (IconName::WifiOff, muted(cx));
    }
    match delay {
        None => (IconName::WifiOff, muted(cx)),
        Some(ms) if ms <= 0 || ms >= 500 => (IconName::SignalZero, danger_color()),
        Some(ms) if ms >= 300 => (IconName::SignalLow, rgb(0xF97316).into()),
        Some(ms) if ms >= 150 => (IconName::SignalMedium, warning_color()),
        Some(_) => (IconName::SignalHigh, success_color()),
    }
}

fn draft_cards(raw: &str) -> Vec<DraftCard> {
    const SPEC: &[(&str, &str, &str)] = &[
        ("profile", "订阅卡", "Profile Card"),
        ("proxy", "当前节点卡", "Current Node Card"),
        ("network", "网络设置卡", "Network Settings Card"),
        ("mode", "代理模式卡", "Proxy Mode Card"),
        ("traffic", "流量统计卡", "Traffic Stats Card"),
        ("test", "网站测试卡", "Website Tests Card"),
        ("ip", "IP 信息卡", "IP Information Card"),
        ("clashinfo", "Clash 信息卡", "Clash Info Card"),
        ("systeminfo", "系统信息卡", "System Info Card"),
    ];
    SPEC.iter()
        .map(|(key, zh, en)| DraftCard {
            key,
            zh,
            en,
            on: raw.split('|').any(|part| part == format!("{key}:1")),
        })
        .collect()
}

fn encode_draft(cards: &[DraftCard]) -> String {
    cards
        .iter()
        .map(|card| format!("{}:{}", card.key, if card.on { "1" } else { "0" }))
        .collect::<Vec<_>>()
        .join("|")
}

fn day_text(value: u64) -> String {
    let text = widgets::stamp(Some(value as i64));
    if text.len() >= 10 && text.as_bytes().get(4) == Some(&b'-') {
        text[..10].to_string()
    } else {
        text
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn source_host(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let rest = trimmed.split("://").nth(1).unwrap_or(trimmed);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

fn format_location(city: &str, region: &str, unknown: &str) -> String {
    let city = city.trim();
    let region = region.trim();
    match (city.is_empty(), region.is_empty()) {
        (false, false) if !city.eq_ignore_ascii_case(region) => format!("{city}, {region}"),
        (false, _) => city.to_string(),
        (true, false) => region.to_string(),
        (true, true) => unknown.to_string(),
    }
}

fn site_monogram(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into())
}

fn parse_site_delay(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if let Some(prefix) = trimmed.strip_suffix("ms") {
        if let Ok(ms) = prefix.trim().parse::<i64>() {
            return Some(ms);
        }
    }
    Some(0)
}

fn localize_site_result(text: &str, english: bool) -> String {
    if !english {
        return text.to_string();
    }
    if let Some(rest) = text.strip_prefix("失败") {
        let rest = rest.trim();
        if rest.is_empty() {
            "Failed".into()
        } else {
            format!("Failed {rest}")
        }
    } else {
        text.to_string()
    }
}

fn legend(color: impl Into<Hsla>, name: &str, cx: &gpui_kit::App) -> impl IntoElement {
    let color = color.into();
    h_flex()
        .items_center()
        .gap(px(5.))
        .child(div().w(px(8.)).h(px(8.)).rounded(px(999.)).bg(color))
        .child(div().text_size(px(11.)).text_color(muted(cx)).child(name.to_string()))
}

fn stat_tile(
    icon: IconName,
    name: &str,
    number: String,
    unit: String,
    color: impl Into<Hsla>,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let color = color.into();
    h_flex()
        .flex_1()
        .min_w(px(148.))
        .items_center()
        .gap_2()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(well_bg(cx).opacity(0.68))
        .border_1()
        .border_color(line(cx))
        .child(
            div()
                .w(px(28.))
                .h(px(28.))
                .rounded(px(8.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(color.opacity(0.14))
                .text_color(color)
                .child(Icon::new(icon).small()),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted(cx))
                        .text_ellipsis()
                        .child(name.to_string()),
                )
                .child(
                    h_flex()
                        .items_end()
                        .gap_1()
                        .child(div().text_sm().font_semibold().text_color(ink(cx)).child(number))
                        .when(!unit.is_empty(), |row| {
                            row.child(div().text_size(px(11.)).text_color(subtle(cx)).child(unit))
                        }),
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

fn set_home_input(
    input: &gpui_kit::Entity<gpui_kit::component::input::InputState>,
    value: &str,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    input.update(cx, |state, cx| state.set_value(value.to_string(), window, cx));
}

fn valid_cidrs(text: &str) -> bool {
    text.split([',', '\n', ';'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .all(valid_cidr)
}

fn valid_cidr(text: &str) -> bool {
    let Some((addr, prefix)) = text.rsplit_once('/') else {
        return false;
    };
    let Ok(prefix) = prefix.parse::<u8>() else {
        return false;
    };
    if addr.contains(':') {
        prefix <= 128 && valid_ipv6(addr)
    } else {
        prefix <= 32 && valid_ipv4(addr)
    }
}

fn valid_ipv4(text: &str) -> bool {
    let parts: Vec<_> = text.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|part| part.parse::<u8>().is_ok() && !(part.len() > 1 && part.starts_with('0')))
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
        if count >= 8 {
            return false;
        }
    } else if count != 8 {
        return false;
    }
    left.into_iter()
        .chain(right)
        .all(|group| (1..=4).contains(&group.len()) && group.chars().all(|ch| ch.is_ascii_hexdigit()))
}

fn test_icon_view(icon: &str, cx: &gpui_kit::App) -> Option<AnyElement> {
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
            gpui_kit::svg()
                .path(asset)
                .w(px(22.))
                .h(px(22.))
                .text_color(ink(cx))
                .into_any_element()
        } else {
            gpui_kit::img(asset).w(px(22.)).h(px(22.)).into_any_element()
        };
        return Some(
            div()
                .w(px(22.))
                .h(px(22.))
                .overflow_hidden()
                .flex_shrink_0()
                .child(picture)
                .into_any_element(),
        );
    }
    if icon.starts_with("http://") || icon.starts_with("https://") || icon.starts_with('<') {
        return None;
    }
    if icon.chars().count() > 4 {
        return None;
    }
    Some(div().text_sm().child(icon.to_string()).into_any_element())
}

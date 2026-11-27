use std::cmp::Reverse;
use std::collections::VecDeque;
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock};

use crate::app::{VergeApp, set_input};
use crate::model::{Cmd, ConnectionRow, Page};
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, TextSearch, accent, bytes, card_bg, danger_color, dark, hover_bg, info_color, ink, line,
    line_strong, muted, page_frame_fixed, proto_badge, speed, status_pill, subtle, success_color,
    warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Window, div, px, rgb,
};

#[cfg(target_os = "windows")]
const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MONO_FONT: &str = "monospace";

const DEFAULT_HIDDEN_COLUMNS: &[&str] = &["ulSpeed", "time", "source", "remoteDestination", "type"];

#[derive(Default)]
struct PausedConnStore {
    active: Vec<ConnectionRow>,
    closed: Vec<ConnectionRow>,
}

#[derive(Clone, Default)]
struct RulePolicyLookup {
    policy: Option<String>,
    has_no_resolve: bool,
}

type RulePolicyCacheEntry = ((String, String, String), RulePolicyLookup);

static PAUSED_CONNS: OnceLock<Mutex<PausedConnStore>> = OnceLock::new();
static RULE_MODAL_ROW: OnceLock<Mutex<Option<ConnectionRow>>> = OnceLock::new();
static RULE_POLICY_CACHE: OnceLock<Mutex<Option<RulePolicyCacheEntry>>> = OnceLock::new();

#[derive(Clone, Copy)]
struct VisibleColumn {
    id: &'static str,
    width: f32,
    right: bool,
    grow: bool,
    mono: bool,
}

fn conn_x_scroll() -> ScrollHandle {
    thread_local! {
        static HANDLE: ScrollHandle = ScrollHandle::new();
    }
    HANDLE.with(ScrollHandle::clone)
}

fn store_paused_conns(active: &[ConnectionRow], closed: &VecDeque<ConnectionRow>) {
    let lock = PAUSED_CONNS.get_or_init(|| Mutex::new(PausedConnStore::default()));
    if let Ok(mut guard) = lock.lock() {
        guard.active.clear();
        guard.active.extend(active.iter().cloned());
        guard.closed.clear();
        guard.closed.extend(closed.iter().cloned());
    }
}

fn clear_paused_conns() {
    if let Some(lock) = PAUSED_CONNS.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.active.clear();
            guard.closed.clear();
        }
    }
}

fn clear_paused_active() {
    if let Some(lock) = PAUSED_CONNS.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.active.clear();
        }
    }
}

fn clear_paused_closed() {
    if let Some(lock) = PAUSED_CONNS.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.closed.clear();
        }
    }
}

fn remove_paused_active(id: &str) {
    if let Some(lock) = PAUSED_CONNS.get() {
        if let Ok(mut guard) = lock.lock() {
            guard.active.retain(|row| row.id != id);
        }
    }
}

fn set_rule_modal_row(row: Option<ConnectionRow>) {
    let lock = RULE_MODAL_ROW.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = row;
    }
}

fn get_rule_modal_row() -> Option<ConnectionRow> {
    RULE_MODAL_ROW
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.clone())
}

fn clear_rule_policy_cache() {
    if let Some(lock) = RULE_POLICY_CACHE.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

fn peek_cached_connection_rule_policy(
    profile_uid: &str,
    rule_type: &str,
    target_value: &str,
) -> RulePolicyLookup {
    if profile_uid.is_empty() || rule_type.is_empty() || target_value.is_empty() {
        return RulePolicyLookup::default();
    }
    let Some(lock) = RULE_POLICY_CACHE.get() else {
        return RulePolicyLookup::default();
    };
    let Ok(guard) = lock.lock() else {
        return RulePolicyLookup::default();
    };
    let Some(((p_uid, r_type, t_val), val)) = guard.as_ref() else {
        return RulePolicyLookup::default();
    };
    if p_uid == profile_uid && r_type == rule_type && t_val == target_value {
        val.clone()
    } else {
        RulePolicyLookup::default()
    }
}

fn cached_connection_rule_policy(
    profile_uid: &str,
    rules_uid: &str,
    rule_type: &str,
    target_value: &str,
) -> RulePolicyLookup {
    if profile_uid.is_empty() || rule_type.is_empty() || target_value.is_empty() {
        return RulePolicyLookup::default();
    }
    let key = (
        profile_uid.to_string(),
        rule_type.to_string(),
        target_value.to_string(),
    );
    let lock = RULE_POLICY_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((cached_key, cached_val)) = guard.as_ref() {
            if *cached_key == key {
                return cached_val.clone();
            }
        }
    }
    let policy = crate::store::find_connection_rule_policy(rule_type, target_value);
    let has_no_resolve = policy.is_some()
        && matches!(rule_type, "IP-CIDR" | "IP-CIDR6")
        && existing_rule_has_no_resolve(rules_uid, rule_type, target_value);
    let result = RulePolicyLookup {
        policy,
        has_no_resolve,
    };
    if let Ok(mut guard) = lock.lock() {
        *guard = Some((key, result.clone()));
    }
    result
}

fn existing_rule_has_no_resolve(rules_uid: &str, rule_type: &str, rule_value: &str) -> bool {
    if rules_uid.is_empty() {
        return false;
    }
    let path = crate::store::app_home()
        .join("profiles")
        .join(format!("{rules_uid}.yaml"));
    let Ok(body) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&body) else {
        return false;
    };
    let Some(map) = doc.as_mapping() else {
        return false;
    };
    for key in ["prepend", "append"] {
        let Some(seq) = map
            .get(serde_yaml_ng::Value::String(key.into()))
            .and_then(serde_yaml_ng::Value::as_sequence)
        else {
            continue;
        };
        for item in seq {
            let Some(raw) = item.as_str() else { continue };
            let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
            if parts.len() == 4
                && parts[0] == rule_type
                && parts[1] == rule_value
                && parts[3] == "no-resolve"
            {
                return true;
            }
        }
    }
    false
}

impl VergeApp {
    pub(crate) fn connections_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.ensure_conn_columns();
        self.ensure_conn_rule_subscription(window, cx);

        let table = self.marked("conn-table");
        let paused = self.marked("conn-paused");
        let closed_tab = self.mark_text("conn-tab") == "closed";
        let selected_id = self.mark_text("conn-detail");
        let rule_dialog_open = self.marked("conn-rule-open");
        let cols_modal_open = table && self.marked("conn-cols");

        if !rule_dialog_open {
            clear_rule_policy_cache();
            set_rule_modal_row(None);
        }

        let search = self.text_search("conn", &self.conn_query);
        let invalid_regex = search.invalid();
        let has_query = !self.conn_query.is_empty();
        let net_filter = self.mark_text("conn-net");
        let sort_mark = self.mark_text("conn-sort");
        let order_mark = self.mark_text("conn-order");

        // Compute counts, filtered/sorted top-300 rows, and detail match in a single pass.
        let (active_len, closed_len, total_matched, shown, detail) = if paused {
            let lock = PAUSED_CONNS.get_or_init(|| Mutex::new(PausedConnStore::default()));
            if let Ok(guard) = lock.lock() {
                let active_refs: Vec<&ConnectionRow> = guard.active.iter().collect();
                let closed_refs: Vec<&ConnectionRow> = guard.closed.iter().collect();
                let source = if closed_tab { &closed_refs } else { &active_refs };
                let (matched_len, shown) =
                    select_connections(source, &search, &net_filter, table, &sort_mark, &order_mark);
                let detail = find_detail(&selected_id, closed_tab, &active_refs, &closed_refs);
                (active_refs.len(), closed_refs.len(), matched_len, shown, detail)
            } else {
                (0, 0, 0, Vec::new(), None)
            }
        } else {
            let active_refs: Vec<&ConnectionRow> = self.snap.connections.iter().collect();
            let closed_refs: Vec<&ConnectionRow> = self.closed.iter().collect();
            let source = if closed_tab { &closed_refs } else { &active_refs };
            let (matched_len, shown) =
                select_connections(source, &search, &net_filter, table, &sort_mark, &order_mark);
            let detail = find_detail(&selected_id, closed_tab, &active_refs, &closed_refs);
            (active_refs.len(), closed_refs.len(), matched_len, shown, detail)
        };

        let has_rows = total_matched > 0;
        let hidden = total_matched.saturating_sub(300);

        let pause_label = if paused {
            self.say("继续", "Resume")
        } else {
            self.say("暂停", "Pause")
        };
        let mut pause_btn = Button::new("conn-pause")
            .small()
            .icon(if paused { IconName::Play } else { IconName::Pause })
            .label(pause_label);
        pause_btn = if paused {
            pause_btn.primary()
        } else {
            pause_btn.ghost()
        };
        let pause_btn = pause_btn.on_click(cx.listener(|this, _, _, cx| {
            if this.marked("conn-paused") {
                this.set_mark("conn-paused", "0");
                clear_paused_conns();
            } else {
                store_paused_conns(&this.snap.connections, &this.closed);
                this.set_mark("conn-paused", "1");
            }
            cx.notify();
        }));

        let view_tabs = widgets::segmented_tabs(
            "conn-view-tabs",
            vec![self.say("列表", "List").into(), self.say("表格", "Table").into()],
            if table { 1 } else { 0 },
            cx.listener(|this, idx: &usize, _, cx| {
                let next_table = *idx == 1;
                this.set_mark("conn-table", if next_table { "1" } else { "0" });
                if !next_table {
                    this.set_mark("conn-cols", "0");
                }
                cx.notify();
            }),
        );

        let actions = h_flex()
            .gap_2()
            .items_center()
            .child(traffic_pill(
                cx,
                IconName::ArrowDown,
                accent(cx),
                bytes(self.snap.download_total),
            ))
            .child(traffic_pill(
                cx,
                IconName::ArrowUp,
                warning_color(),
                bytes(self.snap.upload_total),
            ))
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(motion::pulsing_dot(
                        "conn-live-dot",
                        if paused {
                            warning_color()
                        } else if self.snap.core_ok {
                            success_color()
                        } else {
                            subtle(cx)
                        },
                        !paused && self.snap.core_ok,
                    ))
                    .child(pause_btn),
            )
            .child(view_tabs)
            .child(
                Button::new("close-all")
                    .danger()
                    .small()
                    .icon(IconName::CircleX)
                    .loading(self.busy("conn-all"))
                    .label(self.say("关闭全部", "Close All"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request("conn-all", Cmd::CloseAllConnections);
                        if this.marked("conn-paused") {
                            clear_paused_active();
                        }
                        if this.mark_text("conn-tab") != "closed" {
                            this.set_mark("conn-detail", "");
                        }
                        cx.notify();
                    })),
            );

        let active_label = format!("{} ({active_len})", self.say("活跃", "Active"));
        let closed_label = format!("{} ({closed_len})", self.say("已关闭", "Closed"));
        let tab_switch = widgets::segmented_tabs(
            "conn-tab-tabs",
            vec![active_label.into(), closed_label.into()],
            if closed_tab { 1 } else { 0 },
            cx.listener(|this, idx: &usize, _, cx| {
                let next = if *idx == 1 { "closed" } else { "" };
                if this.mark_text("conn-tab") == next {
                    return;
                }
                this.set_mark("conn-tab", next);
                this.set_mark("conn-detail", "");
                this.set_mark("conn-cols", "0");
                cx.notify();
            }),
        );

        let net_pills = h_flex()
            .gap(px(4.))
            .items_center()
            .child(self.conn_net_pill("all", "", self.say("全部", "All"), accent(cx), cx))
            .child(self.conn_net_pill("tcp", "tcp", "TCP", info_color(), cx))
            .child(self.conn_net_pill("udp", "udp", "UDP", warning_color(), cx));

        let mut toolbar = h_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(tab_switch)
            .child(net_pills)
            .child(
                div().flex_1().min_w(px(180.)).child(
                    Input::new(&self.conn_input)
                        .small()
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(subtle(cx)))
                        .when(has_query, |input| {
                            input.suffix(
                                Button::new("conn-search-clear")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .tooltip(self.say("清空搜索", "Clear search"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        set_input(&this.conn_input, "", window, cx);
                                        this.conn_query.clear();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
            )
            .child(self.conn_search_tools(invalid_regex, cx));

        if !table {
            toolbar = toolbar.child(self.order_button(cx));
        } else {
            toolbar = toolbar.child(self.column_button(cx));
        }

        if closed_tab && (has_rows || closed_len > 0) {
            toolbar = toolbar.child(
                Button::new("clear-closed")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Trash)
                    .label(self.say("清除", "Clear"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.closed.clear();
                        if this.marked("conn-paused") {
                            clear_paused_closed();
                        }
                        this.set_mark("conn-detail", "");
                        cx.notify();
                    })),
            );
        }

        let content: AnyElement = if !self.snap.core_ok && !has_rows && !closed_tab {
            let open_logs = Button::new("conn-open-logs")
                .primary()
                .small()
                .label(self.say("查看日志", "Open Logs"))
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
                        "核心启动后，实时连接与流量监控将在此显示",
                        "Active connections and traffic details will appear once the core is running.",
                    ),
                    Some(open_logs),
                ))
                .into_any_element()
        } else if shown.is_empty() {
            let searching = !self.conn_query.trim().is_empty() || !net_filter.is_empty();
            let title = if searching {
                self.say("没有匹配的连接", "No Matching Connections")
            } else if closed_tab {
                self.say("暂无已关闭连接", "No Closed Connections")
            } else {
                self.say("暂无活跃连接", "No Active Connections")
            };
            let subtitle = if searching {
                self.say(
                    "尝试调整搜索关键词或协议筛选条件",
                    "Try adjusting your search query or network filter.",
                )
            } else if closed_tab {
                self.say(
                    "断开的历史连接会暂存在此以便排查",
                    "Recently closed connections will be recorded here for inspection.",
                )
            } else {
                self.say(
                    "当应用通过代理发起网络请求时将实时显示",
                    "Network requests routed through the proxy will appear here in real time.",
                )
            };
            let reset_btn = if searching {
                Some(
                    Button::new("conn-clear-filter")
                        .small()
                        .ghost()
                        .label(self.say("重置筛选", "Clear Filter"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.set_mark("conn-net", "");
                            set_input(&this.conn_input, "", window, cx);
                            this.conn_query.clear();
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
                .child(widgets::empty_state(cx, IconName::Globe, title, subtitle, reset_btn))
                .into_any_element()
        } else if table {
            self.connection_table(shown, &selected_id, closed_tab, hidden, total_matched, cx)
        } else {
            self.connection_list(shown, &selected_id, closed_tab, hidden, total_matched, cx)
        };

        let body = v_flex()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .gap_2()
            .overflow_hidden()
            .child(toolbar)
            .child(content);

        let cols_modal = if cols_modal_open {
            Some(self.column_modal(cx))
        } else {
            None
        };
        let detail_fallback = detail.as_ref().map(|(row, _)| row.clone());
        let detail_drawer = detail.map(|(row, is_active)| self.connection_drawer(row, is_active, cx));
        let rule_modal = if rule_dialog_open {
            self.connection_rule_modal(detail_fallback, cx)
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
                self.say("连接", "Connections"),
                actions,
                body,
            ))
            .children(cols_modal)
            .children(detail_drawer)
            .children(rule_modal)
    }

    fn conn_net_pill(
        &self,
        id: &'static str,
        value: &'static str,
        label: &str,
        color: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.mark_text("conn-net") == value;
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
            .id(SharedString::from(format!("conn-net-{id}")))
            .px(px(9.))
            .py(px(4.))
            .items_center()
            .rounded(px(999.))
            .cursor_pointer()
            .border_1()
            .bg(pill_bg)
            .border_color(pill_border)
            .hover(move |s| s.bg(pill_hover_bg).border_color(pill_hover_border))
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(if selected { color } else { ink(cx) })
                    .child(label.to_string()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.set_mark("conn-net", next_value.clone());
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    fn conn_search_tools(&mut self, invalid: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut row = h_flex().gap_1().items_center();
        for (flag, zh, en) in [("case", "Aa", "Aa"), ("word", "全字", "Word"), ("regex", ".*", ".*")]
        {
            let on = self.marked(&format!("conn-{flag}"));
            let key = format!("conn-{flag}");
            let label = self.say(zh, en).to_string();
            let tip = match flag {
                "case" => self.say("区分大小写", "Match Case"),
                "word" => self.say("全字匹配", "Match Whole Word"),
                _ => self.say("正则表达式", "Use Regular Expression"),
            };
            let mut button = Button::new(SharedString::from(format!("search-conn-{flag}")))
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

    fn ensure_conn_rule_subscription(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("conn-rule-sub") {
            return;
        }
        self.set_mark("conn-rule-sub", "1");
        cx.subscribe_in(&self.conn_rule_input, window, |_this, _state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
    }

    fn order_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = match self.mark_text("conn-order").as_str() {
            "down" => self.say("按下载量", "Downloaded"),
            "up" => self.say("按上传量", "Uploaded"),
            "dlSpeed" => self.say("按下载速度", "DL Speed"),
            _ => self.say("默认排序", "Default"),
        };
        Button::new("conn-order")
            .xsmall()
            .ghost()
            .icon(IconName::ArrowUpDown)
            .label(label)
            .on_click(cx.listener(|this, _, _, cx| {
                let next = match this.mark_text("conn-order").as_str() {
                    "" => "down",
                    "down" => "up",
                    "up" => "dlSpeed",
                    _ => "",
                };
                this.set_mark("conn-order", next);
                cx.notify();
            }))
    }

    fn ensure_conn_columns(&mut self) {
        if self.marked("conn-cols-ready") {
            return;
        }
        match crate::store::load_connection_columns() {
            Some((order, hidden)) => {
                if !order.is_empty() {
                    self.set_mark("conn-col-order", order);
                }
                for id in hidden.split(',') {
                    if !id.is_empty() {
                        self.set_mark(format!("conn-hide-{id}"), "1");
                    }
                }
            }
            None => {
                for id in DEFAULT_HIDDEN_COLUMNS {
                    self.set_mark(format!("conn-hide-{id}"), "1");
                }
            }
        }
        self.set_mark("conn-cols-ready", "1");
    }

    fn persist_conn_columns(&self) {
        let hidden = Self::default_columns()
            .into_iter()
            .filter(|id| self.marked(&format!("conn-hide-{id}")))
            .collect::<Vec<_>>()
            .join(",");
        crate::store::save_connection_columns(&self.mark_text("conn-col-order"), &hidden);
    }

    fn default_columns() -> [&'static str; 12] {
        [
            "host",
            "chains",
            "rule",
            "process",
            "download",
            "upload",
            "dlSpeed",
            "ulSpeed",
            "time",
            "source",
            "remoteDestination",
            "type",
        ]
    }

    fn column_ids(&self) -> Vec<&'static str> {
        let defaults = Self::default_columns();
        let raw = self.mark_text("conn-col-order");
        let mut ids = Vec::new();
        for id in raw.split(',') {
            if let Some(found) = defaults.iter().copied().find(|item| *item == id) {
                if !ids.contains(&found) {
                    ids.push(found);
                }
            }
        }
        for id in defaults {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    fn visible_columns(&self) -> Vec<VisibleColumn> {
        self.column_ids()
            .into_iter()
            .filter(|id| !self.marked(&format!("conn-hide-{id}")))
            .map(|id| {
                let (width, right, grow) = Self::column_spec(id);
                let mono = matches!(
                    id,
                    "download" | "upload" | "dlSpeed" | "ulSpeed" | "source" | "remoteDestination"
                );
                VisibleColumn {
                    id,
                    width,
                    right,
                    grow,
                    mono,
                }
            })
            .collect()
    }

    fn column_label(&self, id: &str) -> String {
        match id {
            "host" => self.say("主机", "Host").to_string(),
            "download" => self.say("下载量", "Downloaded").to_string(),
            "upload" => self.say("上传量", "Uploaded").to_string(),
            "dlSpeed" => self.say("下载速度", "Download Speed").to_string(),
            "ulSpeed" => self.say("上传速度", "Upload Speed").to_string(),
            "chains" => self.say("链路", "Chains").to_string(),
            "rule" => self.say("规则", "Rule").to_string(),
            "process" => self.say("进程", "Process").to_string(),
            "time" => self.say("连接时间", "Time").to_string(),
            "source" => self.say("源地址", "Source").to_string(),
            "remoteDestination" => self.say("目标地址", "Destination").to_string(),
            _ => self.say("类型", "Type").to_string(),
        }
    }

    fn column_spec(id: &str) -> (f32, bool, bool) {
        match id {
            "host" => (144., false, true),
            "download" | "upload" | "dlSpeed" | "ulSpeed" => (72., true, false),
            "chains" => (116., false, true),
            "rule" => (112., false, false),
            "process" => (92., false, false),
            "time" => (82., true, false),
            "source" | "remoteDestination" => (132., false, false),
            _ => (90., false, false),
        }
    }

    fn move_column(&mut self, id: &str, up: bool) {
        let mut ids = self.column_ids();
        let Some(index) = ids.iter().position(|item| *item == id) else {
            return;
        };
        let target = if up {
            index.saturating_sub(1)
        } else {
            (index + 1).min(ids.len().saturating_sub(1))
        };
        if target != index {
            ids.swap(index, target);
        }
        self.set_mark("conn-col-order", ids.join(","));
        self.persist_conn_columns();
    }

    fn column_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.marked("conn-cols");
        let mut button = Button::new("conn-cols")
            .xsmall()
            .icon(IconName::Columns3)
            .label(self.say("列设置", "Columns"));
        button = if open { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(|this, _, _, cx| {
            this.toggle_mark("conn-cols");
            cx.notify();
        }))
    }

    fn column_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ids = self.column_ids();
        let last_idx = ids.len().saturating_sub(1);
        let rows: Vec<AnyElement> = ids
            .into_iter()
            .enumerate()
            .map(|(index, id)| {
                let label = self.column_label(id);
                let hidden = self.marked(&format!("conn-hide-{id}"));
                let key = id.to_string();
                let up_id = id.to_string();
                let down_id = id.to_string();
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(well_bg(cx).opacity(0.65))
                    .border_1()
                    .border_color(line(cx))
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                Button::new(SharedString::from(format!("col-up-{id}")))
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::ChevronUp)
                                    .disabled(index == 0)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.move_column(&up_id, true);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("col-down-{id}")))
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::ChevronDown)
                                    .disabled(index == last_idx)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.move_column(&down_id, false);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .pl(px(4.))
                                    .text_xs()
                                    .font_medium()
                                    .text_color(if hidden { muted(cx) } else { ink(cx) })
                                    .child(label),
                            ),
                    )
                    .child(
                        Switch::new(SharedString::from(format!("toggle-col-{id}")))
                            .checked(!hidden)
                            .on_change(cx.listener(move |this, visible: &bool, _, cx| {
                                this.set_mark(
                                    format!("conn-hide-{key}"),
                                    if *visible { "0" } else { "1" },
                                );
                                this.persist_conn_columns();
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let body = v_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say(
                        "切换列的显示状态，或使用上下箭头调整表格列顺序：",
                        "Toggle visibility or reorder columns in table view:",
                    )),
            )
            .child(v_flex().w_full().gap(px(6.)).children(rows));

        let footer = Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new("conn-cols-reset")
                        .small()
                        .ghost()
                        .label(self.say("重置默认", "Reset Default"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.marks.retain(|key, _| !key.starts_with("conn-hide-"));
                            for id in DEFAULT_HIDDEN_COLUMNS {
                                this.set_mark(format!("conn-hide-{id}"), "1");
                            }
                            this.marks.remove("conn-col-order");
                            this.set_mark("conn-sort", "");
                            crate::store::save_connection_columns(
                                "",
                                &DEFAULT_HIDDEN_COLUMNS.join(","),
                            );
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("conn-cols-done")
                        .small()
                        .primary()
                        .label(self.say("完成", "Done"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("conn-cols", "0");
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("conn-cols", "0");
            cx.notify();
        });

        widgets::modal_shell(
            "conn-cols",
            440.0,
            440.0,
            self.say("列设置", "Column Settings"),
            Some((IconName::Columns3, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn forget_held(&mut self, id: &str) {
        if self.marked("conn-paused") {
            remove_paused_active(id);
        }
    }

    fn connection_table(
        &mut self,
        rows: Vec<ConnectionRow>,
        selected_id: &str,
        closed_tab: bool,
        hidden: usize,
        total_matched: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let visible_cols = self.visible_columns();
        let english = self.en();
        let head = self.connection_head(&visible_cols, closed_tab, cx);
        let mut lines = Vec::with_capacity(rows.len());
        for (idx, row) in rows.into_iter().enumerate() {
            let selected = !selected_id.is_empty() && row.id == selected_id;
            lines.push(self.connection_table_row(
                idx,
                row,
                &visible_cols,
                selected,
                closed_tab,
                english,
                cx,
            ));
        }

        let col_count = visible_cols.len() + usize::from(!closed_tab);
        let min_table_w = visible_cols.iter().map(|c| c.width).sum::<f32>()
            + if closed_tab { 0.0 } else { 28.0 }
            + (col_count.saturating_sub(1) as f32) * 10.0
            + 24.0;
        let x_handle = conn_x_scroll();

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
                    .relative()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .child(
                        div()
                            .id("conn-table-x")
                            .size_full()
                            .overflow_x_scroll()
                            .track_scroll(&x_handle)
                            .child(
                                v_flex()
                                    .w_full()
                                    .min_w(px(min_table_w))
                                    .h_full()
                                    .min_h(px(0.))
                                    .child(head)
                                    .child(
                                        div()
                                            .flex_1()
                                            .w_full()
                                            .min_h(px(0.))
                                            .overflow_y_scrollbar()
                                            .id("conn-table-scroll")
                                            .child(v_flex().w_full().children(lines)),
                                    ),
                            ),
                    )
                    .horizontal_scrollbar(&x_handle),
            )
            .when(hidden > 0, |this| {
                this.child(truncate_footer(
                    cx,
                    total_matched,
                    self.say("条连接，请使用搜索缩小范围", "connections. Use search to narrow down."),
                    self.say("仅显示前 300 / 共", "Showing first 300 of"),
                ))
            })
            .into_any_element()
    }

    fn connection_list(
        &mut self,
        rows: Vec<ConnectionRow>,
        selected_id: &str,
        closed_tab: bool,
        hidden: usize,
        total_matched: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut lines = Vec::with_capacity(rows.len());
        for (idx, row) in rows.into_iter().enumerate() {
            let selected = !selected_id.is_empty() && row.id == selected_id;
            lines.push(self.connection_item(idx, row, selected, closed_tab, cx));
        }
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
                    .id("conn-list-scroll")
                    .child(v_flex().w_full().children(lines)),
            )
            .when(hidden > 0, |this| {
                this.child(truncate_footer(
                    cx,
                    total_matched,
                    self.say("条连接，请使用搜索缩小范围", "connections. Use search to narrow down."),
                    self.say("仅显示前 300 / 共", "Showing first 300 of"),
                ))
            })
            .into_any_element()
    }

    fn connection_head(
        &mut self,
        visible_cols: &[VisibleColumn],
        closed_tab: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut head = h_flex()
            .w_full()
            .flex_none()
            .px(px(12.))
            .py(px(8.))
            .gap(px(10.))
            .items_center()
            .bg(well_bg(cx).opacity(0.7))
            .border_b_1()
            .border_color(line(cx))
            .text_color(muted(cx));
        for col in visible_cols {
            let label = self.column_label(col.id);
            head = head.child(self.sortable_head(col.id, &label, col.width, col.right, col.grow, cx));
        }
        if !closed_tab {
            head = head.child(div().w(px(28.)).flex_none());
        }
        head.into_any_element()
    }

    fn sortable_head(
        &mut self,
        field: &'static str,
        label: &str,
        width: f32,
        right: bool,
        grow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let raw = self.mark_text("conn-sort");
        let active = raw == field || raw.strip_prefix('-').is_some_and(|name| name == field);
        let text = self.sort_label(field, label);
        let mut cell = div()
            .text_xs()
            .font_semibold()
            .text_ellipsis()
            .text_color(if active { accent(cx) } else { muted(cx) })
            .hover(|s| s.text_color(ink(cx)))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    let raw = this.mark_text("conn-sort");
                    let next = if raw == field {
                        format!("-{field}")
                    } else if raw.strip_prefix('-').is_some_and(|name| name == field) {
                        String::new()
                    } else {
                        field.to_string()
                    };
                    this.set_mark("conn-sort", next);
                    cx.notify();
                }),
            );
        cell = if grow {
            cell.flex_1().min_w(px(width))
        } else {
            cell.w(px(width)).flex_none()
        };
        if right {
            cell = cell.text_right();
        }
        cell.child(text).into_any_element()
    }

    fn sort_label(&self, field: &str, label: &str) -> String {
        let raw = self.mark_text("conn-sort");
        if raw == field {
            format!("{label} ▲")
        } else if raw.strip_prefix('-').is_some_and(|name| name == field) {
            format!("{label} ▼")
        } else {
            label.to_string()
        }
    }

    fn connection_table_row(
        &mut self,
        idx: usize,
        row: ConnectionRow,
        visible_cols: &[VisibleColumn],
        selected: bool,
        closed_tab: bool,
        english: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = row.id.clone();
        let close_id = row.id.clone();
        let selected_bg = accent(cx).opacity(if dark(cx) { 0.14 } else { 0.08 });
        let row_hover = if selected { selected_bg } else { hover_bg(cx) };
        let mut line_el = h_flex()
            .w_full()
            .px(px(12.))
            .py(px(8.))
            .gap(px(10.))
            .items_center()
            .border_b_1()
            .border_color(line(cx).opacity(0.65))
            .when(selected, |s| s.bg(selected_bg))
            .hover(move |s| s.bg(row_hover))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.set_mark("conn-detail", id.clone());
                    cx.notify();
                }),
            );

        for col in visible_cols {
            let value = match col.id {
                "host" => dash(&row.host),
                "download" => bytes(row.download),
                "upload" => bytes(row.upload),
                "dlSpeed" => speed(row.download_speed),
                "ulSpeed" => speed(row.upload_speed),
                "chains" => dash(&display_chains(&row.chains)),
                "rule" => dash(&row.rule),
                "process" => dash(&row.process),
                "time" => relative_time(&row.start, english),
                "source" => dash(&row.source),
                "remoteDestination" => dash(&row.destination),
                _ => dash(&type_label(&row)),
            };
            let color = match col.id {
                "host" => ink(cx),
                "dlSpeed" if row.download_speed > 0 => accent(cx),
                "ulSpeed" if row.upload_speed > 0 => warning_color(),
                "download" | "upload" => ink(cx),
                "rule" if !row.rule.is_empty() => conn_rule_color(&row.rule, cx),
                "chains" if !row.chains.is_empty() => accent(cx),
                _ => muted(cx),
            };
            line_el = line_el.child(conn_cell(
                value, col.width, col.right, col.grow, col.mono, color,
            ));
        }

        if !closed_tab {
            let tip = self.say("关闭连接", "Close Connection");
            line_el = line_el.child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Button::new(SharedString::from(format!("tbl-close-{idx}-{close_id}")))
                            .xsmall()
                            .ghost()
                            .icon(IconName::X)
                            .tooltip(tip)
                            .loading(self.busy(&format!("conn:{close_id}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.mark_text("conn-detail") == close_id {
                                    this.set_mark("conn-detail", "");
                                }
                                this.forget_held(&close_id);
                                this.request(
                                    format!("conn:{close_id}"),
                                    Cmd::CloseConnection(close_id.clone()),
                                );
                                cx.notify();
                            })),
                    ),
            );
        }
        line_el.into_any_element()
    }

    fn connection_item(
        &mut self,
        idx: usize,
        row: ConnectionRow,
        selected: bool,
        closed_tab: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open_id = row.id.clone();
        let close_id = row.id.clone();
        let host = dash(&row.host);
        let chains = display_chains(&row.chains);
        let rel_time = relative_time(&row.start, self.en());
        let selected_bg = accent(cx).opacity(if dark(cx) { 0.14 } else { 0.08 });
        let row_hover = if selected { selected_bg } else { hover_bg(cx) };

        let mut chips = h_flex().flex_wrap().gap(px(5.)).items_center();
        if !row.network.is_empty() {
            let net_color = if row.network.eq_ignore_ascii_case("tcp") {
                info_color()
            } else if row.network.eq_ignore_ascii_case("udp") {
                warning_color()
            } else {
                muted(cx)
            };
            chips = chips.child(compact_chip(row.network.to_ascii_uppercase(), net_color));
        }
        if !row.kind.is_empty() {
            chips = chips.child(proto_badge(row.kind.clone(), cx));
        }
        if !row.process.is_empty() {
            chips = chips.child(proto_badge(row.process.clone(), cx));
        }
        if !row.rule.is_empty() {
            let rule_c = conn_rule_color(&row.rule, cx);
            chips = chips.child(compact_chip(row.rule.clone(), rule_c));
        }
        if !chains.is_empty() {
            chips = chips.child(compact_chip(chains, accent(cx)));
        }
        if !row.start.is_empty() {
            chips = chips.child(div().text_xs().text_color(subtle(cx)).child(rel_time));
        }

        let live_speed = row.download_speed > 0 || row.upload_speed > 0;
        let metrics = v_flex()
            .flex_shrink_0()
            .items_end()
            .gap(px(2.))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .font_family(MONO_FONT)
                    .text_xs()
                    .child(
                        div()
                            .text_color(if row.download > 0 { ink(cx) } else { subtle(cx) })
                            .child(format!("↓ {}", bytes(row.download))),
                    )
                    .child(
                        div()
                            .text_color(if row.upload > 0 { muted(cx) } else { subtle(cx) })
                            .child(format!("↑ {}", bytes(row.upload))),
                    ),
            )
            .when(live_speed, |col| {
                col.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .font_family(MONO_FONT)
                        .text_size(px(11.))
                        .when(row.download_speed > 0, |r| {
                            r.child(
                                div()
                                    .font_medium()
                                    .text_color(accent(cx))
                                    .child(format!("↓ {}", speed(row.download_speed))),
                            )
                        })
                        .when(row.upload_speed > 0, |r| {
                            r.child(
                                div()
                                    .font_medium()
                                    .text_color(warning_color())
                                    .child(format!("↑ {}", speed(row.upload_speed))),
                            )
                        }),
                )
            });

        let tip = self.say("关闭连接", "Close Connection");
        let mut item = h_flex()
            .w_full()
            .min_h(px(58.))
            .px(px(14.))
            .py(px(9.))
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(line(cx).opacity(0.65))
            .when(selected, |s| s.bg(selected_bg))
            .hover(move |s| s.bg(row_hover))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.set_mark("conn-detail", open_id.clone());
                    cx.notify();
                }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(5.))
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_ellipsis()
                            .text_color(ink(cx))
                            .child(host),
                    )
                    .child(chips),
            )
            .child(metrics);

        if !closed_tab {
            item = item.child(
                div()
                    .flex_shrink_0()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Button::new(SharedString::from(format!("close-{idx}-{close_id}")))
                            .xsmall()
                            .ghost()
                            .icon(IconName::X)
                            .tooltip(tip)
                            .loading(self.busy(&format!("conn:{close_id}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.mark_text("conn-detail") == close_id {
                                    this.set_mark("conn-detail", "");
                                }
                                this.forget_held(&close_id);
                                this.request(
                                    format!("conn:{close_id}"),
                                    Cmd::CloseConnection(close_id.clone()),
                                );
                                cx.notify();
                            })),
                    ),
            );
        }
        item.into_any_element()
    }

    fn connection_drawer(
        &mut self,
        row: ConnectionRow,
        is_active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = row.id.clone();
        let title = dash(&row.host);
        let rel = relative_time(&row.start, self.en());
        let subtitle_text = {
            let kind = type_label(&row);
            if kind.is_empty() {
                rel.clone()
            } else {
                format!("{kind} · {rel}")
            }
        };
        let chains = display_chains(&row.chains);
        let dest_display = if !row.destination.is_empty() {
            row.destination.clone()
        } else if !row.destination_ip.is_empty() {
            join_addr_port(&row.destination_ip, &row.destination_port)
        } else {
            row.remote_destination.clone()
        };
        let source_display = if !row.source.is_empty() {
            row.source.clone()
        } else {
            join_addr_port(&row.source_ip, &row.source_port)
        };
        let time_display = format_start_time(&row.start, self.en());
        let host_copy = if !row.raw_host.is_empty() {
            row.raw_host.clone()
        } else {
            row.host.clone()
        };

        let metrics = h_flex()
            .w_full()
            .gap_2()
            .child(drawer_metric_card(
                cx,
                IconName::ArrowDown,
                accent(cx),
                self.say("下载", "Download"),
                bytes(row.download),
                speed(row.download_speed),
            ))
            .child(drawer_metric_card(
                cx,
                IconName::ArrowUp,
                warning_color(),
                self.say("上传", "Upload"),
                bytes(row.upload),
                speed(row.upload_speed),
            ));

        let mut fields = v_flex()
            .w_full()
            .rounded(px(10.))
            .bg(well_bg(cx).opacity(0.55))
            .border_1()
            .border_color(line(cx))
            .overflow_hidden()
            .child(self.drawer_field(
                "host",
                self.say("主机", "Host"),
                dash(&row.host),
                Some(host_copy),
                true,
                cx,
            ))
            .child(self.drawer_field(
                "process",
                self.say("进程", "Process"),
                dash(&row.process),
                (!row.process.is_empty()).then(|| row.process.clone()),
                false,
                cx,
            ));

        if !row.process_path.is_empty() && row.process_path != row.process {
            fields = fields.child(self.drawer_field(
                "proc-path",
                self.say("进程路径", "Process Path"),
                row.process_path.clone(),
                Some(row.process_path.clone()),
                true,
                cx,
            ));
        }

        fields = fields.child(self.drawer_field(
            "dest",
            self.say("目标地址", "Destination"),
            dash(&dest_display),
            (!dest_display.is_empty()).then(|| dest_display.clone()),
            true,
            cx,
        ));

        if !row.remote_destination.is_empty() && row.remote_destination != dest_display {
            fields = fields.child(self.drawer_field(
                "remote-dest",
                self.say("远端目标", "Remote Target"),
                row.remote_destination.clone(),
                Some(row.remote_destination.clone()),
                true,
                cx,
            ));
        }

        fields = fields
            .child(self.drawer_field(
                "source",
                self.say("源地址", "Source"),
                dash(&source_display),
                (!source_display.is_empty()).then(|| source_display.clone()),
                true,
                cx,
            ))
            .child(self.drawer_field(
                "chains",
                self.say("代理链路", "Chains"),
                dash(&chains),
                (!chains.is_empty()).then(|| chains.clone()),
                false,
                cx,
            ))
            .child(self.drawer_field(
                "rule",
                self.say("命中规则", "Rule"),
                dash(&row.rule),
                (!row.rule.is_empty()).then(|| row.rule.clone()),
                false,
                cx,
            ));

        if !row.rule_payload.is_empty() && !row.rule.contains(&row.rule_payload) {
            fields = fields.child(self.drawer_field(
                "rule-payload",
                self.say("规则参数", "Rule Payload"),
                row.rule_payload.clone(),
                Some(row.rule_payload.clone()),
                true,
                cx,
            ));
        }

        fields = fields
            .child(self.drawer_field(
                "network",
                self.say("网络协议", "Network"),
                dash(&row.network),
                None,
                false,
                cx,
            ))
            .child(self.drawer_field(
                "kind",
                self.say("连接类型", "Type"),
                dash(&row.kind),
                None,
                false,
                cx,
            ))
            .child(self.drawer_field(
                "start",
                self.say("开始时间", "Start Time"),
                time_display,
                None,
                false,
                cx,
            ))
            .child(self.drawer_field(
                "conn-id",
                self.say("连接 ID", "Connection ID"),
                dash(&row.id),
                (!row.id.is_empty()).then(|| row.id.clone()),
                true,
                cx,
            ));

        let body = v_flex().w_full().gap_3().child(metrics).child(fields);

        let rule_row = row.clone();
        let has_rule_target = ConnectionRuleTargets::from_row(&row).has_any();
        let has_active_profile = self.snap.profiles.iter().any(|p| p.current);
        let can_configure = has_rule_target && has_active_profile;

        let configure_btn = Button::new("drawer-config-rule")
            .primary()
            .small()
            .icon(IconName::ShieldPlus)
            .disabled(!can_configure)
            .label(self.say("配置规则", "Configure Rule"))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_connection_rule_dialog(&rule_row, window, cx);
                cx.notify();
            }));

        let footer = Some(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(configure_btn)
                .when(is_active, |bar| {
                    let close_id = id.clone();
                    bar.child(
                        Button::new(SharedString::from(format!("detail-close-{close_id}")))
                            .small()
                            .danger()
                            .icon(IconName::CircleX)
                            .loading(self.busy(&format!("conn:{close_id}")))
                            .label(self.say("关闭连接", "Close Connection"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.forget_held(&close_id);
                                this.request(
                                    format!("conn:{close_id}"),
                                    Cmd::CloseConnection(close_id.clone()),
                                );
                                this.set_mark("conn-detail", "");
                                cx.notify();
                            })),
                    )
                })
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("conn-detail", "");
            cx.notify();
        });

        widgets::drawer_shell(
            "conn-detail",
            430.0,
            title,
            Some(subtitle_text.into()),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn drawer_field(
        &mut self,
        id: &'static str,
        label: &str,
        value: String,
        copy_value: Option<String>,
        mono: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tip = self.say("复制", "Copy");
        h_flex()
            .w_full()
            .px(px(12.))
            .py(px(8.))
            .gap_2()
            .items_start()
            .justify_between()
            .border_b_1()
            .border_color(line(cx).opacity(0.6))
            .child(
                div()
                    .w(px(92.))
                    .flex_none()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_xs()
                    .font_medium()
                    .when(mono, |d| d.font_family(MONO_FONT))
                    .text_color(ink(cx))
                    .whitespace_normal()
                    .child(value),
            )
            .when_some(copy_value, |row_el, copy| {
                row_el.child(
                    Button::new(SharedString::from(format!("drawer-copy-{id}")))
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            copy_clipboard(this, cx, &copy);
                        })),
                )
            })
            .into_any_element()
    }

    fn open_connection_rule_dialog(
        &mut self,
        row: &ConnectionRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        clear_rule_policy_cache();
        let active_profile = self.snap.profiles.iter().find(|p| p.current);
        let profile_uid = active_profile.map(|p| p.uid.as_str()).unwrap_or("");
        let rules_uid = active_profile
            .map(|p| p.option.rules.as_str())
            .unwrap_or("");

        let targets = ConnectionRuleTargets::from_row(row);
        let initial_kind = targets.initial_kind();
        let initial_proc_mode = if targets.process_path.is_some() {
            "path"
        } else {
            "name"
        };

        let mut initial_domain_mode = "exact";
        let mut initial_lookup = RulePolicyLookup::default();
        if initial_kind == "domain" {
            if let Some(host) = &targets.domain {
                let exact = cached_connection_rule_policy(profile_uid, rules_uid, "DOMAIN", host);
                if exact.policy.is_some() {
                    initial_domain_mode = "exact";
                    initial_lookup = exact;
                } else {
                    let sub =
                        cached_connection_rule_policy(profile_uid, rules_uid, "DOMAIN-SUFFIX", host);
                    if sub.policy.is_some() {
                        initial_domain_mode = "sub";
                        initial_lookup = sub;
                    } else if let Some(root) = &targets.root_domain {
                        let root_hit = cached_connection_rule_policy(
                            profile_uid,
                            rules_uid,
                            "DOMAIN-SUFFIX",
                            root,
                        );
                        if root_hit.policy.is_some() {
                            initial_domain_mode = "root";
                            initial_lookup = root_hit;
                        }
                    }
                }
            }
        }

        let (rule_type, rule_value) =
            targets.default_condition(initial_kind, initial_domain_mode, initial_proc_mode);
        if initial_lookup.policy.is_none() && !rule_type.is_empty() && !rule_value.is_empty() {
            initial_lookup =
                cached_connection_rule_policy(profile_uid, rules_uid, rule_type, &rule_value);
        }

        let default_policy = initial_lookup
            .policy
            .clone()
            .or_else(|| self.snap.groups.first().map(|g| g.name.clone()))
            .unwrap_or_else(|| "DIRECT".to_string());

        set_rule_modal_row(Some(row.clone()));
        self.set_mark("conn-rule-kind", initial_kind);
        self.set_mark("conn-rule-domain-mode", initial_domain_mode);
        self.set_mark("conn-rule-proc-mode", initial_proc_mode);
        self.set_mark("conn-rule-policy", default_policy);
        self.set_mark(
            "conn-rule-no-resolve",
            if initial_lookup.has_no_resolve { "1" } else { "0" },
        );
        self.set_mark("conn-rule-open", "1");
        set_input(&self.conn_rule_input, &rule_value, window, cx);
    }

    fn connection_rule_modal(
        &mut self,
        detail_fallback: Option<ConnectionRow>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let row = get_rule_modal_row().or(detail_fallback)?;

        let active_profile = self.snap.profiles.iter().find(|p| p.current);
        let active_profile_uid = active_profile.map(|p| p.uid.clone()).unwrap_or_default();
        let active_rules_uid = active_profile
            .map(|p| p.option.rules.clone())
            .unwrap_or_default();
        let active_profile_name = active_profile
            .map(|p| {
                if p.name.is_empty() {
                    p.uid.clone()
                } else {
                    p.name.clone()
                }
            })
            .unwrap_or_default();

        let targets = ConnectionRuleTargets::from_row(&row);
        let kind = match self.mark_text("conn-rule-kind").as_str() {
            "domain" => "domain",
            "process" => "process",
            "source" => "source",
            "destination" => "destination",
            _ => targets.initial_kind(),
        };
        let domain_mode = match self.mark_text("conn-rule-domain-mode").as_str() {
            "sub" => "sub",
            "root" if targets.root_domain.is_some() => "root",
            _ => "exact",
        };
        let proc_mode = match self.mark_text("conn-rule-proc-mode").as_str() {
            "name" => "name",
            "path" => "path",
            _ => {
                if targets.process_path.is_some() {
                    "path"
                } else {
                    "name"
                }
            }
        };

        let raw_value = self.conn_rule_input.read(cx).value().to_string();
        let trimmed = raw_value.trim().to_string();

        let (resolved_type, normalized_value, validation_err): (
            Option<&'static str>,
            String,
            Option<&'static str>,
        ) = match kind {
            "domain" => {
                let rtype = if domain_mode == "exact" {
                    "DOMAIN"
                } else {
                    "DOMAIN-SUFFIX"
                };
                let normalized = trimmed.trim_end_matches('.').to_string();
                if normalized.is_empty() {
                    (
                        Some(rtype),
                        normalized,
                        Some(self.say("请输入域名", "Enter a domain name")),
                    )
                } else if has_forbidden_chars(&trimmed) || !is_valid_fqdn(&normalized) {
                    (
                        Some(rtype),
                        normalized,
                        Some(self.say(
                            "请输入有效的域名（不含协议、端口或逗号）",
                            "Enter a valid domain name (no scheme, port, or comma)",
                        )),
                    )
                } else {
                    (Some(rtype), normalized, None)
                }
            }
            "process" => {
                let rtype = if proc_mode == "path" {
                    "PROCESS-PATH"
                } else {
                    "PROCESS-NAME"
                };
                if trimmed.is_empty() {
                    (
                        Some(rtype),
                        trimmed,
                        Some(self.say("请输入进程路径或名称", "Enter a process path or name")),
                    )
                } else if has_forbidden_chars(&trimmed) {
                    (
                        Some(rtype),
                        trimmed,
                        Some(self.say("不能包含逗号或换行符", "Cannot contain commas or newlines")),
                    )
                } else {
                    (Some(rtype), trimmed, None)
                }
            }
            "source" => match parse_cidr_rule(&trimmed, true) {
                Some((rtype, cidr)) => (Some(rtype), cidr, None),
                None => (
                    Some("SRC-IP-CIDR"),
                    trimmed,
                    Some(self.say(
                        "请输入有效的 IP 或 CIDR（如 192.168.1.10 或 192.168.1.10/32）",
                        "Enter a valid IP or CIDR (e.g. 192.168.1.10 or 192.168.1.10/32)",
                    )),
                ),
            },
            _ => match parse_cidr_rule(&trimmed, false) {
                Some((rtype, cidr)) => (Some(rtype), cidr, None),
                None => (
                    Some("IP-CIDR"),
                    trimmed,
                    Some(self.say(
                        "请输入有效的 IP 或 CIDR（如 1.1.1.1、1.1.1.1/32 或 2001:db8::1）",
                        "Enter a valid IP or CIDR (e.g. 1.1.1.1, 1.1.1.1/32, or 2001:db8::1)",
                    )),
                ),
            },
        };

        let rule_type = resolved_type.unwrap_or("DOMAIN");
        let is_valid = validation_err.is_none() && !normalized_value.is_empty();
        let supports_no_resolve = matches!(rule_type, "IP-CIDR" | "IP-CIDR6");
        let no_resolve_on = supports_no_resolve && self.marked("conn-rule-no-resolve");

        // Read cached lookup only — disk I/O runs exclusively in dialog open and mode-switch handlers.
        let lookup = if is_valid {
            peek_cached_connection_rule_policy(&active_profile_uid, rule_type, &normalized_value)
        } else {
            RulePolicyLookup::default()
        };
        let existing_policy = lookup.policy;
        let existing_has_no_resolve = lookup.has_no_resolve;

        let mut policies: Vec<String> = vec![
            "DIRECT".to_string(),
            "REJECT".to_string(),
            "REJECT-DROP".to_string(),
        ];
        for group in &self.snap.groups {
            if !group.name.is_empty() && !policies.contains(&group.name) {
                policies.push(group.name.clone());
            }
        }

        let mut selected_policy = self.mark_text("conn-rule-policy");
        if selected_policy.is_empty()
            || (!self.snap.groups.is_empty() && !policies.contains(&selected_policy))
        {
            selected_policy = existing_policy
                .clone()
                .filter(|p| policies.contains(p))
                .or_else(|| self.snap.groups.first().map(|g| g.name.clone()))
                .unwrap_or_else(|| "DIRECT".to_string());
            self.set_mark("conn-rule-policy", selected_policy.clone());
        } else if !policies.contains(&selected_policy) {
            // Preserve the user-selected group while `snap.groups` is transiently empty during reload.
            policies.push(selected_policy.clone());
        }

        let kind_idx = match kind {
            "domain" => 0,
            "process" => 1,
            "source" => 2,
            _ => 3,
        };
        let targets_for_kind = targets.clone();
        let kind_profile_uid = active_profile_uid.clone();
        let kind_rules_uid = active_rules_uid.clone();
        let kind_tabs = widgets::segmented_tabs(
            "conn-rule-kind-tabs",
            vec![
                self.say("域名", "Domain").into(),
                self.say("进程", "Process").into(),
                self.say("源 IP", "Source IP").into(),
                self.say("目标 IP", "Dest IP").into(),
            ],
            kind_idx,
            cx.listener(move |this, idx: &usize, window, cx| {
                let next_kind = match *idx {
                    0 => "domain",
                    1 => "process",
                    2 => "source",
                    _ => "destination",
                };
                let next_proc_mode = if targets_for_kind.process_path.is_some() {
                    "path"
                } else {
                    "name"
                };
                let (next_type, next_val) =
                    targets_for_kind.default_condition(next_kind, "exact", next_proc_mode);
                this.set_mark("conn-rule-kind", next_kind);
                this.set_mark("conn-rule-domain-mode", "exact");
                this.set_mark("conn-rule-proc-mode", next_proc_mode);
                if !next_type.is_empty() && !next_val.is_empty() {
                    let hit = cached_connection_rule_policy(
                        &kind_profile_uid,
                        &kind_rules_uid,
                        next_type,
                        &next_val,
                    );
                    if let Some(found) = hit.policy {
                        this.set_mark("conn-rule-policy", found);
                    }
                    this.set_mark(
                        "conn-rule-no-resolve",
                        if hit.has_no_resolve { "1" } else { "0" },
                    );
                } else {
                    this.set_mark("conn-rule-no-resolve", "0");
                }
                set_input(&this.conn_rule_input, &next_val, window, cx);
                cx.notify();
            }),
        );

        let sub_selector: Option<AnyElement> = match kind {
            "domain" => {
                let mut labels: Vec<SharedString> = vec![
                    self.say("精确 (DOMAIN)", "Exact").into(),
                    self.say("含子域 (SUFFIX)", "Subdomains").into(),
                ];
                let has_root = targets.root_domain.is_some();
                if let Some(root) = &targets.root_domain {
                    labels.push(format!("{} ({root})", self.say("根域名", "Root")).into());
                }
                let mode_idx = match domain_mode {
                    "sub" => 1,
                    "root" if has_root => 2,
                    _ => 0,
                };
                let targets_for_domain = targets.clone();
                let dom_profile_uid = active_profile_uid.clone();
                let dom_rules_uid = active_rules_uid.clone();
                Some(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("域名匹配模式", "Domain Match Mode")),
                        )
                        .child(widgets::segmented_tabs(
                            "conn-rule-domain-mode",
                            labels,
                            mode_idx,
                            cx.listener(move |this, idx: &usize, window, cx| {
                                let next_mode = match *idx {
                                    1 => "sub",
                                    2 if targets_for_domain.root_domain.is_some() => "root",
                                    _ => "exact",
                                };
                                let (next_type, next_val) = targets_for_domain
                                    .default_condition("domain", next_mode, "path");
                                this.set_mark("conn-rule-domain-mode", next_mode);
                                if !next_type.is_empty() && !next_val.is_empty() {
                                    let hit = cached_connection_rule_policy(
                                        &dom_profile_uid,
                                        &dom_rules_uid,
                                        next_type,
                                        &next_val,
                                    );
                                    if let Some(found) = hit.policy {
                                        this.set_mark("conn-rule-policy", found);
                                    }
                                }
                                set_input(&this.conn_rule_input, &next_val, window, cx);
                                cx.notify();
                            }),
                        ))
                        .into_any_element(),
                )
            }
            "process" => {
                let targets_for_proc = targets.clone();
                let proc_profile_uid = active_profile_uid.clone();
                let proc_rules_uid = active_rules_uid.clone();
                let proc_idx = if proc_mode == "name" { 1 } else { 0 };
                Some(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("进程匹配方式", "Process Match Mode")),
                        )
                        .child(widgets::segmented_tabs(
                            "conn-rule-proc-mode",
                            vec![
                                self.say("进程路径 (PROCESS-PATH)", "Path (PROCESS-PATH)")
                                    .into(),
                                self.say("进程名 (PROCESS-NAME)", "Name (PROCESS-NAME)")
                                    .into(),
                            ],
                            proc_idx,
                            cx.listener(move |this, idx: &usize, window, cx| {
                                let next_mode = if *idx == 1 { "name" } else { "path" };
                                let (next_type, next_val) = targets_for_proc
                                    .default_condition("process", "exact", next_mode);
                                this.set_mark("conn-rule-proc-mode", next_mode);
                                if !next_type.is_empty() && !next_val.is_empty() {
                                    let hit = cached_connection_rule_policy(
                                        &proc_profile_uid,
                                        &proc_rules_uid,
                                        next_type,
                                        &next_val,
                                    );
                                    if let Some(found) = hit.policy {
                                        this.set_mark("conn-rule-policy", found);
                                    }
                                }
                                set_input(&this.conn_rule_input, &next_val, window, cx);
                                cx.notify();
                            }),
                        ))
                        .into_any_element(),
                )
            }
            _ => None,
        };

        let missing_hint = match kind {
            "domain" if targets.domain.is_none() => Some(self.say(
                "当前连接不含域名，可手动输入或切换为 IP / 进程匹配",
                "This connection has no domain; enter manually or switch match type.",
            )),
            "process" if targets.process_path.is_none() && targets.process_name.is_none() => {
                Some(self.say(
                    "当前连接不含进程信息，可手动输入或切换匹配方式",
                    "This connection has no process metadata; enter manually or switch match type.",
                ))
            }
            "source" if targets.source_cidr.is_none() => Some(self.say(
                "当前连接不含源 IP，可手动输入 IP 或 CIDR",
                "This connection has no source IP; enter an IP or CIDR manually.",
            )),
            "destination" if targets.dest_cidr.is_none() => Some(self.say(
                "当前连接不含目标 IP，可手动输入 IP 或 CIDR",
                "This connection has no destination IP; enter an IP or CIDR manually.",
            )),
            _ => None,
        };

        let policy_pills: Vec<AnyElement> = policies
            .iter()
            .map(|policy| {
                let is_sel = *policy == selected_policy;
                let pill_color = policy_accent(policy, cx);
                let is_dark = dark(cx);
                let pill_bg = if is_sel {
                    pill_color.opacity(if is_dark { 0.22 } else { 0.14 })
                } else {
                    well_bg(cx)
                };
                let pill_border = if is_sel {
                    pill_color.opacity(0.65)
                } else {
                    line(cx)
                };
                let pill_hover_bg = if is_sel {
                    pill_color.opacity(if is_dark { 0.28 } else { 0.18 })
                } else {
                    hover_bg(cx)
                };
                let pill_hover_border = if is_sel {
                    pill_color.opacity(0.75)
                } else {
                    line_strong(cx)
                };
                let name = policy.clone();
                let click_name = policy.clone();
                h_flex()
                    .id(SharedString::from(format!("rule-policy-{name}")))
                    .px(px(10.))
                    .py(px(5.))
                    .gap(px(5.))
                    .items_center()
                    .rounded(px(999.))
                    .cursor_pointer()
                    .border_1()
                    .bg(pill_bg)
                    .border_color(pill_border)
                    .hover(move |s| s.bg(pill_hover_bg).border_color(pill_hover_border))
                    .when(is_sel, |r| {
                        r.child(Icon::new(IconName::Check).xsmall().text_color(pill_color))
                    })
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(if is_sel { pill_color } else { ink(cx) })
                            .child(name),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.set_mark("conn-rule-policy", click_name.clone());
                            cx.notify();
                        }),
                    )
                    .into_any_element()
            })
            .collect();

        let no_resolve_suffix = if no_resolve_on { ",no-resolve" } else { "" };
        let preview_line = if normalized_value.is_empty() {
            format!("{rule_type},<value>,{selected_policy}{no_resolve_suffix}")
        } else {
            format!("{rule_type},{normalized_value},{selected_policy}{no_resolve_suffix}")
        };
        let preview_copy = preview_line.clone();
        let non_rule_mode = !self.snap.verge.mode.eq_ignore_ascii_case("rule");

        let body = v_flex()
            .w_full()
            .gap_3()
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted(cx))
                            .child(self.say("匹配维度", "Match By")),
                    )
                    .child(kind_tabs),
            )
            .children(sub_selector)
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted(cx))
                                    .child(self.say("匹配值", "Rule Value")),
                            )
                            .child(proto_badge(rule_type, cx)),
                    )
                    .child(Input::new(&self.conn_rule_input).small())
                    .when(supports_no_resolve, |col| {
                        col.child(
                            h_flex()
                                .w_full()
                                .pt(px(4.))
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted(cx))
                                        .child(self.say(
                                            "跳过 DNS 解析 (no-resolve)",
                                            "Skip DNS resolution (no-resolve)",
                                        )),
                                )
                                .child(
                                    Switch::new("conn-rule-no-resolve-switch")
                                        .checked(no_resolve_on)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                                            this.set_mark(
                                                "conn-rule-no-resolve",
                                                if *on { "1" } else { "0" },
                                            );
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .when_some(validation_err, |col, err| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(danger_color())
                                .whitespace_normal()
                                .child(err.to_string()),
                        )
                    })
                    .when(validation_err.is_none(), |col| {
                        col.when_some(missing_hint, |col, hint| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .whitespace_normal()
                                    .child(hint.to_string()),
                            )
                        })
                    }),
            )
            .when_some(existing_policy.clone(), |col, current_pol| {
                let msg = if self.en() {
                    format!(
                        "A matching rule already exists in the active profile (current policy: {current_pol}). Saving will update it."
                    )
                } else {
                    format!(
                        "当前订阅的规则扩展中已存在相同规则（当前策略：{current_pol}），保存将直接更新策略。"
                    )
                };
                col.child(
                    h_flex()
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .gap_2()
                        .items_start()
                        .rounded(px(8.))
                        .bg(warning_color().opacity(0.13))
                        .border_1()
                        .border_color(warning_color().opacity(0.32))
                        .child(
                            div()
                                .pt(px(1.))
                                .text_color(warning_color())
                                .child(Icon::new(IconName::Info).xsmall()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(ink(cx))
                                .whitespace_normal()
                                .child(msg),
                        ),
                )
            })
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted(cx))
                            .child(self.say("目标策略", "Target Policy")),
                    )
                    .child(h_flex().w_full().flex_wrap().gap(px(6.)).children(policy_pills)),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted(cx))
                                    .child(self.say("规则预览", "Rule Preview")),
                            )
                            .child(
                                Button::new("conn-rule-copy-preview")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .label(self.say("复制", "Copy"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        copy_clipboard(this, cx, &preview_copy);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(8.))
                            .bg(well_bg(cx))
                            .border_1()
                            .border_color(line(cx))
                            .font_family(MONO_FONT)
                            .text_xs()
                            .text_color(ink(cx))
                            .whitespace_normal()
                            .child(preview_line),
                    ),
            )
            .when(non_rule_mode, |col| {
                col.child(
                    h_flex()
                        .w_full()
                        .px(px(10.))
                        .py(px(7.))
                        .gap_2()
                        .items_center()
                        .rounded(px(8.))
                        .bg(info_color().opacity(0.11))
                        .border_1()
                        .border_color(info_color().opacity(0.26))
                        .child(Icon::new(IconName::Info).xsmall().text_color(info_color()))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(muted(cx))
                                .whitespace_normal()
                                .child(self.say(
                                    "当前未处于规则模式，自定义规则将在规则模式下生效。",
                                    "Currently not in Rule mode. Custom rules take effect in Rule mode.",
                                )),
                        ),
                )
            })
            .when(!active_profile_uid.is_empty(), |col| {
                let note = if self.en() {
                    format!("Target profile: {active_profile_name} · Applies to new connections")
                } else {
                    format!("目标订阅：{active_profile_name} · 对新建立的连接生效")
                };
                col.child(
                    div()
                        .text_xs()
                        .text_color(subtle(cx))
                        .whitespace_normal()
                        .child(note),
                )
            });

        let is_updating = existing_policy.is_some();
        let save_label = if is_updating {
            self.say("更新规则", "Update Rule")
        } else {
            self.say("添加规则", "Add Rule")
        };
        let save_type = rule_type.to_string();
        let save_value = normalized_value;
        // `store::upsert_connection_rule` preserves `,no-resolve` when updating an existing 4-part rule.
        let save_policy = if no_resolve_on && !(is_updating && existing_has_no_resolve) {
            format!("{selected_policy},no-resolve")
        } else {
            selected_policy
        };
        let can_save = is_valid && !save_policy.is_empty() && !active_profile_uid.is_empty();

        let footer = Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new("conn-rule-cancel")
                        .small()
                        .ghost()
                        .label(self.say("取消", "Cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("conn-rule-open", "0");
                            clear_rule_policy_cache();
                            set_rule_modal_row(None);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("conn-rule-save")
                        .small()
                        .primary()
                        .icon(IconName::ShieldPlus)
                        .disabled(!can_save)
                        .loading(self.busy("conn-rule-save"))
                        .label(save_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let toast_msg = if is_updating {
                                this.say("正在更新规则...", "Updating rule...").to_string()
                            } else {
                                this.say("正在添加规则...", "Adding rule...").to_string()
                            };
                            this.request(
                                "conn-rule-save",
                                Cmd::SaveConnectionRule {
                                    rule_type: save_type.clone(),
                                    rule_value: save_value.clone(),
                                    policy: save_policy.clone(),
                                },
                            );
                            this.set_mark("conn-rule-open", "0");
                            clear_rule_policy_cache();
                            set_rule_modal_row(None);
                            this.toast(true, toast_msg);
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("conn-rule-open", "0");
            clear_rule_policy_cache();
            set_rule_modal_row(None);
            cx.notify();
        });

        let modal_title = if is_updating {
            self.say("更新连接规则", "Update Connection Rule")
        } else {
            self.say("添加连接规则", "Configure Connection Rule")
        };

        Some(widgets::modal_shell(
            "conn-rule",
            520.0,
            440.0,
            modal_title,
            Some((IconName::ShieldPlus, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        ))
    }
}

// ── Connection Rule Target Extraction & Validation ──────────────────────────

#[derive(Clone)]
struct ConnectionRuleTargets {
    domain: Option<String>,
    root_domain: Option<String>,
    process_path: Option<String>,
    process_name: Option<String>,
    source_cidr: Option<String>,
    dest_cidr: Option<String>,
}

impl ConnectionRuleTargets {
    fn from_row(row: &ConnectionRow) -> Self {
        let host_candidate = if !row.raw_host.trim().is_empty() {
            row.raw_host.trim().trim_end_matches('.').to_string()
        } else {
            strip_port(row.host.trim()).trim_end_matches('.').to_string()
        };
        let domain = (!host_candidate.is_empty()
            && !is_valid_ip(&host_candidate)
            && is_valid_fqdn(&host_candidate))
        .then_some(host_candidate);
        let root_domain = domain.as_deref().and_then(|host| {
            compute_root_domain(host).filter(|root| !root.eq_ignore_ascii_case(host))
        });

        let raw_path = row.process_path.trim();
        let raw_proc = row.process.trim();
        let process_path = (!raw_path.is_empty()).then(|| raw_path.to_string());
        let process_name = if !raw_proc.is_empty() && raw_proc != raw_path {
            Some(raw_proc.to_string())
        } else if let Some(path) = &process_path {
            path.rsplit(['/', '\\'])
                .next()
                .filter(|seg| !seg.is_empty() && *seg != path)
                .map(|seg| seg.to_string())
        } else {
            None
        };

        let source_cidr = address_to_cidr(&row.source_ip)
            .or_else(|| address_to_cidr(&strip_port(row.source.trim())));
        let dest_cidr = address_to_cidr(&row.destination_ip)
            .or_else(|| address_to_cidr(&row.remote_destination))
            .or_else(|| address_to_cidr(&strip_port(row.destination.trim())));

        Self {
            domain,
            root_domain,
            process_path,
            process_name,
            source_cidr,
            dest_cidr,
        }
    }

    fn has_any(&self) -> bool {
        self.domain.is_some()
            || self.process_path.is_some()
            || self.process_name.is_some()
            || self.source_cidr.is_some()
            || self.dest_cidr.is_some()
    }

    fn initial_kind(&self) -> &'static str {
        if self.domain.is_some() {
            "domain"
        } else if self.process_path.is_some() || self.process_name.is_some() {
            "process"
        } else if self.source_cidr.is_some() {
            "source"
        } else if self.dest_cidr.is_some() {
            "destination"
        } else {
            "domain"
        }
    }

    fn default_condition(
        &self,
        kind: &str,
        domain_mode: &str,
        proc_mode: &str,
    ) -> (&'static str, String) {
        match kind {
            "domain" => match domain_mode {
                "sub" => ("DOMAIN-SUFFIX", self.domain.clone().unwrap_or_default()),
                "root" => (
                    "DOMAIN-SUFFIX",
                    self.root_domain
                        .clone()
                        .or_else(|| self.domain.clone())
                        .unwrap_or_default(),
                ),
                _ => ("DOMAIN", self.domain.clone().unwrap_or_default()),
            },
            "process" => {
                if proc_mode == "name" {
                    ("PROCESS-NAME", self.process_name.clone().unwrap_or_default())
                } else {
                    ("PROCESS-PATH", self.process_path.clone().unwrap_or_default())
                }
            }
            "source" => ("SRC-IP-CIDR", self.source_cidr.clone().unwrap_or_default()),
            _ => {
                let cidr = self.dest_cidr.clone().unwrap_or_default();
                let rtype = parse_cidr_rule(&cidr, false)
                    .map(|(t, _)| t)
                    .unwrap_or("IP-CIDR");
                (rtype, cidr)
            }
        }
    }
}

fn has_forbidden_chars(value: &str) -> bool {
    value.contains([',', '\r', '\n'])
}

fn strip_port(addr: &str) -> String {
    if addr.is_empty() {
        return String::new();
    }
    if let Some(rest) = addr.strip_prefix('[') {
        if let Some((ip, _)) = rest.split_once(']') {
            return ip.to_string();
        }
    }
    if addr.parse::<IpAddr>().is_ok() {
        return addr.to_string();
    }
    if let Some((host, port)) = addr.rsplit_once(':') {
        if !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) {
            return host.to_string();
        }
    }
    addr.to_string()
}

fn is_valid_ip(value: &str) -> bool {
    value.trim().parse::<IpAddr>().is_ok()
}

fn address_to_cidr(addr: &str) -> Option<String> {
    let trimmed = addr.trim();
    if trimmed.is_empty() || trimmed.contains('%') {
        return None;
    }
    match trimmed.parse::<IpAddr>().ok()? {
        IpAddr::V4(v4) => Some(format!("{v4}/32")),
        IpAddr::V6(v6) => Some(format!("{v6}/128")),
    }
}

fn parse_cidr_rule(value: &str, is_source: bool) -> Option<(&'static str, String)> {
    let cidr = value.trim();
    if cidr.is_empty() || cidr.contains('%') || has_forbidden_chars(cidr) {
        return None;
    }
    if let Some((ip_str, prefix_str)) = cidr.split_once('/') {
        if prefix_str.contains('/') {
            return None;
        }
        let ip_clean = ip_str
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(ip_str);
        let ip: IpAddr = ip_clean.parse().ok()?;
        let prefix: u8 = prefix_str.parse().ok()?;
        return match ip {
            IpAddr::V4(v4) if prefix <= 32 => {
                let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR" };
                Some((rtype, format!("{v4}/{prefix}")))
            }
            IpAddr::V6(v6) if prefix <= 128 => {
                let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR6" };
                Some((rtype, format!("{v6}/{prefix}")))
            }
            _ => None,
        };
    }
    let ip_clean = cidr
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(cidr);
    match ip_clean.parse::<IpAddr>().ok()? {
        IpAddr::V4(v4) => {
            let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR" };
            Some((rtype, format!("{v4}/32")))
        }
        IpAddr::V6(v6) => {
            let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR6" };
            Some((rtype, format!("{v6}/128")))
        }
    }
}

fn is_valid_fqdn(value: &str) -> bool {
    let host = value.trim().trim_end_matches('.');
    if host.is_empty() || host.len() > 253 || host.parse::<IpAddr>().is_ok() {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.is_empty() {
        return false;
    }
    for label in &labels {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return false;
        }
    }
    true
}

fn compute_root_domain(host: &str) -> Option<String> {
    let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = clean.split('.').filter(|s| !s.is_empty()).collect();
    if labels.len() < 2 {
        return None;
    }
    let last_two = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    const MULTI_PART_SUFFIXES: &[&str] = &[
        "co.uk", "org.uk", "ac.uk", "gov.uk", "me.uk", "net.uk", "com.cn", "net.cn", "org.cn",
        "gov.cn", "edu.cn", "com.hk", "org.hk", "edu.hk", "gov.hk", "com.tw", "org.tw", "edu.tw",
        "gov.tw", "net.tw", "co.jp", "or.jp", "ne.jp", "ac.jp", "go.jp", "com.au", "net.au",
        "org.au", "edu.au", "gov.au", "com.sg", "org.sg", "edu.sg", "gov.sg", "co.kr", "or.kr",
        "go.kr", "ac.kr", "com.br", "net.br", "org.br", "co.in", "org.in", "net.in", "com.mx",
        "co.nz", "org.nz", "co.za", "com.tr", "com.ua", "com.vn", "com.my", "com.ph", "com.ar",
        "co.id", "co.th", "com.ru", "eu.org", "github.io", "pages.dev", "workers.dev",
        "vercel.app", "netlify.app", "appspot.com", "cloudfront.net", "amazonaws.com",
        "azurewebsites.net",
    ];
    if MULTI_PART_SUFFIXES.contains(&last_two.as_str()) {
        if labels.len() >= 3 {
            Some(format!("{}.{last_two}", labels[labels.len() - 3]))
        } else {
            None
        }
    } else {
        Some(last_two)
    }
}

// ── UI Helpers & Lossless Pause Serialization ───────────────────────────────

fn copy_clipboard(app: &mut VergeApp, cx: &mut Context<VergeApp>, text: &str) {
    if text.trim().is_empty() {
        app.toast(false, app.say("没有可复制的内容", "Nothing to copy"));
    } else {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        app.toast(true, app.say("已复制到剪贴板", "Copied to clipboard"));
    }
    cx.notify();
}

fn traffic_pill(cx: &App, icon: IconName, color: Hsla, text: String) -> AnyElement {
    h_flex()
        .px(px(9.))
        .py(px(4.))
        .gap(px(5.))
        .items_center()
        .rounded(px(999.))
        .bg(well_bg(cx))
        .border_1()
        .border_color(line(cx))
        .child(Icon::new(icon).xsmall().text_color(color))
        .child(
            div()
                .font_family(MONO_FONT)
                .text_xs()
                .font_medium()
                .text_color(ink(cx))
                .child(text),
        )
        .into_any_element()
}

fn compact_chip(text: String, color: Hsla) -> AnyElement {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(color.opacity(0.13))
        .border_1()
        .border_color(color.opacity(0.26))
        .text_xs()
        .font_medium()
        .text_color(color)
        .child(text)
        .into_any_element()
}

fn drawer_metric_card(
    cx: &App,
    icon: IconName,
    color: Hsla,
    label: &str,
    total: String,
    rate: String,
) -> AnyElement {
    v_flex()
        .flex_1()
        .min_w(px(0.))
        .p(px(10.))
        .gap(px(4.))
        .rounded(px(10.))
        .bg(well_bg(cx).opacity(0.75))
        .border_1()
        .border_color(line(cx))
        .child(
            h_flex()
                .gap(px(5.))
                .items_center()
                .child(Icon::new(icon).xsmall().text_color(color))
                .child(div().text_xs().text_color(muted(cx)).child(label.to_string())),
        )
        .child(
            div()
                .font_family(MONO_FONT)
                .text_sm()
                .font_semibold()
                .text_color(ink(cx))
                .child(total),
        )
        .child(
            div()
                .font_family(MONO_FONT)
                .text_size(px(11.))
                .text_color(color)
                .child(rate),
        )
        .into_any_element()
}

fn truncate_footer(cx: &App, total: usize, suffix: &str, prefix: &str) -> AnyElement {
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
        .child(
            div()
                .text_xs()
                .text_color(muted(cx))
                .child(format!("{prefix} {total} {suffix}")),
        )
        .child(status_pill(format!("300 / {total}"), accent(cx)))
        .into_any_element()
}

fn conn_cell(
    value: String,
    width: f32,
    right: bool,
    grow: bool,
    mono: bool,
    color: Hsla,
) -> AnyElement {
    let mut cell = div()
        .text_xs()
        .text_ellipsis()
        .text_color(color)
        .when(mono, |d| d.font_family(MONO_FONT));
    cell = if grow {
        cell.flex_1().min_w(px(width))
    } else {
        cell.w(px(width)).flex_none()
    };
    if right {
        cell = cell.text_right();
    }
    cell.child(value).into_any_element()
}

fn conn_rule_color(rule: &str, cx: &App) -> Hsla {
    let upper = rule.to_ascii_uppercase();
    if upper.contains("REJECT") {
        danger_color()
    } else if upper.contains("DIRECT") || upper.contains("LAN") {
        success_color()
    } else if upper.starts_with("DOMAIN") {
        info_color()
    } else if upper.starts_with("IP-") || upper.starts_with("SRC-") || upper.starts_with("GEOIP") {
        rgb(0x8B5CF6).into()
    } else if upper.starts_with("PROCESS") {
        warning_color()
    } else {
        muted(cx)
    }
}

fn policy_accent(policy: &str, cx: &App) -> Hsla {
    if policy.eq_ignore_ascii_case("DIRECT") {
        success_color()
    } else if policy.eq_ignore_ascii_case("REJECT") || policy.eq_ignore_ascii_case("REJECT-DROP") {
        danger_color()
    } else {
        accent(cx)
    }
}

fn join_addr_port(ip: &str, port: &str) -> String {
    if ip.is_empty() {
        return String::new();
    }
    if port.is_empty() {
        return ip.to_string();
    }
    if ip.contains(':') && !ip.starts_with('[') {
        format!("[{ip}]:{port}")
    } else {
        format!("{ip}:{port}")
    }
}

fn dash(value: &str) -> String {
    if value.is_empty() {
        "—".into()
    } else {
        value.to_string()
    }
}

fn display_chains(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = raw.split(" -> ").filter(|part| !part.is_empty()).collect();
    if parts.len() <= 1 {
        raw.to_string()
    } else {
        parts.into_iter().rev().collect::<Vec<_>>().join(" / ")
    }
}

fn type_label(row: &ConnectionRow) -> String {
    if row.kind.is_empty() && row.network.is_empty() {
        String::new()
    } else if row.network.is_empty() {
        row.kind.clone()
    } else if row.kind.is_empty() {
        row.network.clone()
    } else {
        format!("{}({})", row.kind, row.network)
    }
}

fn start_epoch(value: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|time| time.timestamp())
        .unwrap_or(0)
}

fn format_start_time(start: &str, en: bool) -> String {
    if start.is_empty() {
        return "—".into();
    }
    let rel = relative_time(start, en);
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(start) {
        let local = dt
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();
        format!("{local} ({rel})")
    } else {
        rel
    }
}

fn relative_time(start: &str, en: bool) -> String {
    if start.is_empty() {
        return "—".into();
    }
    let Ok(time) = chrono::DateTime::parse_from_rfc3339(start) else {
        return start.to_string();
    };
    let secs = chrono::Utc::now()
        .signed_duration_since(time.with_timezone(&chrono::Utc))
        .num_seconds();
    if secs < 0 {
        return if en {
            "in a few seconds".into()
        } else {
            "几秒内".into()
        };
    }
    let secs = secs as u64;
    if secs <= 44 {
        return if en {
            "a few seconds ago".into()
        } else {
            "几秒前".into()
        };
    }
    if secs < 90 {
        return if en {
            "a minute ago".into()
        } else {
            "1 分钟前".into()
        };
    }
    let minutes = secs / 60;
    if minutes <= 44 {
        return if en {
            format!("{minutes} minutes ago")
        } else {
            format!("{minutes} 分钟前")
        };
    }
    if minutes < 90 {
        return if en {
            "an hour ago".into()
        } else {
            "1 小时前".into()
        };
    }
    let hours = secs / 3600;
    if hours <= 21 {
        return if en {
            format!("{hours} hours ago")
        } else {
            format!("{hours} 小时前")
        };
    }
    if hours < 36 {
        return if en {
            "a day ago".into()
        } else {
            "1 天前".into()
        };
    }
    let days = secs / 86_400;
    if days <= 25 {
        return if en {
            format!("{days} days ago")
        } else {
            format!("{days} 天前")
        };
    }
    if days < 45 {
        return if en {
            "a month ago".into()
        } else {
            "1 个月前".into()
        };
    }
    let months = days / 30;
    if months <= 10 {
        let months = months.max(2);
        return if en {
            format!("{months} months ago")
        } else {
            format!("{months} 个月前")
        };
    }
    if months < 18 {
        return if en {
            "a year ago".into()
        } else {
            "1 年前".into()
        };
    }
    let years = (days / 365).max(2);
    if en {
        format!("{years} years ago")
    } else {
        format!("{years} 年前")
    }
}

fn select_connections(
    rows: &[&ConnectionRow],
    search: &TextSearch,
    net_filter: &str,
    table: bool,
    sort_mark: &str,
    order_mark: &str,
) -> (usize, Vec<ConnectionRow>) {
    let mut matched: Vec<&ConnectionRow> = if search.idle() && net_filter.is_empty() {
        rows.to_vec()
    } else {
        rows.iter()
            .copied()
            .filter(|row| {
                if !net_filter.is_empty() && !row.network.eq_ignore_ascii_case(net_filter) {
                    return false;
                }
                if search.idle() {
                    return true;
                }
                search.hit(&row.host)
                    || search.hit(&row.raw_host)
                    || search.hit(&row.destination)
                    || search.hit(&row.process)
                    || search.hit(&row.process_path)
                    || search.hit(&row.source)
                    || search.hit(&row.rule)
                    || search.hit(&row.chains)
                    || search.hit(&row.network)
            })
            .collect()
    };
    let total = matched.len();
    if table {
        sort_table_refs(&mut matched, sort_mark);
    } else {
        match order_mark {
            "up" => matched.sort_by_key(|row| Reverse(row.upload)),
            "down" => matched.sort_by_key(|row| Reverse(row.download)),
            "dlSpeed" => matched.sort_by_key(|row| Reverse(row.download_speed)),
            _ => matched.sort_by_cached_key(|row| Reverse(start_epoch(&row.start))),
        }
    }
    let shown = matched.into_iter().take(300).cloned().collect();
    (total, shown)
}

fn sort_table_refs(rows: &mut [&ConnectionRow], raw: &str) {
    let (field, desc) = if let Some(field) = raw.strip_prefix('-') {
        (field, true)
    } else {
        (raw, false)
    };
    if field.is_empty() {
        return;
    }
    match field {
        "download" => {
            if desc {
                rows.sort_by_key(|row| Reverse(row.download));
            } else {
                rows.sort_by_key(|row| row.download);
            }
        }
        "upload" => {
            if desc {
                rows.sort_by_key(|row| Reverse(row.upload));
            } else {
                rows.sort_by_key(|row| row.upload);
            }
        }
        "dlSpeed" => {
            if desc {
                rows.sort_by_key(|row| Reverse(row.download_speed));
            } else {
                rows.sort_by_key(|row| row.download_speed);
            }
        }
        "ulSpeed" => {
            if desc {
                rows.sort_by_key(|row| Reverse(row.upload_speed));
            } else {
                rows.sort_by_key(|row| row.upload_speed);
            }
        }
        "time" => {
            if desc {
                rows.sort_by_cached_key(|row| Reverse(start_epoch(&row.start)));
            } else {
                rows.sort_by_cached_key(|row| start_epoch(&row.start));
            }
        }
        "chains" => {
            if desc {
                rows.sort_by_cached_key(|row| Reverse(display_chains(&row.chains)));
            } else {
                rows.sort_by_cached_key(|row| display_chains(&row.chains));
            }
        }
        "type" => {
            if desc {
                rows.sort_by_cached_key(|row| Reverse(type_label(row)));
            } else {
                rows.sort_by_cached_key(|row| type_label(row));
            }
        }
        "process" => rows.sort_by(|l, r| {
            let ord = l.process.cmp(&r.process);
            if desc { ord.reverse() } else { ord }
        }),
        "source" => rows.sort_by(|l, r| {
            let ord = l.source.cmp(&r.source);
            if desc { ord.reverse() } else { ord }
        }),
        "rule" => rows.sort_by(|l, r| {
            let ord = l.rule.cmp(&r.rule);
            if desc { ord.reverse() } else { ord }
        }),
        "remoteDestination" => rows.sort_by(|l, r| {
            let ord = l.destination.cmp(&r.destination);
            if desc { ord.reverse() } else { ord }
        }),
        _ => rows.sort_by(|l, r| {
            let ord = l.host.cmp(&r.host);
            if desc { ord.reverse() } else { ord }
        }),
    }
}

fn find_detail(
    id: &str,
    closed_tab: bool,
    active: &[&ConnectionRow],
    closed: &[&ConnectionRow],
) -> Option<(ConnectionRow, bool)> {
    if id.is_empty() {
        return None;
    }
    if closed_tab {
        closed
            .iter()
            .find(|row| row.id == id)
            .map(|row| ((*row).clone(), false))
    } else if let Some(row) = active.iter().find(|row| row.id == id) {
        Some(((*row).clone(), true))
    } else {
        closed
            .iter()
            .find(|row| row.id == id)
            .map(|row| ((*row).clone(), false))
    }
}

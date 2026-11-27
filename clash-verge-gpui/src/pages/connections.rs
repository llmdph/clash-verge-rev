use std::net::IpAddr;

use crate::app::{VergeApp, set_input};
use crate::model::{Cmd, ConnectionRow, Page};
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, accent, bytes, card_bg, danger_color, dark, hover_bg, info_color, ink, line, line_strong,
    muted, page_frame_fixed, proto_badge, speed, status_pill, subtle, success_color, warning_color,
    well_bg,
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
    IntoElement, MouseButton, ParentElement, SharedString, Window, div, px, rgb,
};

#[cfg(target_os = "windows")]
const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MONO_FONT: &str = "monospace";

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
        let active_len = self.connection_source(false).len();
        let closed_len = self.connection_source(true).len();
        let rows = self.connection_rows(closed_tab, table);
        let total_matched = rows.len();
        let has_rows = !rows.is_empty();
        let hidden = total_matched.saturating_sub(300);
        let shown: Vec<_> = rows.into_iter().take(300).collect();
        let selected_id = self.mark_text("conn-detail");
        let detail = self.find_connection(&selected_id);
        let rule_dialog_open = self.marked("conn-rule-open");
        let cols_modal_open = table && self.marked("conn-cols");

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
                this.set_mark("conn-hold", "");
                this.set_mark("conn-hold-closed", "");
            } else {
                let active = encode_rows(&this.snap.connections);
                let closed = this.closed.iter().cloned().collect::<Vec<_>>();
                this.set_mark("conn-hold", active);
                this.set_mark("conn-hold-closed", encode_rows(&closed));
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
                            this.set_mark("conn-hold", "");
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

        let mut toolbar = h_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(tab_switch)
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .child(Input::new(&self.conn_input).small()),
            )
            .child(self.search_tools("conn", cx));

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
                            this.set_mark("conn-hold-closed", "");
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
            let searching = !self.conn_query.trim().is_empty();
            let title = if searching {
                self.say("没有匹配的连接", "No Matching Connections")
            } else if closed_tab {
                self.say("暂无已关闭连接", "No Closed Connections")
            } else {
                self.say("暂无活跃连接", "No Active Connections")
            };
            let subtitle = if searching {
                self.say(
                    "尝试调整搜索关键词或匹配选项",
                    "Try adjusting your search query or filter options.",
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
                .child(widgets::empty_state(cx, IconName::Globe, title, subtitle, None))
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
        let detail_drawer = detail.map(|row| self.connection_drawer(row, closed_tab, cx));
        let rule_modal = if rule_dialog_open {
            self.connection_rule_modal(cx)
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
        if let Some((order, hidden)) = crate::store::load_connection_columns() {
            if !order.is_empty() {
                self.set_mark("conn-col-order", order);
            }
            for id in hidden.split(',') {
                if !id.is_empty() {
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
            "download",
            "upload",
            "dlSpeed",
            "ulSpeed",
            "chains",
            "rule",
            "process",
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
            "host" => (170., false, true),
            "download" | "upload" | "dlSpeed" | "ulSpeed" => (82., true, false),
            "chains" => (150., false, true),
            "rule" => (140., false, false),
            "process" => (116., false, false),
            "time" => (96., true, false),
            "source" | "remoteDestination" => (136., false, false),
            _ => (96., false, false),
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
                            this.marks.remove("conn-col-order");
                            this.set_mark("conn-sort", "");
                            crate::store::save_connection_columns("", "");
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
            460.0,
            self.say("列设置", "Column Settings"),
            Some((IconName::Columns3, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn connection_source(&self, closed_tab: bool) -> Vec<ConnectionRow> {
        if self.marked("conn-paused") {
            let key = if closed_tab {
                "conn-hold-closed"
            } else {
                "conn-hold"
            };
            return decode_rows(&self.mark_text(key));
        }
        if closed_tab {
            self.closed.iter().cloned().collect()
        } else {
            self.snap.connections.clone()
        }
    }

    fn find_connection(&self, id: &str) -> Option<ConnectionRow> {
        if id.is_empty() {
            return None;
        }
        let active = self.connection_source(false);
        let closed = self.connection_source(true);
        active.into_iter().chain(closed).find(|row| row.id == id)
    }

    fn forget_held(&mut self, id: &str) {
        if !self.marked("conn-paused") {
            return;
        }
        let rows = decode_rows(&self.mark_text("conn-hold"));
        let rows: Vec<_> = rows.into_iter().filter(|row| row.id != id).collect();
        self.set_mark("conn-hold", encode_rows(&rows));
    }

    fn connection_rows(&self, closed_tab: bool, table: bool) -> Vec<ConnectionRow> {
        let search = self.text_search("conn", &self.conn_query);
        let mut rows = self.connection_source(closed_tab);
        if !search.idle() {
            rows.retain(|row| {
                search.hit(&row.host)
                    || search.hit(&row.raw_host)
                    || search.hit(&row.destination)
                    || search.hit(&row.process)
                    || search.hit(&row.process_path)
                    || search.hit(&row.source)
                    || search.hit(&row.rule)
                    || search.hit(&row.chains)
                    || search.hit(&row.network)
            });
        }
        if table {
            self.sort_table(&mut rows);
        } else {
            match self.mark_text("conn-order").as_str() {
                "up" => rows.sort_by_key(|row| std::cmp::Reverse(row.upload)),
                "down" => rows.sort_by_key(|row| std::cmp::Reverse(row.download)),
                "dlSpeed" => rows.sort_by_key(|row| std::cmp::Reverse(row.download_speed)),
                _ => rows.sort_by_key(|row| std::cmp::Reverse(start_epoch(&row.start))),
            }
        }
        rows
    }

    fn sort_table(&self, rows: &mut [ConnectionRow]) {
        let raw = self.mark_text("conn-sort");
        let (field, desc) = if let Some(field) = raw.strip_prefix('-') {
            (field.to_string(), true)
        } else {
            (raw, false)
        };
        if field.is_empty() {
            return;
        }
        rows.sort_by(|left, right| {
            let order = match field.as_str() {
                "download" => left.download.cmp(&right.download),
                "upload" => left.upload.cmp(&right.upload),
                "time" => start_epoch(&left.start).cmp(&start_epoch(&right.start)),
                "process" => left.process.cmp(&right.process),
                "source" => left.source.cmp(&right.source),
                "rule" => left.rule.cmp(&right.rule),
                "chains" => display_chains(&left.chains).cmp(&display_chains(&right.chains)),
                "type" => type_label(left).cmp(&type_label(right)),
                "dlSpeed" => left.download_speed.cmp(&right.download_speed),
                "ulSpeed" => left.upload_speed.cmp(&right.upload_speed),
                "remoteDestination" => left.destination.cmp(&right.destination),
                _ => left.host.cmp(&right.host),
            };
            if desc { order.reverse() } else { order }
        });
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
        let head = self.connection_head(closed_tab, cx);
        let mut lines = Vec::with_capacity(rows.len());
        for (idx, row) in rows.into_iter().enumerate() {
            let selected = !selected_id.is_empty() && row.id == selected_id;
            lines.push(self.connection_table_row(idx, row, selected, closed_tab, cx));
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
            .child(head)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .id("conn-table-scroll")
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

    fn connection_head(&mut self, closed_tab: bool, cx: &mut Context<Self>) -> AnyElement {
        let ids = self.column_ids();
        let mut head = h_flex()
            .w_full()
            .flex_none()
            .px(px(12.))
            .py(px(8.))
            .gap_3()
            .items_center()
            .bg(well_bg(cx).opacity(0.7))
            .border_b_1()
            .border_color(line(cx))
            .text_color(muted(cx));
        for id in ids {
            if self.marked(&format!("conn-hide-{id}")) {
                continue;
            }
            let label = self.column_label(id);
            let (width, right, grow) = Self::column_spec(id);
            head = head.child(self.sortable_head(id, &label, width, right, grow, cx));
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
        selected: bool,
        closed_tab: bool,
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
                    this.set_mark("conn-detail", id.clone());
                    cx.notify();
                }),
            );

        for column in self.column_ids() {
            if self.marked(&format!("conn-hide-{column}")) {
                continue;
            }
            let (width, right, grow) = Self::column_spec(column);
            let value = match column {
                "host" => dash(&row.host),
                "download" => bytes(row.download),
                "upload" => bytes(row.upload),
                "dlSpeed" => speed(row.download_speed),
                "ulSpeed" => speed(row.upload_speed),
                "chains" => dash(&display_chains(&row.chains)),
                "rule" => dash(&row.rule),
                "process" => dash(&row.process),
                "time" => relative_time(&row.start, self.en()),
                "source" => dash(&row.source),
                "remoteDestination" => dash(&row.destination),
                _ => dash(&type_label(&row)),
            };
            let mono = matches!(
                column,
                "download" | "upload" | "dlSpeed" | "ulSpeed" | "source" | "remoteDestination"
            );
            let color = match column {
                "host" => ink(cx),
                "dlSpeed" if row.download_speed > 0 => accent(cx),
                "ulSpeed" if row.upload_speed > 0 => warning_color(),
                "download" | "upload" => ink(cx),
                "rule" if !row.rule.is_empty() => conn_rule_color(&row.rule, cx),
                "chains" if !row.chains.is_empty() => accent(cx),
                _ => muted(cx),
            };
            line_el = line_el.child(conn_cell(value, width, right, grow, mono, color));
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
        closed_tab: bool,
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
                .when(!closed_tab, |bar| {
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
        let targets = ConnectionRuleTargets::from_row(row);
        let initial_kind = targets.initial_kind();
        let initial_proc_mode = if targets.process_path.is_some() {
            "path"
        } else {
            "name"
        };

        let mut initial_domain_mode = "exact";
        let mut initial_existing_policy = None;
        if initial_kind == "domain" {
            if let Some(host) = &targets.domain {
                if let Some(p) = crate::store::find_connection_rule_policy("DOMAIN", host) {
                    initial_domain_mode = "exact";
                    initial_existing_policy = Some(p);
                } else if let Some(p) =
                    crate::store::find_connection_rule_policy("DOMAIN-SUFFIX", host)
                {
                    initial_domain_mode = "sub";
                    initial_existing_policy = Some(p);
                } else if let Some(root) = &targets.root_domain {
                    if let Some(p) =
                        crate::store::find_connection_rule_policy("DOMAIN-SUFFIX", root)
                    {
                        initial_domain_mode = "root";
                        initial_existing_policy = Some(p);
                    }
                }
            }
        }

        let (rule_type, rule_value) =
            targets.default_condition(initial_kind, initial_domain_mode, initial_proc_mode);
        if initial_existing_policy.is_none() && !rule_type.is_empty() && !rule_value.is_empty() {
            initial_existing_policy =
                crate::store::find_connection_rule_policy(rule_type, &rule_value);
        }

        let default_policy = initial_existing_policy
            .clone()
            .or_else(|| self.snap.groups.first().map(|g| g.name.clone()))
            .unwrap_or_else(|| "DIRECT".to_string());

        self.set_mark("conn-rule-row", encode_rows(&[row.clone()]));
        self.set_mark("conn-rule-kind", initial_kind);
        self.set_mark("conn-rule-domain-mode", initial_domain_mode);
        self.set_mark("conn-rule-proc-mode", initial_proc_mode);
        self.set_mark("conn-rule-policy", default_policy);
        self.set_mark(
            "conn-rule-cache-key",
            format!("{rule_type}\u{1f}{rule_value}"),
        );
        self.set_mark(
            "conn-rule-cache-policy",
            initial_existing_policy.unwrap_or_default(),
        );
        self.set_mark("conn-rule-open", "1");
        set_input(&self.conn_rule_input, &rule_value, window, cx);
    }

    fn connection_rule_modal(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let row = decode_rows(&self.mark_text("conn-rule-row"))
            .into_iter()
            .next()
            .or_else(|| self.find_connection(&self.mark_text("conn-detail")))?;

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
            "name" if targets.process_name.is_some() => "name",
            "path" if targets.process_path.is_some() => "path",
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

        let (resolved_type, validation_err): (Option<&'static str>, Option<&'static str>) = match kind {
            "domain" => {
                let rtype = if domain_mode == "exact" {
                    "DOMAIN"
                } else {
                    "DOMAIN-SUFFIX"
                };
                if trimmed.is_empty() {
                    (Some(rtype), Some(self.say("请输入域名", "Enter a domain name")))
                } else if has_forbidden_chars(&trimmed) || !is_valid_fqdn(&trimmed) {
                    (
                        Some(rtype),
                        Some(self.say(
                            "请输入有效的域名（不含协议、端口或逗号）",
                            "Enter a valid domain name (no scheme, port, or comma)",
                        )),
                    )
                } else {
                    (Some(rtype), None)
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
                        Some(self.say("请输入进程路径或名称", "Enter a process path or name")),
                    )
                } else if has_forbidden_chars(&trimmed) {
                    (
                        Some(rtype),
                        Some(self.say("不能包含逗号或换行符", "Cannot contain commas or newlines")),
                    )
                } else {
                    (Some(rtype), None)
                }
            }
            "source" => match parse_cidr_rule(&trimmed, true) {
                Some((rtype, _)) => (Some(rtype), None),
                None => (
                    Some("SRC-IP-CIDR"),
                    Some(self.say(
                        "请输入有效的 IP/CIDR（如 192.168.1.10/32）",
                        "Enter a valid IP/CIDR (e.g. 192.168.1.10/32)",
                    )),
                ),
            },
            _ => match parse_cidr_rule(&trimmed, false) {
                Some((rtype, _)) => (Some(rtype), None),
                None => (
                    Some("IP-CIDR"),
                    Some(self.say(
                        "请输入有效的 IP/CIDR（如 1.1.1.1/32 或 2001:db8::1/128）",
                        "Enter a valid IP/CIDR (e.g. 1.1.1.1/32 or 2001:db8::1/128)",
                    )),
                ),
            },
        };

        let rule_type = resolved_type.unwrap_or("DOMAIN");
        let is_valid = validation_err.is_none() && !trimmed.is_empty();

        // Cache disk lookup of existing rule policy keyed by (rule_type, rule_value)
        let existing_policy = if is_valid {
            let cache_key = format!("{rule_type}\u{1f}{trimmed}");
            if self.mark_text("conn-rule-cache-key") != cache_key {
                let found = crate::store::find_connection_rule_policy(rule_type, &trimmed);
                self.set_mark("conn-rule-cache-key", cache_key);
                self.set_mark("conn-rule-cache-policy", found.clone().unwrap_or_default());
                found
            } else {
                let cached = self.mark_text("conn-rule-cache-policy");
                if cached.is_empty() { None } else { Some(cached) }
            }
        } else {
            None
        };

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
        if selected_policy.is_empty() || !policies.contains(&selected_policy) {
            selected_policy = existing_policy
                .clone()
                .filter(|p| policies.contains(p))
                .or_else(|| self.snap.groups.first().map(|g| g.name.clone()))
                .unwrap_or_else(|| "DIRECT".to_string());
            self.set_mark("conn-rule-policy", selected_policy.clone());
        }

        let kind_idx = match kind {
            "domain" => 0,
            "process" => 1,
            "source" => 2,
            _ => 3,
        };
        let targets_for_kind = targets.clone();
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
                this.set_mark("conn-rule-cache-key", "");
                if !next_type.is_empty() && !next_val.is_empty() {
                    if let Some(found) =
                        crate::store::find_connection_rule_policy(next_type, &next_val)
                    {
                        this.set_mark("conn-rule-policy", found);
                    }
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
                    labels.push(
                        format!("{} ({root})", self.say("根域名", "Root")).into(),
                    );
                }
                let mode_idx = match domain_mode {
                    "sub" => 1,
                    "root" if has_root => 2,
                    _ => 0,
                };
                let targets_for_domain = targets.clone();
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
                                this.set_mark("conn-rule-cache-key", "");
                                if !next_type.is_empty() && !next_val.is_empty() {
                                    if let Some(found) = crate::store::find_connection_rule_policy(
                                        next_type, &next_val,
                                    ) {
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
                let has_both = targets.process_path.is_some() && targets.process_name.is_some();
                if has_both {
                    let targets_for_proc = targets.clone();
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
                                    self.say("进程路径 (PROCESS-PATH)", "Path (PROCESS-PATH)").into(),
                                    self.say("进程名 (PROCESS-NAME)", "Name (PROCESS-NAME)").into(),
                                ],
                                proc_idx,
                                cx.listener(move |this, idx: &usize, window, cx| {
                                    let next_mode = if *idx == 1 { "name" } else { "path" };
                                    let (next_type, next_val) = targets_for_proc
                                        .default_condition("process", "exact", next_mode);
                                    this.set_mark("conn-rule-proc-mode", next_mode);
                                    this.set_mark("conn-rule-cache-key", "");
                                    if !next_type.is_empty() && !next_val.is_empty() {
                                        if let Some(found) =
                                            crate::store::find_connection_rule_policy(
                                                next_type, &next_val,
                                            )
                                        {
                                            this.set_mark("conn-rule-policy", found);
                                        }
                                    }
                                    set_input(&this.conn_rule_input, &next_val, window, cx);
                                    cx.notify();
                                }),
                            ))
                            .into_any_element(),
                    )
                } else {
                    None
                }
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
                "当前连接不含源 IP，可手动输入 CIDR",
                "This connection has no source IP; enter a CIDR manually.",
            )),
            "destination" if targets.dest_cidr.is_none() => Some(self.say(
                "当前连接不含目标 IP，可手动输入 CIDR",
                "This connection has no destination IP; enter a CIDR manually.",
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

        let preview_line = if trimmed.is_empty() {
            format!("{rule_type},<value>,{selected_policy}")
        } else {
            format!("{rule_type},{trimmed},{selected_policy}")
        };
        let preview_copy = preview_line.clone();
        let non_rule_mode = !self.snap.verge.mode.eq_ignore_ascii_case("rule");
        let active_profile_name = self
            .snap
            .profiles
            .iter()
            .find(|p| p.current)
            .map(|p| p.name.clone())
            .unwrap_or_default();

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
            .when(!active_profile_name.is_empty(), |col| {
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
        let save_value = trimmed;
        let save_policy = selected_policy;
        let can_save = is_valid && !save_policy.is_empty() && !active_profile_name.is_empty();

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
                            this.set_mark("conn-rule-cache-key", "");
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
                            this.set_mark("conn-rule-cache-key", "");
                            this.toast(true, toast_msg);
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.set_mark("conn-rule-open", "0");
            this.set_mark("conn-rule-cache-key", "");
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
            520.0,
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
            row.raw_host.trim().to_string()
        } else {
            strip_port(row.host.trim())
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
                    (
                        "PROCESS-NAME",
                        self.process_name
                            .clone()
                            .or_else(|| self.process_path.clone())
                            .unwrap_or_default(),
                    )
                } else if let Some(path) = &self.process_path {
                    ("PROCESS-PATH", path.clone())
                } else {
                    ("PROCESS-NAME", self.process_name.clone().unwrap_or_default())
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
    let (ip_str, prefix_str) = cidr.split_once('/')?;
    if prefix_str.contains('/') {
        return None;
    }
    let ip: IpAddr = ip_str.parse().ok()?;
    let prefix: u8 = prefix_str.parse().ok()?;
    match ip {
        IpAddr::V4(_) if prefix <= 32 => {
            let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR" };
            Some((rtype, cidr.to_string()))
        }
        IpAddr::V6(_) if prefix <= 128 => {
            let rtype = if is_source { "SRC-IP-CIDR" } else { "IP-CIDR6" };
            Some((rtype, cidr.to_string()))
        }
        _ => None,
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

#[derive(serde::Serialize, serde::Deserialize)]
struct HeldConnection {
    id: String,
    host: String,
    #[serde(default)]
    raw_host: String,
    process: String,
    #[serde(default)]
    process_path: String,
    network: String,
    kind: String,
    rule: String,
    #[serde(default)]
    rule_payload: String,
    chains: String,
    upload: u64,
    download: u64,
    #[serde(default)]
    upload_speed: u64,
    #[serde(default)]
    download_speed: u64,
    source: String,
    #[serde(default)]
    source_ip: String,
    #[serde(default)]
    source_port: String,
    destination: String,
    #[serde(default)]
    destination_ip: String,
    #[serde(default)]
    destination_port: String,
    #[serde(default)]
    remote_destination: String,
    start: String,
}

impl From<&ConnectionRow> for HeldConnection {
    fn from(row: &ConnectionRow) -> Self {
        Self {
            id: row.id.clone(),
            host: row.host.clone(),
            raw_host: row.raw_host.clone(),
            process: row.process.clone(),
            process_path: row.process_path.clone(),
            network: row.network.clone(),
            kind: row.kind.clone(),
            rule: row.rule.clone(),
            rule_payload: row.rule_payload.clone(),
            chains: row.chains.clone(),
            upload: row.upload,
            download: row.download,
            upload_speed: row.upload_speed,
            download_speed: row.download_speed,
            source: row.source.clone(),
            source_ip: row.source_ip.clone(),
            source_port: row.source_port.clone(),
            destination: row.destination.clone(),
            destination_ip: row.destination_ip.clone(),
            destination_port: row.destination_port.clone(),
            remote_destination: row.remote_destination.clone(),
            start: row.start.clone(),
        }
    }
}

impl From<HeldConnection> for ConnectionRow {
    fn from(row: HeldConnection) -> Self {
        Self {
            id: row.id,
            host: row.host,
            raw_host: row.raw_host,
            process: row.process,
            process_path: row.process_path,
            network: row.network,
            kind: row.kind,
            rule: row.rule,
            rule_payload: row.rule_payload,
            chains: row.chains,
            upload: row.upload,
            download: row.download,
            upload_speed: row.upload_speed,
            download_speed: row.download_speed,
            source: row.source,
            source_ip: row.source_ip,
            source_port: row.source_port,
            destination: row.destination,
            destination_ip: row.destination_ip,
            destination_port: row.destination_port,
            remote_destination: row.remote_destination,
            start: row.start,
        }
    }
}

fn encode_rows(rows: &[ConnectionRow]) -> String {
    let held: Vec<HeldConnection> = rows.iter().map(HeldConnection::from).collect();
    serde_json::to_string(&held).unwrap_or_default()
}

fn decode_rows(raw: &str) -> Vec<ConnectionRow> {
    if raw.is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<HeldConnection>>(raw)
        .unwrap_or_default()
        .into_iter()
        .map(ConnectionRow::from)
        .collect()
}

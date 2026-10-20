use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString, Window};

use crate::app::VergeApp;
use crate::model::ConnectionRow;
use crate::widgets::{bytes, card_bg, ink, line, muted, page_frame, speed};

struct ConnCols {
    download: bool,
    upload: bool,
    chain: bool,
    rule: bool,
    process: bool,
    time: bool,
    source: bool,
    kind: bool,
}

impl VergeApp {
    pub(crate) fn connections_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let table = self.marked("conn-table");
        let paused = self.marked("conn-paused");
        let closed_tab = self.mark_text("conn-tab") == "closed";
        let active_len = self.connection_source(false).len();
        let closed_len = self.connection_source(true).len();
        let rows = self.connection_rows(closed_tab, table);
        let has_rows = !rows.is_empty();
        let hidden = rows.len().saturating_sub(300);
        let shown: Vec<_> = rows.into_iter().take(300).collect();
        let detail = self.find_connection(&self.mark_text("conn-detail"));

        let downloaded = format!("{}: {}", self.say("下载量", "Downloaded"), bytes(self.snap.download_total));
        let uploaded = format!("{}: {}", self.say("上传量", "Uploaded"), bytes(self.snap.upload_total));
        let layout_label = if table { self.say("列表视图", "List View") } else { self.say("表格视图", "Table View") };
        let pause_label = if paused { self.say("继续", "Resume") } else { self.say("暂停", "Pause") };
        let mut pause = Button::new("conn-pause").small().label(pause_label);
        pause = if paused { pause.primary() } else { pause.ghost() };
        let pause = pause.on_click(cx.listener(|this, _, _, cx| {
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
        let actions = h_flex()
            .gap_3()
            .items_center()
            .child(div().text_xs().text_color(muted(cx)).child(downloaded))
            .child(div().text_xs().text_color(muted(cx)).child(uploaded))
            .child(pause)
            .child(
                Button::new("conn-layout")
                    .ghost()
                    .small()
                    .label(layout_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_mark("conn-table");
                        cx.notify();
                    })),
            )
            .child(
                Button::new("close-all")
                    .danger()
                    .small()
                    .label(self.say("关闭全部", "Close All"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.send(crate::model::Cmd::CloseAllConnections);
                        if this.marked("conn-paused") {
                            this.set_mark("conn-hold", "");
                        }
                        if this.mark_text("conn-tab") != "closed" {
                            this.set_mark("conn-detail", "");
                        }
                        cx.notify();
                    })),
            );

        let active_label = format!("{} {}", self.say("活跃", "Active"), active_len);
        let closed_label = format!("{} {}", self.say("已关闭", "Closed"), closed_len);
        let mut toolbar = h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(self.tab_button("conn-active", active_label, !closed_tab, "", cx))
            .child(self.tab_button("conn-closed", closed_label, closed_tab, "closed", cx));
        if !table {
            toolbar = toolbar.child(self.order_button(cx));
        }
        toolbar = toolbar.child(div().w(px(240.)).flex_grow(1.).min_w(px(180.)).child(Input::new(&self.conn_input).small()));
        if table {
            toolbar = toolbar.child(self.column_menu(cx));
        }
        if closed_tab && has_rows {
            toolbar = toolbar.child(
                Button::new("clear-closed").ghost().xsmall().label(self.say("清除", "Clear")).on_click(cx.listener(|this, _, _, cx| {
                    this.closed.clear();
                    if this.marked("conn-paused") {
                        this.set_mark("conn-hold-closed", "");
                    }
                    this.set_mark("conn-detail", "");
                    cx.notify();
                })),
            );
        }

        let list = if shown.is_empty() {
            div().text_sm().text_color(muted(cx)).child(self.say("空空如也", "Empty")).into_any_element()
        } else if table {
            self.connection_table(shown, cx).into_any_element()
        } else {
            self.connection_list(shown, closed_tab, cx).into_any_element()
        };
        let mut body = v_flex().w_full().gap_2().child(toolbar).child(list);
        if hidden > 0 {
            body = body.child(div().text_xs().text_color(muted(cx)).child(self.say("仅显示前 300 条", "Showing the first 300")));
        }
        if let Some(row) = detail {
            body = body.child(self.connection_detail(row, closed_tab, cx));
        }
        page_frame(cx, self.say("连接", "Connections"), actions, body)
    }

    fn tab_button(&mut self, id: &str, label: String, selected: bool, value: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let value = value.to_string();
        let mut button = Button::new(SharedString::from(id.to_string())).small().label(label);
        button = if selected { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(move |this, _, _, cx| {
            if this.mark_text("conn-tab") == value {
                return;
            }
            this.set_mark("conn-tab", value.clone());
            this.set_mark("conn-detail", "");
            this.set_mark("conn-cols", "0");
            cx.notify();
        }))
    }

    fn order_button(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = match self.mark_text("conn-order").as_str() {
            "up" => self.say("上传量", "Uploaded"),
            "down" => self.say("下载量", "Downloaded"),
            _ => self.say("默认", "Default"),
        };
        Button::new("conn-order").xsmall().ghost().label(label).on_click(cx.listener(|this, _, _, cx| {
            let next = match this.mark_text("conn-order").as_str() {
                "" => "up",
                "up" => "down",
                _ => "",
            };
            this.set_mark("conn-order", next);
            cx.notify();
        }))
    }

    fn column_menu(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let open = self.marked("conn-cols");
        let mut button = Button::new("conn-cols").xsmall().label(self.say("列设置", "Columns"));
        button = if open { button.primary() } else { button.ghost() };
        let button = button.on_click(cx.listener(|this, _, _, cx| {
            this.toggle_mark("conn-cols");
            cx.notify();
        }));
        if !open {
            return button.into_any_element();
        }
        let download_label = self.say("下载量", "Downloaded").to_string();
        let upload_label = self.say("上传量", "Uploaded").to_string();
        let chain_label = self.say("链路", "Chains").to_string();
        let rule_label = self.say("规则", "Rule").to_string();
        let process_label = self.say("进程", "Process").to_string();
        let time_label = self.say("连接时间", "Time").to_string();
        let source_label = self.say("源地址", "Source").to_string();
        let type_label = self.say("类型", "Type").to_string();
        let download = self.column_toggle("conn-hide-download", download_label, cx);
        let upload = self.column_toggle("conn-hide-upload", upload_label, cx);
        let chain = self.column_toggle("conn-hide-chain", chain_label, cx);
        let rule = self.column_toggle("conn-hide-rule", rule_label, cx);
        let process = self.column_toggle("conn-hide-process", process_label, cx);
        let time = self.column_toggle("conn-hide-time", time_label, cx);
        let source = self.column_toggle("conn-hide-source", source_label, cx);
        let kind = self.column_toggle("conn-hide-type", type_label, cx);
        let reset = self.say("重置为默认值", "Reset to Default").to_string();
        h_flex()
            .gap_1()
            .items_center()
            .flex_wrap()
            .child(button)
            .child(download)
            .child(upload)
            .child(chain)
            .child(rule)
            .child(process)
            .child(time)
            .child(source)
            .child(kind)
            .child(Button::new("conn-cols-reset").xsmall().ghost().label(reset).on_click(cx.listener(|this, _, _, cx| {
                for key in [
                    "conn-hide-download",
                    "conn-hide-upload",
                    "conn-hide-chain",
                    "conn-hide-rule",
                    "conn-hide-process",
                    "conn-hide-time",
                    "conn-hide-source",
                    "conn-hide-type",
                ] {
                    this.set_mark(key, "0");
                }
                this.set_mark("conn-sort", "");
                cx.notify();
            })))
            .into_any_element()
    }

    fn column_toggle(&mut self, key: &str, label: String, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let hidden = self.marked(key);
        let key = key.to_string();
        let mut button = Button::new(SharedString::from(format!("toggle-{key}"))).xsmall().label(label);
        button = if hidden { button.ghost() } else { button.primary() };
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_mark(&key);
            cx.notify();
        })).into_any_element()
    }

    fn conn_cols(&self) -> ConnCols {
        ConnCols {
            download: !self.marked("conn-hide-download"),
            upload: !self.marked("conn-hide-upload"),
            chain: !self.marked("conn-hide-chain"),
            rule: !self.marked("conn-hide-rule"),
            process: !self.marked("conn-hide-process"),
            time: !self.marked("conn-hide-time"),
            source: !self.marked("conn-hide-source"),
            kind: !self.marked("conn-hide-type"),
        }
    }

    fn connection_source(&self, closed_tab: bool) -> Vec<ConnectionRow> {
        if self.marked("conn-paused") {
            let key = if closed_tab { "conn-hold-closed" } else { "conn-hold" };
            return decode_rows(&self.mark_text(key));
        }
        if closed_tab { self.closed.iter().cloned().collect() } else { self.snap.connections.clone() }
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
        let query = self.conn_query.to_lowercase();
        let mut rows = self.connection_source(closed_tab);
        if !query.is_empty() {
            rows.retain(|row| {
                row.host.to_lowercase().contains(&query)
                    || row.destination.to_lowercase().contains(&query)
                    || row.process.to_lowercase().contains(&query)
                    || row.source.to_lowercase().contains(&query)
                    || row.rule.to_lowercase().contains(&query)
            });
        }
        if table {
            self.sort_table(&mut rows);
        } else {
            match self.mark_text("conn-order").as_str() {
                "up" => rows.sort_by_key(|row| std::cmp::Reverse(row.upload)),
                "down" => rows.sort_by_key(|row| std::cmp::Reverse(row.download)),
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
                _ => left.host.cmp(&right.host),
            };
            if desc { order.reverse() } else { order }
        });
    }

    fn connection_table(&mut self, rows: Vec<ConnectionRow>, cx: &mut Context<Self>) -> impl IntoElement {
        let cols = self.conn_cols();
        let head = self.connection_head(&cols, cx);
        let mut lines = Vec::with_capacity(rows.len());
        for row in rows {
            lines.push(self.connection_line(row, &cols, cx));
        }
        v_flex().w_full().gap_1().child(head).children(lines)
    }

    fn connection_list(&mut self, rows: Vec<ConnectionRow>, closed_tab: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let mut lines = Vec::with_capacity(rows.len());
        for row in rows {
            lines.push(self.connection_item(row, closed_tab, cx));
        }
        v_flex().gap_2().children(lines)
    }

    fn connection_head(&mut self, cols: &ConnCols, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let host_label = self.say("主机", "Host").to_string();
        let download_label = self.say("下载量", "Downloaded").to_string();
        let upload_label = self.say("上传量", "Uploaded").to_string();
        let chain_label = self.say("链路", "Chains").to_string();
        let rule_label = self.say("规则", "Rule").to_string();
        let process_label = self.say("进程", "Process").to_string();
        let time_label = self.say("连接时间", "Time").to_string();
        let source_label = self.say("源地址", "Source").to_string();
        let type_name = self.say("类型", "Type").to_string();
        let mut head = h_flex()
            .px(px(8.))
            .gap_3()
            .items_center()
            .text_color(muted(cx))
            .child(self.sortable_head("host", &host_label, 180., false, true, cx));
        if cols.download {
            head = head.child(self.sortable_head("download", &download_label, 88., true, false, cx));
        }
        if cols.upload {
            head = head.child(self.sortable_head("upload", &upload_label, 88., true, false, cx));
        }
        if cols.chain {
            head = head.child(self.sortable_head("chains", &chain_label, 200., false, true, cx));
        }
        if cols.rule {
            head = head.child(self.sortable_head("rule", &rule_label, 180., false, false, cx));
        }
        if cols.process {
            head = head.child(self.sortable_head("process", &process_label, 150., false, false, cx));
        }
        if cols.time {
            head = head.child(self.sortable_head("time", &time_label, 150., true, false, cx));
        }
        if cols.source {
            head = head.child(self.sortable_head("source", &source_label, 168., false, false, cx));
        }
        if cols.kind {
            head = head.child(self.sortable_head("type", &type_name, 120., false, false, cx));
        }
        head.into_any_element()
    }

    fn sortable_head(&mut self, field: &'static str, label: &str, width: f32, right: bool, grow: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let text = self.sort_label(field, label);
        let mut cell = div().text_xs().text_ellipsis().cursor_pointer().on_mouse_down(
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
        cell = if grow { cell.flex_1().min_w(px(width)) } else { cell.w(px(width)).flex_none() };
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

    fn connection_line(&mut self, row: ConnectionRow, cols: &ConnCols, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let id = row.id.clone();
        let host = dash(&row.host);
        let process = dash(&row.process);
        let chains = dash(&display_chains(&row.chains));
        let rule = dash(&row.rule);
        let source = dash(&row.source);
        let time = relative_time(&row.start, self.en());
        let kind = dash(&type_label(&row));
        let download = bytes(row.download);
        let upload = bytes(row.upload);
        let mut line = h_flex()
            .px(px(8.))
            .py(px(8.))
            .gap_3()
            .rounded(px(8.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .items_center()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                this.set_mark("conn-detail", id.clone());
                cx.notify();
            }))
            .child(conn_cell(cx, host, 180., false, true, true));
        if cols.download {
            line = line.child(conn_cell(cx, download, 88., true, false, true));
        }
        if cols.upload {
            line = line.child(conn_cell(cx, upload, 88., true, false, true));
        }
        if cols.chain {
            line = line.child(conn_cell(cx, chains, 200., false, true, false));
        }
        if cols.rule {
            line = line.child(conn_cell(cx, rule, 180., false, false, false));
        }
        if cols.process {
            line = line.child(conn_cell(cx, process, 150., false, false, false));
        }
        if cols.time {
            line = line.child(conn_cell(cx, time, 150., true, false, false));
        }
        if cols.source {
            line = line.child(conn_cell(cx, source, 168., false, false, false));
        }
        if cols.kind {
            line = line.child(conn_cell(cx, kind, 120., false, false, false));
        }
        line.into_any_element()
    }

    fn connection_item(&mut self, row: ConnectionRow, closed_tab: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let id = row.id.clone();
        let open_id = id.clone();
        let close_id = id.clone();
        let host = dash(&row.host);
        let mut tags = Vec::new();
        if !row.network.is_empty() {
            tags.push(row.network.clone());
        }
        if !row.kind.is_empty() {
            tags.push(row.kind.clone());
        }
        if !row.process.is_empty() {
            tags.push(row.process.clone());
        }
        let chains = display_chains(&row.chains);
        if !chains.is_empty() {
            tags.push(chains);
        }
        if !row.start.is_empty() {
            tags.push(relative_time(&row.start, self.en()));
        }
        if row.download_speed > 0 || row.upload_speed > 0 {
            tags.push(format!("\u{2193} {}  \u{2191} {}", speed(row.download_speed), speed(row.upload_speed)));
        }
        let close_label = self.say("关闭连接", "Close Connection").to_string();
        let mut item = h_flex()
            .w_full()
            .min_h(px(56.))
            .px(px(12.))
            .py(px(8.))
            .gap_2()
            .items_center()
            .rounded(px(8.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                this.set_mark("conn-detail", open_id.clone());
                cx.notify();
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(div().text_sm().text_ellipsis().text_color(ink(cx)).child(host))
                    .child(h_flex().flex_wrap().gap_1().children(tags.into_iter().map(|text| {
                        div().px(px(6.)).rounded(px(4.)).border_1().border_color(line(cx)).text_xs().text_color(muted(cx)).child(text)
                    }))),
            );
        if !closed_tab {
            item = item.child(
                Button::new(SharedString::from(format!("close-{close_id}")))
                    .xsmall()
                    .ghost()
                    .label(close_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.mark_text("conn-detail") == close_id {
                            this.set_mark("conn-detail", "");
                        }
                        this.forget_held(&close_id);
                        this.send(crate::model::Cmd::CloseConnection(close_id.clone()));
                        cx.notify();
                    })),
            );
        }
        item.into_any_element()
    }

    fn connection_detail(&mut self, row: ConnectionRow, closed_tab: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let id = row.id.clone();
        let title = dash(&row.host);
        let time = relative_time(&row.start, self.en());
        let chains = display_chains(&row.chains);
        v_flex()
            .gap_1()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(h_flex().justify_between().items_center().gap_2().child(div().flex_1().min_w(px(0.)).font_semibold().text_ellipsis().child(title)).child(
                Button::new("close-detail").ghost().xsmall().label(self.say("关闭", "Close")).on_click(cx.listener(|this, _, _, cx| {
                    this.set_mark("conn-detail", "");
                    cx.notify();
                })),
            ))
            .child(detail_kv(cx, self.say("主机", "Host"), row.host))
            .child(detail_kv(cx, self.say("下载量", "Downloaded"), bytes(row.download)))
            .child(detail_kv(cx, self.say("上传量", "Uploaded"), bytes(row.upload)))
            .child(detail_kv(cx, self.say("下载速度", "Download speed"), speed(row.download_speed)))
            .child(detail_kv(cx, self.say("上传速度", "Upload speed"), speed(row.upload_speed)))
            .child(detail_kv(cx, self.say("目标地址", "Destination"), row.destination.clone()))
            .child(detail_kv(cx, self.say("链路", "Chains"), chains))
            .child(detail_kv(cx, self.say("规则", "Rule"), row.rule))
            .child(detail_kv(cx, self.say("进程", "Process"), row.process))
            .child(detail_kv(cx, self.say("连接时间", "Time"), time))
            .child(detail_kv(cx, self.say("源地址", "Source"), row.source))
            .child(detail_kv(cx, self.say("网络", "Network"), row.network))
            .child(detail_kv(cx, self.say("类型", "Type"), row.kind))
            .when(!closed_tab, |this| {
                this.child(Button::new(SharedString::from(format!("detail-close-{id}"))).small().danger().label(self.say("关闭连接", "Close Connection")).on_click(cx.listener(move |this, _, _, cx| {
                    this.forget_held(&id);
                    this.send(crate::model::Cmd::CloseConnection(id.clone()));
                    this.set_mark("conn-detail", "");
                    cx.notify();
                })))
            })
    }
}

fn dash(value: &str) -> String {
    if value.is_empty() { "—".into() } else { value.to_string() }
}

fn display_chains(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = raw.split(" -> ").filter(|part| !part.is_empty()).collect();
    if parts.len() <= 1 { raw.to_string() } else { parts.into_iter().rev().collect::<Vec<_>>().join(" / ") }
}

fn type_label(row: &ConnectionRow) -> String {
    if row.kind.is_empty() && row.network.is_empty() { String::new() } else { format!("{}({})", row.kind, row.network) }
}

fn start_epoch(value: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(value).map(|time| time.timestamp()).unwrap_or(0)
}

fn relative_time(start: &str, en: bool) -> String {
    if start.is_empty() {
        return "—".into();
    }
    let Ok(time) = chrono::DateTime::parse_from_rfc3339(start) else {
        return start.to_string();
    };
    let secs = chrono::Utc::now().signed_duration_since(time.with_timezone(&chrono::Utc)).num_seconds();
    if secs < 0 {
        return if en { "in a few seconds".into() } else { "几秒内".into() };
    }
    let secs = secs as u64;
    if secs <= 44 {
        return if en { "a few seconds ago".into() } else { "几秒前".into() };
    }
    if secs < 90 {
        return if en { "a minute ago".into() } else { "1 分钟前".into() };
    }
    let minutes = secs / 60;
    if minutes <= 44 {
        return if en { format!("{minutes} minutes ago") } else { format!("{minutes} 分钟前") };
    }
    if minutes < 90 {
        return if en { "an hour ago".into() } else { "1 小时前".into() };
    }
    let hours = secs / 3600;
    if hours <= 21 {
        return if en { format!("{hours} hours ago") } else { format!("{hours} 小时前") };
    }
    if hours < 36 {
        return if en { "a day ago".into() } else { "1 天前".into() };
    }
    let days = secs / 86_400;
    if days <= 25 {
        return if en { format!("{days} days ago") } else { format!("{days} 天前") };
    }
    if days < 45 {
        return if en { "a month ago".into() } else { "1 个月前".into() };
    }
    let months = days / 30;
    if months <= 10 {
        let months = months.max(2);
        return if en { format!("{months} months ago") } else { format!("{months} 个月前") };
    }
    if months < 18 {
        return if en { "a year ago".into() } else { "1 年前".into() };
    }
    let years = (days / 365).max(2);
    if en { format!("{years} years ago") } else { format!("{years} 年前") }
}

fn encode_rows(rows: &[ConnectionRow]) -> String {
    rows.iter()
        .map(|row| {
            let upload = row.upload.to_string();
            let download = row.download.to_string();
            let upload_speed = row.upload_speed.to_string();
            let download_speed = row.download_speed.to_string();
            [
                row.id.as_str(),
                row.host.as_str(),
                row.process.as_str(),
                row.network.as_str(),
                row.kind.as_str(),
                row.rule.as_str(),
                row.chains.as_str(),
                upload.as_str(),
                download.as_str(),
                row.source.as_str(),
                row.start.as_str(),
                row.destination.as_str(),
                upload_speed.as_str(),
                download_speed.as_str(),
            ]
            .join("\u{1f}")
        })
        .collect::<Vec<_>>()
        .join("\u{1e}")
}

fn decode_rows(raw: &str) -> Vec<ConnectionRow> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.split('\u{1e}')
        .filter_map(|record| {
            let fields: Vec<&str> = record.split('\u{1f}').collect();
            if fields.len() != 11 && fields.len() != 14 {
                return None;
            }
            Some(ConnectionRow {
                id: fields[0].to_string(),
                host: fields[1].to_string(),
                process: fields[2].to_string(),
                network: fields[3].to_string(),
                kind: fields[4].to_string(),
                rule: fields[5].to_string(),
                chains: fields[6].to_string(),
                upload: fields[7].parse().unwrap_or(0),
                download: fields[8].parse().unwrap_or(0),
                source: fields[9].to_string(),
                start: fields[10].to_string(),
                destination: fields.get(11).unwrap_or(&"").to_string(),
                upload_speed: fields.get(12).and_then(|text| text.parse().ok()).unwrap_or(0),
                download_speed: fields.get(13).and_then(|text| text.parse().ok()).unwrap_or(0),
            })
        })
        .collect()
}

fn conn_cell(cx: &mut Context<VergeApp>, value: String, width: f32, right: bool, grow: bool, strong: bool) -> gpui_kit::AnyElement {
    let mut cell = div().text_xs().text_ellipsis();
    cell = if grow { cell.flex_1().min_w(px(width)) } else { cell.w(px(width)).flex_none() };
    if right {
        cell = cell.text_right();
    }
    cell = if strong { cell.text_color(ink(cx)) } else { cell.text_color(muted(cx)) };
    cell.child(value).into_any_element()
}

fn detail_kv(cx: &mut Context<VergeApp>, name: &str, value: String) -> impl IntoElement {
    h_flex()
        .justify_between()
        .gap_3()
        .child(div().text_xs().text_color(muted(cx)).child(name.to_string()))
        .child(div().flex_1().min_w(px(0.)).text_xs().text_right().text_ellipsis().child(if value.is_empty() { "—".into() } else { value }))
}

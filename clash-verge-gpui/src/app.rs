use crate::style::*;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, SharedString, Window,
    div, px, rgb,
};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, Theme, ThemeMode, TitleBar, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{InteractiveElement as _, MouseButton};

use crate::bridge::{self, open_url};
use crate::model::*;
use crate::widgets::{self, accent, card_bg, ink, line, muted, page_bg, side_bg};

pub struct VergeApp {
    pub page: Page,
    pub collapsed: bool,
    pub snap: Snapshot,
    pub notice: Option<(bool, String, Instant)>,
    pub delays: HashMap<String, i64>,
    pub testing: HashMap<String, bool>,
    pub traffic_up: u64,
    pub traffic_down: u64,
    pub memory: u64,
    pub history: VecDeque<(u64, u64)>,
    pub update_url: String,
    pub logs: VecDeque<LogLine>,
    pub ip: Option<IpInfo>,
    pub sites: HashMap<String, String>,
    pub unlocks: Vec<UnlockRow>,
    pub unlock_busy: bool,
    pub chain_on: bool,
    pub chain: Vec<String>,
    pub chain_ready: bool,
    pub viewer_title: String,
    pub viewer_uid: Option<String>,
    pub viewer_open: bool,
    pub viewer_cache: String,
    pub viewer_body: Option<Entity<TextareaState>>,
    pub home_settings: bool,
    pub secret_visible: bool,
    pub seeded: bool,
    pub proxy_query: String,
    pub rule_query: String,
    pub conn_query: String,
    pub log_query: String,
    pub name_draft: String,
    pub log_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub import_input: Entity<InputState>,
    pub proxy_input: Entity<InputState>,
    pub rule_input: Entity<InputState>,
    pub conn_input: Entity<InputState>,
    pub port_input: Entity<InputState>,
    pub latency_input: Entity<InputState>,
    pub bypass_input: Entity<InputState>,
    pub webdav_url: Entity<InputState>,
    pub webdav_user: Entity<InputState>,
    pub webdav_pass: Entity<InputState>,
    pub socks_input: Entity<InputState>,
    pub http_input: Entity<InputState>,
    pub hotkey_input: Entity<InputState>,
    pub web_input: Entity<InputState>,
    pub host_input: Entity<InputState>,
    pub tunnel_addr: Entity<InputState>,
    pub tunnel_target: Entity<InputState>,
    pub tunnel_proxy: Entity<InputState>,
    pub dns_body: Option<Entity<TextareaState>>,
    pub edit_a: Entity<InputState>,
    pub edit_b: Entity<InputState>,
    pub edit_c: Entity<InputState>,
    pub editor_primary: Vec<EditorRow>,
    pub editor_extra: Vec<EditorRow>,
    pub editor_removed: Vec<String>,
    pub hotkey_focus: FocusHandle,
    pub hotkey_keys: Vec<String>,
    pub dns_flags: HashMap<String, bool>,
    pub dns_inputs: HashMap<String, Entity<InputState>>,
    pub dns_enhanced: String,
    pub dns_filter_mode: String,
    cmd_tx: std::sync::mpsc::Sender<Cmd>,
    event_rx: std::sync::mpsc::Receiver<Event>,
    pending_seed: Option<Seed>,
    pub marks: HashMap<String, String>,
    pub closed: VecDeque<ConnectionRow>,
    conn_seen: Instant,
    pub nav_menu: bool,
}

impl VergeApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (cmd_tx, event_rx) = bridge::spawn();
        let _ = cmd_tx.send(Cmd::Refresh);
        let import_input = cx.new(|cx| InputState::new(window, cx).placeholder("订阅链接或本地文件"));
        let proxy_input = cx.new(|cx| InputState::new(window, cx).placeholder("过滤节点"));
        let rule_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索规则"));
        let conn_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索连接"));
        let log_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索日志"));
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("名称"));
        let port_input = cx.new(|cx| InputState::new(window, cx).placeholder("混合端口"));
        let latency_input = cx.new(|cx| InputState::new(window, cx).placeholder("延迟测试链接"));
        let bypass_input = cx.new(|cx| InputState::new(window, cx).placeholder("绕过规则"));
        let webdav_url = cx.new(|cx| InputState::new(window, cx).placeholder("WebDAV 地址"));
        let webdav_user = cx.new(|cx| InputState::new(window, cx).placeholder("用户名"));
        let webdav_pass = cx.new(|cx| InputState::new(window, cx).placeholder("密码"));
        let socks_input = cx.new(|cx| InputState::new(window, cx).placeholder("SOCKS 端口"));
        let http_input = cx.new(|cx| InputState::new(window, cx).placeholder("HTTP 端口"));
        let hotkey_input = cx.new(|cx| InputState::new(window, cx).placeholder("例如 Ctrl+Shift+A"));
        let web_input = cx.new(|cx| InputState::new(window, cx).placeholder("网页界面地址"));
        let host_input = cx.new(|cx| InputState::new(window, cx).placeholder("代理主机"));
        let tunnel_addr = cx.new(|cx| InputState::new(window, cx).placeholder("本地地址:端口"));
        let tunnel_target = cx.new(|cx| InputState::new(window, cx).placeholder("目标地址:端口"));
        let tunnel_proxy = cx.new(|cx| InputState::new(window, cx).placeholder("出站节点"));
        let edit_a = cx.new(|cx| InputState::new(window, cx).placeholder("名称"));
        let edit_b = cx.new(|cx| InputState::new(window, cx).placeholder("内容"));
        let edit_c = cx.new(|cx| InputState::new(window, cx).placeholder("策略或端口"));
        let hotkey_focus = cx.focus_handle();
        cx.subscribe_in(&proxy_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.proxy_query = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        cx.subscribe_in(&rule_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.rule_query = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        cx.subscribe_in(&conn_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.conn_query = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        cx.subscribe_in(&log_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.log_query = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        cx.subscribe_in(&name_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.name_draft = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
        cx.subscribe_in(&import_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let text = state.read(cx).value().to_string();
                this.send(Cmd::ImportProfile(text));
                cx.notify();
            }
        }).detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                if this.update(cx, |this, cx| {
                    if this.drain() {
                        cx.notify();
                    }
                }).is_err() { break; }
            }
        }).detach();
        Self {
            page: Page::Home,
            collapsed: false,
            snap: Snapshot::default(),
            notice: None,
            delays: HashMap::new(),
            testing: HashMap::new(),
            traffic_up: 0,
            traffic_down: 0,
            memory: 0,
            history: VecDeque::new(),
            update_url: String::new(),
            logs: VecDeque::new(),
            ip: None,
            sites: HashMap::new(),
            unlocks: Vec::new(),
            unlock_busy: false,
            chain_on: false,
            chain: Vec::new(),
            chain_ready: false,
            viewer_title: String::new(),
            viewer_uid: None,
            viewer_open: false,
            viewer_cache: String::new(),
            viewer_body: None,
            home_settings: false,
            secret_visible: false,
            seeded: false,
            proxy_query: String::new(),
            rule_query: String::new(),
            conn_query: String::new(),
            log_query: String::new(),
            name_draft: String::new(),
            log_input,
            name_input,
            import_input,
            proxy_input,
            rule_input,
            conn_input,
            port_input,
            latency_input,
            bypass_input,
            webdav_url,
            webdav_user,
            webdav_pass,
            socks_input,
            http_input,
            hotkey_input,
            web_input,
            host_input,
            tunnel_addr,
            tunnel_target,
            tunnel_proxy,
            dns_body: None,
            edit_a,
            edit_b,
            edit_c,
            editor_primary: Vec::new(),
            editor_extra: Vec::new(),
            editor_removed: Vec::new(),
            hotkey_focus,
            hotkey_keys: Vec::new(),
            dns_flags: HashMap::new(),
            dns_inputs: HashMap::new(),
            dns_enhanced: "fake-ip".into(),
            dns_filter_mode: "blacklist".into(),
            cmd_tx,
            event_rx,
            pending_seed: None,
            marks: HashMap::new(),
            closed: VecDeque::new(),
            conn_seen: Instant::now(),
            nav_menu: false,
        }
    }

    pub fn send(&self, cmd: Cmd) { let _ = self.cmd_tx.send(cmd); }

    pub fn en(&self) -> bool { self.snap.verge.english() }

    pub fn say<'a>(&self, zh: &'a str, en: &'a str) -> &'a str { if self.en() { en } else { zh } }

    pub fn core_status_label(&self) -> String {
        match self.snap.core_message.as_str() {
            "正在启动" => self.say("服务启动中...", "Starting service...").to_string(),
            "没有找到可用的内核" => self.say("代理服务未就绪", "Service is not ready").to_string(),
            "内核启动失败" => self.say("服务启动失败", "Failed to start service").to_string(),
            "内核没有响应" => self.say("服务无响应", "Service is not responding").to_string(),
            "还没有可用的配置" => self.say("尚未选择配置", "No profile selected").to_string(),
            "代理服务未运行" | "服务未启动" | "内核未运行" | "" => self.say("服务未启动", "Service stopped").to_string(),
            other => other.to_string(),
        }
    }

    pub fn toast(&mut self, ok: bool, text: impl Into<String>) { self.notice = Some((ok, text.into(), Instant::now())); }

    fn drain(&mut self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.event_rx.try_recv() {
            self.apply(event);
            changed = true;
        }
        if let Some((_, _, at)) = self.notice {
            if at.elapsed() > Duration::from_secs(4) {
                self.notice = None;
                changed = true;
            }
        }
        changed
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Snapshot(mut snap) => {
                let elapsed = self.conn_seen.elapsed().as_secs_f64().max(0.25);
                let previous = self.snap.connections.iter().map(|row| (row.id.clone(), row.upload, row.download)).collect::<Vec<_>>();
                self.conn_seen = Instant::now();
                for row in &mut snap.connections {
                    if let Some((_, up, down)) = previous.iter().find(|(id, _, _)| id == &row.id) {
                        row.upload_speed = ((row.upload.saturating_sub(*up)) as f64 / elapsed) as u64;
                        row.download_speed = ((row.download.saturating_sub(*down)) as f64 / elapsed) as u64;
                    }
                }
                if !self.chain_ready {
                    self.chain = snap.chain.clone();
                    self.chain_ready = true;
                }
                let alive: std::collections::HashSet<String> = snap.connections.iter().map(|row| row.id.clone()).collect();
                for row in self.snap.connections.drain(..) {
                    if !row.id.is_empty() && !alive.contains(&row.id) {
                        self.closed.push_front(row);
                    }
                }
                while self.closed.len() > 200 {
                    self.closed.pop_back();
                }
                self.collapsed = snap.verge.collapse_navbar;
                self.snap = snap;
            }
            Event::Notice { ok, text } => self.toast(ok, text),
            Event::Delay { name, ms } => { self.delays.insert(name.clone(), ms); self.testing.remove(&name); }
            Event::Delays(map) => {
                for (name, ms) in map { self.testing.remove(&name); self.delays.insert(name, ms); }
            }
            Event::Traffic { up, down } => {
                self.traffic_up = up;
                self.traffic_down = down;
                self.history.push_back((up, down));
                while self.history.len() > 600 {
                    self.history.pop_front();
                }
            }
            Event::UpdateAvailable { url } => self.update_url = url,
            Event::Memory(value) => self.memory = value,
            Event::Log(line) => {
                self.logs.push_back(line);
                if self.logs.len() > 400 { self.logs.pop_front(); }
            }
            Event::ClearLogs => self.logs.clear(),
            Event::Ip(info) => self.ip = Some(info),
            Event::Site { name, text } => { self.sites.insert(name, text); }
            Event::UnlockItem(row) => {
                self.marks.remove(&format!("unlock-busy-{}", row.name));
                if let Some(slot) = self.unlocks.iter_mut().find(|item| item.name.eq_ignore_ascii_case(&row.name)) {
                    *slot = row;
                } else {
                    self.unlocks.push(row);
                }
            }
            Event::Unlocks(rows) => {
                self.marks.retain(|key, _| !key.starts_with("unlock-busy-"));
                if !rows.is_empty() {
                    self.unlocks = rows;
                }
                self.unlock_busy = false;
            }
            Event::Viewer { title, body, profile_uid } => {
                self.viewer_title = title;
                self.viewer_uid = profile_uid;
                self.viewer_open = true;
                self.viewer_body = None;
                self.pending_seed = self.pending_seed.clone();
                self.viewer_cache = body;
                self.marks.remove("editor-ready");
            }
            Event::Seed(seed) => self.pending_seed = Some(seed),
        }
    }

    pub fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drain();
        self.sync_theme(cx);
        if let Some(seed) = self.pending_seed.clone() {
            if !self.seeded {
                set_input(&self.port_input, &seed.port, window, cx);
                set_input(&self.latency_input, &seed.latency_url, window, cx);
                set_input(&self.bypass_input, &seed.bypass, window, cx);
                set_input(&self.webdav_url, &seed.webdav_url, window, cx);
                set_input(&self.webdav_user, &seed.webdav_user, window, cx);
                set_input(&self.webdav_pass, &seed.webdav_pass, window, cx);
                set_input(&self.socks_input, &seed.socks, window, cx);
                set_input(&self.http_input, &seed.http, window, cx);
                set_input(&self.host_input, &seed.host, window, cx);
                self.seeded = true;
            }
            self.pending_seed = None;
        }
        if self.viewer_open && self.viewer_body.is_none() {
            let body = self.viewer_cache.clone();
            self.viewer_body = Some(cx.new(|cx| {
                let mut state = TextareaState::new(window, cx);
                state.set_value(body, window, cx);
                state
            }));
        }
    }

    fn sync_theme(&self, cx: &mut App) {
        let mode = match self.snap.verge.theme_mode.as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        };
        if let Some(mode) = mode {
            if Theme::global(cx).mode != mode { Theme::change(mode, None, cx); }
        }
    }

    pub fn delay_of(&self, name: &str) -> Option<i64> { self.delays.get(name).copied().or_else(|| self.snap.groups.iter().flat_map(|group| group.nodes.iter()).find(|node| node.name == name).and_then(|node| node.delay)) }

    pub fn testing(&self, name: &str) -> bool { self.testing.contains_key(name) }

    pub fn marked(&self, key: &str) -> bool {
        matches!(self.marks.get(key).map(String::as_str), Some("1"))
    }

    pub fn mark_text(&self, key: &str) -> String {
        self.marks.get(key).cloned().unwrap_or_default()
    }

    pub fn set_mark(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.marks.insert(key.into(), value.into());
    }

    pub fn toggle_mark(&mut self, key: &str) {
        let next = if self.marked(key) { "0" } else { "1" };
        self.marks.insert(key.to_string(), next.into());
    }

    fn card_label(&self, zh: &str) -> String {
        let en = match zh {
            "订阅卡" => "Profile",
            "当前代理卡" => "Current proxy",
            "网络设置卡" => "Network",
            "代理模式卡" => "Mode",
            "流量统计卡" => "Traffic",
            "网站测试卡" => "Tests",
            "IP 信息卡" => "IP info",
            "服务运行信息卡" | "Clash 信息卡" => "Service info",
            "系统信息卡" => "System info",
            _ => zh,
        };
        let mapped_zh = match zh {
            "Clash 信息卡" => "服务信息卡",
            _ => zh,
        };
        self.say(mapped_zh, en).to_string()
    }

    fn move_nav(&mut self, page: Page, up: bool) {
        let mut pages = self.nav_pages();
        let Some(index) = pages.iter().position(|item| *item == page) else { return; };
        let target = if up { index.saturating_sub(1) } else { (index + 1).min(pages.len().saturating_sub(1)) };
        if target != index {
            pages.swap(index, target);
        }
        let order = pages.into_iter().map(Page::id).collect::<Vec<_>>().join(",");
        self.set_mark("menu-order", order);
    }

    pub fn nav_pages(&self) -> Vec<Page> {
        let raw = self.mark_text("menu-order");
        if raw.is_empty() {
            return Page::ALL.to_vec();
        }
        let mut pages = Vec::new();
        for id in raw.split(',') {
            if let Some(page) = Page::ALL.into_iter().find(|page| page.id() == id) {
                if !pages.contains(&page) {
                    pages.push(page);
                }
            }
        }
        for page in Page::ALL {
            if !pages.contains(&page) {
                pages.push(page);
            }
        }
        pages
    }
}

pub(crate) fn set_input(input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_value(value.to_string(), window, cx));
}

impl Render for VergeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare(window, cx);
        let english = self.en();
        v_flex().size_full().overflow_hidden().bg(page_bg(cx)).text_color(ink(cx)).font_family("Segoe UI")
            .child(TitleBar::new())
            .child(
                div().flex().flex_row().flex_1().w_full().min_w(px(0.)).min_h(px(0.)).overflow_hidden()
                    .child(self.sidebar(english, cx))
                    .child(div().flex().flex_col().flex_1().h_full().min_w(px(0.)).min_h(px(0.)).overflow_hidden().child(self.body(window, cx))),
            )
            .children(self.notice_bar(cx))
            .children(self.viewer_layer(window, cx))
            .children(if self.home_settings { Some(self.home_settings_layer(cx)) } else { None })
            .children(self.net_settings_layer(cx))
            .children(self.home_menu_layer(window, cx))
    }
}

impl VergeApp {
    fn sidebar(&self, english: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let width = if self.collapsed { px(72.) } else { px(200.) };
        v_flex().w(width).h_full().flex_none().bg(side_bg(cx)).border_r_1().border_color(line(cx))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                this.nav_menu = true;
                cx.notify();
            }))
            .child(self.logo(cx))
            .when(self.marked("menu-unlocked") && !self.collapsed, |this| {
                this.child(div().mx(px(12.)).mb(px(6.)).px(px(8.)).py(px(4.)).rounded(px(6.)).bg(rgb(0xFF9F0A)).text_color(rgb(0xffffff)).text_xs().text_center().child(self.say("菜单排序模式", "Reorder mode")))
            })
            .child({
                let items: Vec<_> = self.nav_pages().into_iter().map(|page| self.nav_button(page, english, cx)).collect();
                v_flex().flex_1().pt(px(4.)).children(items)
            })
            .when(self.nav_menu, |this| this.child(self.nav_menu(cx)))
            .when(!self.collapsed, |this| this.child(self.traffic_box(cx)))
    }

    fn logo(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cat = if widgets::dark(cx) { "brand/cat-dark.svg" } else { "brand/cat-light.svg" };
        let update = self.update_url.clone();
        h_flex().h(px(58.)).px(px(16.)).items_center().gap_2().flex_none()
            .child(
                div().relative().w(px(32.)).h(px(32.)).flex_none()
                    .child(gpui_kit::svg().path(cat).w(px(32.)).h(px(32.)))
                    .when(!update.is_empty(), |this| {
                        let update = update.clone();
                        this.child(
                            div()
                                .absolute()
                                .top(px(0.))
                                .right(px(0.))
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(4.))
                                .bg(rgb(0xFF453A))
                                .on_mouse_down(MouseButton::Left, move |_, _, _| open_url(&update)),
                        )
                    }),
            )
            .when(!self.collapsed, |this| this.child(div().text_sm().font_semibold().child("Clash Verge")))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.nav_menu = false;
                cx.notify();
            }))
    }

    fn nav_button(&self, page: Page, english: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let selected = self.page == page;
        let bg = if selected { accent(cx).opacity(0.15) } else { side_bg(cx) };
        let unlocked = self.marked("menu-unlocked") && !self.collapsed;
        h_flex().h(px(40.)).mx(px(10.)).px(px(8.)).rounded(px(8.)).items_center().gap_1().bg(bg).cursor_pointer()
            .child(div().w(px(22.)).flex_shrink_0().items_center().justify_center().text_color(ink(cx)).child(Icon::new(page_icon(page)).small()))
            .when(!self.collapsed, |this| this.child(div().flex_1().min_w(px(0.)).text_sm().font_semibold().text_ellipsis().text_color(ink(cx)).child(page.label(english))))
            .when(unlocked, |this| {
                let up = page;
                let down = page;
                this.child(div().text_xs().px(px(4.)).child("↑").cursor_pointer().on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.move_nav(up, true);
                    cx.notify();
                })))
                .child(div().text_xs().px(px(4.)).child("↓").cursor_pointer().on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.move_nav(down, false);
                    cx.notify();
                })))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                if !this.marked("menu-unlocked") {
                    this.page = page;
                }
                this.nav_menu = false;
                cx.notify();
            }))
            .into_any_element()
    }

    fn nav_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().mx(px(10.)).mb(px(8.)).p(px(4.)).rounded(px(8.)).bg(card_bg(cx)).border_1().border_color(line(cx))
            .child(self.menu_item(if self.collapsed { self.say("展开导航栏", "Expand") } else { self.say("收起导航栏", "Collapse") }, cx.listener(|this, _, _, cx| {
                let next = !this.collapsed;
                this.collapsed = next;
                this.nav_menu = false;
                this.send(Cmd::SetCollapse(next));
                cx.notify();
            })))
            .child(self.menu_item(if self.marked("menu-unlocked") { self.say("锁定菜单排序", "Lock order") } else { self.say("解锁菜单排序", "Unlock order") }, cx.listener(|this, _, _, cx| {
                this.toggle_mark("menu-unlocked");
                this.nav_menu = false;
                cx.notify();
            })))
            .child(self.menu_item(self.say("恢复默认排序", "Restore order"), cx.listener(|this, _, _, cx| {
                this.marks.remove("menu-order");
                this.nav_menu = false;
                cx.notify();
            })))
    }

    fn menu_item(&self, label: &str, handler: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
        div().h(px(32.)).px(px(8.)).rounded(px(6.)).flex().items_center().text_sm().cursor_pointer().child(label.to_string())
            .on_mouse_down(MouseButton::Left, handler)
    }

    fn traffic_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let show_graph = self.snap.verge.traffic_graph && !self.collapsed;
        let show_memory = self.snap.verge.enable_memory;
        let is_running = self.snap.core_ok;
        v_flex().gap_1().px(px(16.)).pt(px(4.)).pb(px(12.)).flex_none()
            .when(show_graph, |this| this.child(self.sparkline(cx)))
            .child(self.meter(cx, IconName::ArrowUp, widgets::speed_parts(self.traffic_up), rgb(0xFF9F0A)))
            .child(self.meter(cx, IconName::ArrowDown, widgets::speed_parts(self.traffic_down), accent(cx)))
            .when(show_memory && !self.collapsed, |this| this.child(self.meter(cx, IconName::MemoryStick, widgets::byte_parts(self.memory), muted(cx))))
            .child(
                h_flex()
                    .w_full()
                    .mt(px(4.))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .gap_1()
                    .items_center()
                    .bg(if is_running { rgb(0x34C759).opacity(0.1) } else { rgb(0x8E8E93).opacity(0.12) })
                    .child(
                        div()
                            .w(px(6.))
                            .h(px(6.))
                            .rounded(px(3.))
                            .bg(if is_running { rgb(0x34C759) } else { rgb(0xFF9F0A) }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if is_running { rgb(0x34C759).into() } else { muted(cx) })
                            .child(if is_running {
                                self.say("服务运行中", "Service running").to_string()
                            } else {
                                self.core_status_label()
                            }),
                    ),
            )
    }

    fn sparkline(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let history: Vec<(u64, u64)> = self.history.iter().copied().collect();
        widgets::traffic_plot("side", &widgets::spark_window(&history), 56.0, false, "", "")
    }

    fn meter(&self, cx: &mut Context<Self>, icon: IconName, parts: (String, String), color: impl Into<gpui_kit::Hsla> + Clone) -> impl IntoElement {
        let color = color.into();
        h_flex().w_full().items_center().gap_1().h(px(18.))
            .child(div().w(px(18.)).flex_shrink_0().text_color(color).child(Icon::new(icon).xsmall()))
            .when(!self.collapsed, |this| this.child(div().flex_1().min_w(px(0.)).text_xs().text_ellipsis().text_color(color).child(parts.0)))
            .when(!self.collapsed, |this| this.child(div().flex_shrink_0().text_xs().text_color(muted(cx)).child(parts.1)))
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: gpui_kit::AnyElement = match self.page {
            Page::Home => self.home_page(cx).into_any_element(),
            Page::Proxies => self.proxies_page(cx).into_any_element(),
            Page::Profiles => self.profiles_page(window, cx).into_any_element(),
            Page::Connections => self.connections_page(window, cx).into_any_element(),
            Page::Rules => self.rules_page(window, cx).into_any_element(),
            Page::Logs => self.logs_page(cx).into_any_element(),
            Page::Unlock => self.unlock_page(cx).into_any_element(),
            Page::Settings => self.settings_page(window, cx).into_any_element(),
        };
        div().size_full().child(content)
    }

    fn notice_bar(&self, _cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.notice.as_ref().map(|(ok, text, _)| {
            let place = self.snap.verge.notice_position.as_str();
            let display_text = if text == "内核未运行" {
                self.say("代理服务未运行", "Proxy service is not running").to_string()
            } else if text == "没有找到可用的内核" {
                self.say("代理服务未就绪", "Service is not ready").to_string()
            } else {
                text.clone()
            };
            let color: gpui_kit::Hsla = if *ok { rgb(0x34C759).into() } else { rgb(0xEE443A).into() };
            let pill = div()
                .px(px(14.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(color)
                .text_color(rgb(0xffffff))
                .text_xs()
                .font_semibold()
                .child(display_text);
            let mut bar = h_flex().absolute().right(px(32.)).child(pill);
            if place.contains("bottom") { bar.bottom(px(20.)) } else { bar.top(px(164.)) }
        })
    }

    fn viewer_layer(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.viewer_open { return None; }
        let title = self.viewer_title.clone();
        let uid = self.viewer_uid.clone();
        let body = self.viewer_body.clone();
        let structured = matches!(self.mark_text("profile-editor").as_str(), "rules" | "nodes" | "groups");
        let height = if structured { px(640.) } else { px(520.) };
        Some(div().absolute().inset_0().bg(rgb(0x000000).opacity(0.45)).items_center().justify_center().child(
            v_flex().w(px(760.)).h(height).bg(card_bg(cx)).rounded(px(12.)).p(px(14.)).gap_2()
                .child(h_flex().justify_between().items_center().child(div().font_semibold().child(title.clone())).child(Button::new("close-viewer").ghost().small().label(self.say("关闭", "Close")).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.viewer_open = false;
                    this.viewer_body = None;
                    this.set_mark("profile-editor", "");
                    this.marks.remove("editor-ready");
                    cx.notify();
                }))))
                .child(if structured { self.profile_editor(cx) } else if let Some(body) = body { Textarea::new(&body).h(px(400.)).into_any_element() } else { div().flex_1().child(self.viewer_cache.clone()).into_any_element() })
                .when(uid.is_some() && !structured, |this| this.child(Button::new("save-viewer").primary().small().label(self.say("保存", "Save")).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let (Some(uid), Some(body)) = (this.viewer_uid.clone(), this.viewer_body.clone()) {
                        let text = body.read(cx).value().to_string();
                        this.send(Cmd::SaveProfileFile { uid, body: text });
                        this.viewer_open = false;
                        this.viewer_body = None;
                    }
                    cx.notify();
                }))))
        ))
    }

    fn home_settings_layer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.snap.verge.home_cards.clone();
        div().absolute().inset_0().bg(rgb(0x000000).opacity(0.45)).items_center().justify_center().child(
            v_flex().w(px(360.)).bg(card_bg(cx)).rounded(px(12.)).p(px(14.)).gap_2()
                .child(div().font_semibold().child(self.say("首页设置", "Home cards")))
                .children(cards.pairs().into_iter().map(|(key, label, on)| {
                    let key = key.to_string();
                    let label = self.card_label(label);
                    Switch::new(SharedString::from(format!("card-{key}"))).checked(on).label(label).on_change(cx.listener(move |this, checked, _, cx| {
                        this.send(Cmd::SetHomeCard { key: key.clone(), on: *checked });
                        cx.notify();
                    }))
                }))
                .child(Button::new("close-home-settings").primary().small().label(self.say("完成", "Done")).on_click(cx.listener(|this, _: &ClickEvent, _, cx| { this.home_settings = false; cx.notify(); })))
        )
    }
}

fn page_icon(page: Page) -> IconName {
    match page {
        Page::Home => IconName::House,
        Page::Proxies => IconName::Wifi,
        Page::Profiles => IconName::Layers,
        Page::Connections => IconName::Globe,
        Page::Rules => IconName::GitFork,
        Page::Logs => IconName::ScrollText,
        Page::Unlock => IconName::LockOpen,
        Page::Settings => IconName::Settings,
    }
}

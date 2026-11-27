use crate::motion;
use crate::style::*;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant, SystemTime};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, SharedString, Window, WindowControlArea,
    div, px, rgb,
};

use crate::bridge::{self, open_url};
use crate::model::*;
use crate::widgets::{
    self, accent, card_bg, danger_color, hover_bg, ink, line, line_strong, muted, page_bg, side_bg,
    subtle, success_color, well_bg,
};

pub struct VergeApp {
    pub page: Page,
    pub page_epoch: u64,
    pub start_page_applied: bool,
    pub collapsed: bool,
    pub snap: Snapshot,
    pub toasts: Vec<ToastItem>,
    pub toast_seq: u64,
    pub delays: HashMap<String, i64>,
    pub jobs: HashMap<String, u32>,
    pub job_extra: HashMap<String, VecDeque<Vec<String>>>,
    pub traffic_up: u64,
    pub traffic_down: u64,
    pub memory: u64,
    pub history: VecDeque<(u64, u64)>,
    frozen_history: Option<VecDeque<(u64, u64)>>,
    window_active: bool,
    pub update_url: String,
    pub update_asset: String,
    pub update_busy: bool,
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
    pub seeded: bool,
    pub proxy_query: String,
    pub rule_query: String,
    pub conn_query: String,
    pub log_query: String,
    pub settings_query: String,
    pub name_draft: String,
    pub root_focus: FocusHandle,
    pub log_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub url_input: Entity<InputState>,
    pub desc_input: Entity<InputState>,
    pub ua_input: Entity<InputState>,
    pub interval_input: Entity<InputState>,
    pub timeout_input: Entity<InputState>,
    pub tun_device: Entity<InputState>,
    pub tun_dns: Entity<InputState>,
    pub tun_exclude: Entity<InputState>,
    pub tun_mtu_input: Entity<InputState>,
    pub webdav_files: Vec<String>,
    auto_delay_at: Option<Instant>,
    window_action: Option<String>,
    pub import_input: Entity<InputState>,
    pub proxy_input: Entity<InputState>,
    pub rule_input: Entity<InputState>,
    pub conn_input: Entity<InputState>,
    pub settings_search_input: Entity<InputState>,
    pub conn_rule_input: Entity<InputState>,
    pub port_input: Entity<InputState>,
    pub latency_input: Entity<InputState>,
    pub bypass_input: Entity<InputState>,
    pub webdav_url: Entity<InputState>,
    pub webdav_user: Entity<InputState>,
    pub webdav_pass: Entity<InputState>,
    pub socks_input: Entity<InputState>,
    pub http_input: Entity<InputState>,
    pub web_input: Entity<InputState>,
    pub host_input: Entity<InputState>,
    pub tunnel_addr: Entity<InputState>,
    pub tunnel_target: Entity<InputState>,
    pub tunnel_proxy: Entity<InputState>,
    pub edit_a: Entity<InputState>,
    pub edit_b: Entity<InputState>,
    pub edit_c: Entity<InputState>,
    pub edit_find: Entity<InputState>,
    pub editor_query: String,
    pub editor_primary: Vec<EditorRow>,
    pub editor_extra: Vec<EditorRow>,
    pub editor_removed: Vec<String>,
    pub hotkey_focus: FocusHandle,
    pub hotkey_keys: Vec<String>,
    pub dns_flags: HashMap<String, bool>,
    pub dns_inputs: HashMap<String, Entity<InputState>>,
    pub dns_enhanced: String,
    pub dns_filter_mode: String,
    cmd_tx: std::sync::mpsc::Sender<Work>,
    event_rx: std::sync::mpsc::Receiver<Event>,
    pending_seed: Option<Seed>,
    pub marks: HashMap<String, String>,
    pub closed: VecDeque<ConnectionRow>,
    conn_seen: Instant,
    pub nav_menu: bool,
    pub ifaces: Vec<NetIface>,
    pub iface_v6: bool,
    pub group_inputs: HashMap<String, Entity<InputState>>,
    pub node_inputs: HashMap<String, Entity<InputState>>,
    pub latency_inputs: HashMap<String, Entity<InputState>>,
    pub filter_inputs: HashMap<String, Entity<InputState>>,
    pub proxy_heads: HashMap<String, ProxyHeadState>,
    pub proxy_head_profile: String,
    pub test_name: Entity<InputState>,
    pub test_url: Entity<InputState>,
    pub test_icon: Entity<InputState>,
    pub redir_input: Entity<InputState>,
    pub tproxy_input: Entity<InputState>,
    pub controller_input: Entity<InputState>,
    pub secret_input: Entity<InputState>,
    pub cors_input: Entity<InputState>,
    pub theme_inputs: HashMap<String, Entity<InputState>>,
    pub theme_css: Option<Entity<TextareaState>>,
    pub booted: SystemTime,
}

impl VergeApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (cmd_tx, event_rx) = bridge::spawn();
        let _ = cmd_tx.send(Work { job: None, cmd: Cmd::Refresh });
        let import_input = cx.new(|cx| InputState::new(window, cx).placeholder("订阅链接或本地文件"));
        let proxy_input = cx.new(|cx| InputState::new(window, cx).placeholder("过滤节点..."));
        let rule_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索规则..."));
        let conn_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索连接..."));
        let log_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索日志..."));
        let settings_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索设置..."));
        let conn_rule_input = cx.new(|cx| InputState::new(window, cx).placeholder("域名、进程或 CIDR"));
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("名称"));
        let url_input = cx.new(|cx| InputState::new(window, cx).placeholder("订阅链接"));
        let desc_input = cx.new(|cx| InputState::new(window, cx).placeholder("描述"));
        let ua_input = cx.new(|cx| InputState::new(window, cx).placeholder("User-Agent"));
        let interval_input = cx.new(|cx| InputState::new(window, cx).placeholder("分钟，留空为不自动更新"));
        let timeout_input = cx.new(|cx| InputState::new(window, cx).placeholder("秒，默认 20"));
        let tun_device = cx.new(|cx| InputState::new(window, cx).placeholder("Mihomo"));
        let tun_dns = cx.new(|cx| InputState::new(window, cx).placeholder("any:53"));
        let tun_exclude = cx.new(|cx| InputState::new(window, cx).placeholder("192.168.0.0/16"));
        let tun_mtu_input = cx.new(|cx| InputState::new(window, cx).placeholder("1500"));
        let port_input = cx.new(|cx| InputState::new(window, cx).placeholder("混合端口"));
        let latency_input = cx.new(|cx| InputState::new(window, cx).placeholder("延迟测试链接"));
        let bypass_input = cx.new(|cx| InputState::new(window, cx).placeholder("绕过规则"));
        let webdav_url = cx.new(|cx| InputState::new(window, cx).placeholder("WebDAV 地址"));
        let webdav_user = cx.new(|cx| InputState::new(window, cx).placeholder("用户名"));
        let webdav_pass = cx.new(|cx| InputState::new(window, cx).placeholder("密码"));
        let socks_input = cx.new(|cx| InputState::new(window, cx).placeholder("SOCKS 端口"));
        let http_input = cx.new(|cx| InputState::new(window, cx).placeholder("HTTP 端口"));
        let web_input = cx.new(|cx| InputState::new(window, cx).placeholder("网页界面地址"));
        let host_input = cx.new(|cx| InputState::new(window, cx).placeholder("代理主机"));
        let tunnel_addr = cx.new(|cx| InputState::new(window, cx).placeholder("本地地址:端口"));
        let tunnel_target = cx.new(|cx| InputState::new(window, cx).placeholder("目标地址:端口"));
        let tunnel_proxy = cx.new(|cx| InputState::new(window, cx).placeholder("出站节点"));
        let edit_a = cx.new(|cx| InputState::new(window, cx).placeholder("名称"));
        let edit_b = cx.new(|cx| InputState::new(window, cx).placeholder("内容"));
        let edit_c = cx.new(|cx| InputState::new(window, cx).placeholder("策略或端口"));
        let edit_find = cx.new(|cx| InputState::new(window, cx).placeholder("搜索"));
        let test_name = cx.new(|cx| InputState::new(window, cx).placeholder("名称"));
        let test_url = cx.new(|cx| InputState::new(window, cx).placeholder("测试地址"));
        let test_icon = cx.new(|cx| InputState::new(window, cx).placeholder("图标"));
        let redir_input = cx.new(|cx| InputState::new(window, cx).placeholder("Redir 透明代理端口"));
        let tproxy_input = cx.new(|cx| InputState::new(window, cx).placeholder("Tproxy 透明代理端口"));
        let controller_input = cx.new(|cx| InputState::new(window, cx).placeholder("127.0.0.1:9097"));
        let secret_input = cx.new(|cx| InputState::new(window, cx).placeholder("访问密钥"));
        let cors_input = cx.new(|cx| InputState::new(window, cx).placeholder("允许的来源"));
        let root_focus = cx.focus_handle();
        let hotkey_focus = cx.focus_handle();

        cx.subscribe_in(&edit_find, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.editor_query = state.read(cx).value().to_string();
                cx.notify();
            }
        }).detach();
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
        cx.subscribe_in(&settings_search_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.settings_query = state.read(cx).value().to_string();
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
                this.request("profile-import", Cmd::ImportProfile(text));
                cx.notify();
            }
        }).detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                if this.update(cx, |this, cx| {
                    let changed = this.drain();
                    let delay = this.tick_auto_delay();
                    if changed || delay {
                        cx.notify();
                    }
                }).is_err() {
                    break;
                }
            }
        }).detach();

        let app_entity = cx.weak_entity();
        window.on_window_should_close(cx, move |_window, cx| {
            app_entity.update(cx, |this, _cx| {
                if this.snap.verge.enable_tray_icon && crate::tray::hide_main() {
                    false
                } else {
                    this.send(Cmd::Quit);
                    false
                }
            }).unwrap_or(true)
        });

        Self {
            page: Page::Home,
            page_epoch: 0,
            start_page_applied: false,
            collapsed: false,
            snap: Snapshot::default(),
            toasts: Vec::new(),
            toast_seq: 0,
            delays: HashMap::new(),
            jobs: HashMap::new(),
            job_extra: HashMap::new(),
            traffic_up: 0,
            traffic_down: 0,
            memory: 0,
            history: VecDeque::new(),
            frozen_history: None,
            window_active: true,
            update_url: String::new(),
            update_asset: String::new(),
            update_busy: false,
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
            seeded: false,
            proxy_query: String::new(),
            rule_query: String::new(),
            conn_query: String::new(),
            log_query: String::new(),
            settings_query: String::new(),
            name_draft: String::new(),
            root_focus,
            log_input,
            name_input,
            url_input,
            desc_input,
            ua_input,
            interval_input,
            timeout_input,
            tun_device,
            tun_dns,
            tun_exclude,
            tun_mtu_input,
            webdav_files: Vec::new(),
            auto_delay_at: None,
            window_action: None,
            import_input,
            proxy_input,
            rule_input,
            conn_input,
            settings_search_input,
            conn_rule_input,
            port_input,
            latency_input,
            bypass_input,
            webdav_url,
            webdav_user,
            webdav_pass,
            socks_input,
            http_input,
            web_input,
            host_input,
            tunnel_addr,
            tunnel_target,
            tunnel_proxy,
            edit_a,
            edit_b,
            edit_c,
            edit_find,
            editor_query: String::new(),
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
            ifaces: Vec::new(),
            iface_v6: false,
            group_inputs: HashMap::new(),
            node_inputs: HashMap::new(),
            latency_inputs: HashMap::new(),
            filter_inputs: HashMap::new(),
            proxy_heads: HashMap::new(),
            proxy_head_profile: String::new(),
            test_name,
            test_url,
            test_icon,
            redir_input,
            tproxy_input,
            controller_input,
            secret_input,
            cors_input,
            theme_inputs: HashMap::new(),
            theme_css: None,
            booted: SystemTime::now(),
        }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.cmd_tx.send(Work { job: None, cmd });
    }

    pub fn en(&self) -> bool {
        self.snap.verge.english()
    }

    pub fn say<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.en() { en } else { zh }
    }

    pub fn switch_page(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_epoch = self.page_epoch.wrapping_add(1);
            self.set_mark("home-menu", "");
            self.nav_menu = false;
        }
    }

    /// Closes the top-most open modal, drawer, or popover (used by `Escape` shortcut).
    pub fn close_top_overlay(&mut self) -> bool {
        if self.viewer_open {
            self.close_viewer();
            return true;
        }
        if self.home_settings {
            self.home_settings = false;
            return true;
        }
        for key in [
            "home-draft",
            "net-gear",
            "conn-rule-open",
            "conn-detail",
            "conn-cols",
            "chain-confirm",
            "show-providers",
            "rule-providers",
            "profile-dialog",
            "script-console",
            "dns-confirm",
            "settings-panel",
            "home-menu",
        ] {
            let val = self.mark_text(key);
            if !val.is_empty() && val != "0" {
                self.set_mark(key, "");
                return true;
            }
        }
        if self.nav_menu {
            self.nav_menu = false;
            return true;
        }
        false
    }

    pub fn core_status_label(&self) -> String {
        match self.snap.core_message.as_str() {
            "正在启动" => self.say("服务启动中...", "Starting service...").to_string(),
            "没有找到可用的内核" => self.say("代理服务未就绪", "Service is not ready").to_string(),
            "内核启动失败" => self.say("服务启动失败", "Failed to start service").to_string(),
            "内核没有响应" => self.say("服务无响应", "Service is not responding").to_string(),
            "还没有可用的配置" => self.say("尚未选择配置", "No profile selected").to_string(),
            "代理服务未运行" | "服务未启动" | "内核未运行" | "" => {
                self.say("服务未启动", "Service stopped").to_string()
            }
            other => other.to_string(),
        }
    }

    pub fn toast(&mut self, ok: bool, text: impl Into<String>) {
        let text = text.into();
        self.toast_seq = self.toast_seq.wrapping_add(1);
        // Replace an identical recent toast to avoid visual spam.
        self.toasts.retain(|item| item.text != text);
        self.toasts.push(ToastItem {
            id: self.toast_seq,
            ok,
            text,
            created: Instant::now(),
        });
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|item| item.id != id);
    }

    fn tick_auto_delay(&mut self) -> bool {
        let verge = &self.snap.verge;
        if !verge.enable_auto_delay || verge.mode.eq_ignore_ascii_case("direct") {
            return false;
        }
        let minutes = verge.auto_delay_minutes.max(1);
        let due = match self.auto_delay_at {
            None => self.conn_seen.elapsed() >= Duration::from_millis(1500),
            Some(at) => at.elapsed() >= Duration::from_secs(minutes * 60),
        };
        if !due {
            return false;
        }
        let node = self.current_node_name();
        if node.is_empty()
            || matches!(
                node.as_str(),
                "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "PASS-RULE"
            )
        {
            return false;
        }
        if self.busy(&format!("delay:{node}")) {
            return false;
        }
        self.auto_delay_at = Some(Instant::now());
        let group = self.active_proxy_group();
        let url = self.group_test_url(&group);
        self.request(format!("delay:{node}"), Cmd::DelayOne { name: node, url });
        true
    }

    fn drain(&mut self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.event_rx.try_recv() {
            self.apply(event);
            changed = true;
        }
        let before = self.toasts.len();
        self.toasts.retain(|item| item.created.elapsed() < Duration::from_secs(4));
        if self.toasts.len() != before {
            changed = true;
        }
        changed
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Snapshot(mut snap) => {
                let elapsed = self.conn_seen.elapsed().as_secs_f64().max(0.25);
                let previous = self
                    .snap
                    .connections
                    .iter()
                    .map(|row| (row.id.clone(), row.upload, row.download))
                    .collect::<Vec<_>>();
                self.conn_seen = Instant::now();
                for row in &mut snap.connections {
                    if let Some((_, up, down)) = previous.iter().find(|(id, _, _)| id == &row.id) {
                        row.upload_speed = ((row.upload.saturating_sub(*up)) as f64 / elapsed) as u64;
                        row.download_speed =
                            ((row.download.saturating_sub(*down)) as f64 / elapsed) as u64;
                    }
                }
                if !self.chain_ready {
                    self.chain = snap.chain.clone();
                    self.chain_ready = true;
                }
                if !self.start_page_applied {
                    self.start_page_applied = true;
                    if let Some(target) = Page::from_nav(&snap.verge.start_page) {
                        self.page = target;
                    }
                }
                let alive: std::collections::HashSet<String> =
                    snap.connections.iter().map(|row| row.id.clone()).collect();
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
            Event::Delays(map) => {
                for (name, ms) in map {
                    self.release_job(&format!("delay:{name}"));
                    self.delays.insert(name, ms);
                }
            }
            Event::Settled { job } => {
                if let Some(job) = job {
                    self.finish_job(&job);
                }
            }
            Event::Traffic { up, down } => {
                let pause = self.snap.verge.pause_traffic_on_blur && !self.window_active;
                if pause && self.frozen_history.is_none() {
                    self.frozen_history = Some(self.history.clone());
                }
                self.traffic_up = up;
                self.traffic_down = down;
                self.history.push_back((up, down));
                while self.history.len() > 600 {
                    self.history.pop_front();
                }
            }
            Event::UpdateAvailable { url, asset } => {
                self.update_url = url;
                self.update_asset = asset;
            }
            Event::UpdateBusy(on) => self.update_busy = on,
            Event::DnsPrompt(source) => {
                if source.is_empty() {
                    self.marks.remove("dns-confirm");
                } else {
                    self.marks.insert("dns-confirm".into(), source);
                }
            }
            Event::Memory(value) => self.memory = value,
            Event::Log(line) => {
                self.logs.push_back(line);
                if self.logs.len() > 400 {
                    self.logs.pop_front();
                }
            }
            Event::Ip(info) => self.ip = Some(info),
            Event::Site { name, text } => {
                self.sites.insert(name, text);
            }
            Event::UnlockItem(row) => {
                self.marks.remove(&format!("unlock-busy-{}", row.name));
                if let Some(slot) = self
                    .unlocks
                    .iter_mut()
                    .find(|item| item.name.eq_ignore_ascii_case(&row.name))
                {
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
                let label = self.mark_text("viewer-label");
                self.viewer_title = if label.is_empty() { title } else { label };
                self.set_mark("viewer-label", "");
                self.viewer_uid = profile_uid;
                self.viewer_open = true;
                self.viewer_body = None;
                self.viewer_cache = body;
                self.marks.remove("editor-ready");
            }
            Event::Seed(seed) => self.pending_seed = Some(seed),
            Event::Webdav(files) => self.webdav_files = files,
            Event::Window(action) => self.window_action = Some(action),
            Event::Ifaces(rows) => self.ifaces = rows,
        }
    }

    pub fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_active = window.is_window_active();
        if self.window_active || !self.snap.verge.pause_traffic_on_blur {
            self.frozen_history = None;
        }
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
                set_input(&self.redir_input, &seed.redir, window, cx);
                set_input(&self.tproxy_input, &seed.tproxy, window, cx);
                set_input(&self.controller_input, &seed.controller, window, cx);
                set_input(&self.secret_input, &seed.secret, window, cx);
                self.seeded = true;
            }
            self.pending_seed = None;
        }
        if let Some(action) = self.window_action.take() {
            match action.as_str() {
                "lite" => crate::tray::enter_lightweight(),
                "toggle" => crate::tray::toggle_main(),
                "hide" => {
                    crate::tray::hide_main();
                }
                _ => crate::tray::show_main(),
            }
        }
        if self.mark_text("net-gear") == "tun" && !self.marked("tun-seeded") {
            let detail = self.snap.verge.tun_detail.clone();
            set_input(&self.tun_device, &detail.device, window, cx);
            set_input(&self.tun_dns, &detail.dns_hijack, window, cx);
            set_input(&self.tun_exclude, &detail.route_exclude, window, cx);
            set_input(&self.tun_mtu_input, &detail.mtu.to_string(), window, cx);
            self.set_mark("tun-stack", detail.stack);
            self.set_mark("tun-dns-mode", detail.dns_mode);
            self.set_mark("tun-route", if detail.auto_route { "1" } else { "0" });
            self.set_mark("tun-redirect", if detail.auto_redirect { "1" } else { "0" });
            self.set_mark("tun-detect", if detail.auto_detect { "1" } else { "0" });
            self.set_mark("tun-strict", if detail.strict_route { "1" } else { "0" });
            self.set_mark("tun-seeded", "1");
        }
        if self.mark_text("net-gear") != "tun" {
            self.set_mark("tun-seeded", "0");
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
            if Theme::global(cx).mode != mode {
                Theme::change(mode, None, cx);
            }
        }
        let is_dark = Theme::global(cx).mode.is_dark();
        let primary = parse_theme_color(&self.snap.verge.theme.primary_color).unwrap_or_else(|| {
            if is_dark {
                rgb(0x3B82F6).into()
            } else {
                rgb(0x2563EB).into()
            }
        });
        let primary_hover: Hsla = if parse_theme_color(&self.snap.verge.theme.primary_color).is_some() {
            primary.opacity(0.88)
        } else if is_dark {
            rgb(0x60A5FA).into()
        } else {
            rgb(0x1D4ED8).into()
        };
        let primary_active = primary.opacity(0.82);
        let primary_fg: Hsla = rgb(0xFFFFFF).into();
        Theme::update(cx, |theme| {
            theme.primary = primary;
            theme.primary_hover = primary_hover;
            theme.primary_active = primary_active;
            theme.primary_foreground = primary_fg;
            theme.button_primary = primary;
            theme.button_primary_hover = primary_hover;
            theme.button_primary_active = primary_active;
            theme.button_primary_foreground = primary_fg;
            theme.progress_bar = primary;
            theme.ring = primary;
            theme.slider_bar = primary;
            theme.sidebar_primary = primary;
            theme.sidebar_primary_foreground = primary_fg;
        });
        let font = self.snap.verge.theme.font_family.trim();
        if !font.is_empty() {
            let font = font.to_string();
            Theme::update(cx, |theme| theme.font_family = font.into());
        }
    }

    pub fn delay_of(&self, name: &str) -> Option<i64> {
        self.delays.get(name).copied().or_else(|| {
            self.snap
                .groups
                .iter()
                .flat_map(|group| group.nodes.iter())
                .find(|node| node.name == name)
                .and_then(|node| node.delay)
        })
    }

    pub fn testing(&self, name: &str) -> bool {
        self.busy(&format!("delay:{name}"))
    }

    pub fn busy(&self, job: &str) -> bool {
        self.jobs.get(job).copied().unwrap_or(0) > 0
    }

    pub fn busy_prefix(&self, prefix: &str) -> bool {
        self.jobs.iter().any(|(key, count)| *count > 0 && key.starts_with(prefix))
    }

    pub fn working(&self) -> bool {
        self.jobs.values().any(|count| *count > 0)
    }

    fn watch_job(&mut self, job: &str) {
        *self.jobs.entry(job.to_string()).or_insert(0) += 1;
    }

    fn release_job(&mut self, job: &str) {
        let Some(count) = self.jobs.get_mut(job) else { return };
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.jobs.remove(job);
        }
    }

    pub fn request(&mut self, job: impl Into<String>, cmd: Cmd) {
        self.request_with(job, Vec::new(), cmd);
    }

    pub fn request_with(&mut self, job: impl Into<String>, extra: Vec<String>, cmd: Cmd) {
        let job = job.into();
        if self.busy(&job) {
            return;
        }
        self.watch_job(&job);
        for item in &extra {
            self.watch_job(item);
        }
        if !extra.is_empty() {
            self.job_extra.entry(job.clone()).or_default().push_back(extra);
        }
        let _ = self.cmd_tx.send(Work { job: Some(job), cmd });
    }

    fn finish_job(&mut self, job: &str) {
        self.release_job(job);
        let extra = self.job_extra.get_mut(job).and_then(|queue| queue.pop_front());
        if let Some(extra) = extra {
            for item in extra {
                self.release_job(&item);
            }
        }
        if self.job_extra.get(job).is_some_and(|queue| queue.is_empty()) {
            self.job_extra.remove(job);
        }
    }

    pub fn hold(&self, job: &str, control: impl IntoElement) -> gpui_kit::AnyElement {
        h_flex()
            .gap_1()
            .items_center()
            .when(self.busy(job), |this| this.child(widgets::spin()))
            .child(control)
            .into_any_element()
    }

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
            "服务运行信息卡" | "Clash 信息卡" => "Clash info",
            "系统信息卡" => "System info",
            _ => zh,
        };
        self.say(zh, en).to_string()
    }

    fn move_nav(&mut self, page: Page, up: bool) {
        let mut pages = self.nav_pages();
        let Some(index) = pages.iter().position(|item| *item == page) else { return };
        let target = if up {
            index.saturating_sub(1)
        } else {
            (index + 1).min(pages.len().saturating_sub(1))
        };
        if target != index {
            pages.swap(index, target);
        }
        let routes = pages.iter().map(|page| page.route().to_string()).collect::<Vec<_>>();
        self.set_mark("menu-order", routes.join(","));
        self.send(Cmd::PatchVergeLines { key: "menu_order".into(), lines: routes });
    }

    pub fn nav_pages(&self) -> Vec<Page> {
        let raw = {
            let marked = self.mark_text("menu-order");
            if marked.is_empty() {
                self.snap.verge.menu_order.join(",")
            } else {
                marked
            }
        };
        if raw.is_empty() {
            return Page::ALL.to_vec();
        }
        let mut pages = Vec::new();
        for id in raw.split(',') {
            if let Some(page) = Page::from_nav(id) {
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

    pub fn text_search(&self, kind: &str, query: &str) -> crate::widgets::TextSearch {
        crate::widgets::TextSearch::new(
            query,
            self.marked(&format!("{kind}-case")),
            self.marked(&format!("{kind}-word")),
            self.marked(&format!("{kind}-regex")),
        )
    }

    pub fn search_tools(&mut self, kind: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let query = match kind {
            "proxy" => self.proxy_query.as_str(),
            "rule" => self.rule_query.as_str(),
            "conn" => self.conn_query.as_str(),
            _ => self.log_query.as_str(),
        };
        let invalid = self.text_search(kind, query).invalid();
        let mut row = h_flex().gap_1().items_center();
        for (flag, zh, en) in [("case", "Aa", "Aa"), ("word", "全字", "Word"), ("regex", ".*", ".*")] {
            let on = self.marked(&format!("{kind}-{flag}"));
            let key = format!("{kind}-{flag}");
            let label = self.say(zh, en).to_string();
            let tip = match flag {
                "case" => self.say("区分大小写", "Match Case"),
                "word" => self.say("全字匹配", "Match Whole Word"),
                _ => self.say("正则表达式", "Use Regular Expression"),
            };
            let mut button = Button::new(SharedString::from(format!("search-{kind}-{flag}")))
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

    fn handle_global_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("hotkey-rec") {
            return;
        }
        let key = event.keystroke.key.to_ascii_lowercase();
        if key == "escape" {
            if self.close_top_overlay() {
                cx.notify();
            }
            return;
        }
        let ctrl_or_cmd = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if !ctrl_or_cmd || event.keystroke.modifiers.alt {
            return;
        }
        if key == "f" {
            let target = match self.page {
                Page::Proxies => Some(self.proxy_input.clone()),
                Page::Rules => Some(self.rule_input.clone()),
                Page::Connections => Some(self.conn_input.clone()),
                Page::Logs => Some(self.log_input.clone()),
                Page::Settings => Some(self.settings_search_input.clone()),
                Page::Profiles => Some(self.import_input.clone()),
                _ => None,
            };
            if let Some(input) = target {
                input.update(cx, |state, cx| state.focus(window, cx));
            }
            return;
        }
        if let Some(digit) = key.strip_prefix("digit").or(Some(key.as_str())).and_then(|s| s.parse::<usize>().ok()) {
            if (1..=8).contains(&digit) {
                let pages = self.nav_pages();
                if let Some(page) = pages.get(digit - 1).copied() {
                    self.switch_page(page);
                    cx.notify();
                }
            }
        }
    }
}

fn parse_theme_color(text: &str) -> Option<Hsla> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 {
        return None;
    }
    let raw = u32::from_str_radix(text, 16).ok()?;
    Some(rgb(raw).into())
}

pub(crate) fn set_input(input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_value(value.to_string(), window, cx));
}

impl Render for VergeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare(window, cx);
        let english = self.en();
        let font = {
            let custom = self.snap.verge.theme.font_family.trim();
            if custom.is_empty() {
                "Segoe UI".to_string()
            } else {
                custom.to_string()
            }
        };
        v_flex()
            .id("verge-root")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_global_key(event, window, cx);
            }))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(page_bg(cx))
            .text_color(ink(cx))
            .font_family(font)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .w_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(self.sidebar(english, window, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .h_full()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .overflow_hidden()
                            .child(self.body(window, cx)),
                    ),
            )
            .children(self.window_controls(window, cx))
            .children(self.toast_stack(cx))
            .children(self.viewer_layer(window, cx))
            .children(if self.home_settings {
                Some(self.home_settings_layer(cx))
            } else {
                None
            })
            .children(self.net_settings_layer(cx))
    }
}

impl VergeApp {
    fn sidebar(&self, english: bool, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target_w = if self.collapsed { 68.0 } else { 216.0 };
        let width = motion::spring_width("sidebar-width", target_w, window, cx);
        let compact = width < px(120.);

        v_flex()
            .w(width)
            .h_full()
            .flex_none()
            .overflow_hidden()
            .bg(side_bg(cx))
            .border_r_1()
            .border_color(line(cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.nav_menu = !this.nav_menu;
                    cx.notify();
                }),
            )
            .child(self.logo(compact, cx))
            .when(self.marked("menu-unlocked") && !compact, |this| {
                this.child(
                    h_flex()
                        .mx(px(12.))
                        .mb(px(6.))
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .bg(widgets::warning_color().opacity(0.16))
                        .border_1()
                        .border_color(widgets::warning_color().opacity(0.32))
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(widgets::warning_color())
                                .child(self.say("排序模式", "Reorder")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .cursor_pointer()
                                .text_color(ink(cx))
                                .child(self.say("完成", "Done"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.set_mark("menu-unlocked", "0");
                                        cx.notify();
                                    }),
                                ),
                        ),
                )
            })
            .child({
                let items: Vec<_> = self
                    .nav_pages()
                    .into_iter()
                    .map(|page| self.nav_button(page, english, compact, cx))
                    .collect();
                v_flex().flex_1().gap(px(3.)).px(px(10.)).pt(px(6.)).children(items)
            })
            .when(self.nav_menu, |this| this.child(self.nav_menu_popup(cx)))
            .child(self.sidebar_footer(compact, cx))
    }

    fn logo(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let update = self.update_url.clone();
        let brand_bg = gpui_kit::linear_gradient(
            135.,
            gpui_kit::linear_color_stop(accent(cx), 0.),
            gpui_kit::linear_color_stop(rgb(0x6366F1), 1.),
        );
        h_flex()
            .h(px(widgets::HEADER_HEIGHT))
            .px(px(if compact { 12. } else { 14. }))
            .items_center()
            .justify_between()
            .gap_2()
            .flex_none()
            .border_b_1()
            .border_color(line(cx))
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .relative()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(9.))
                            .bg(brand_bg)
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .shadow_xs()
                            .child(
                                gpui_kit::svg()
                                    .path("brand/cat-dark.svg")
                                    .w(px(22.))
                                    .h(px(22.))
                                    .text_color(rgb(0xFFFFFF)),
                            )
                            .when(!update.is_empty(), |this| {
                                let update = update.clone();
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(-2.))
                                        .right(px(-2.))
                                        .w(px(9.))
                                        .h(px(9.))
                                        .rounded(px(999.))
                                        .bg(danger_color())
                                        .border_1()
                                        .border_color(side_bg(cx))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, move |_, _, _| {
                                            open_url(&update)
                                        }),
                                )
                            }),
                    )
                    .when(!compact, |this| {
                        this.child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(ink(cx))
                                        .text_ellipsis()
                                        .child("Clash Verge"),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(subtle(cx))
                                        .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                                ),
                        )
                    })
                    .when(self.working() && !compact, |this| this.child(widgets::spin())),
            )
            .when(!compact, |this| {
                this.child(
                    Button::new("sidebar-collapse-btn")
                        .ghost()
                        .xsmall()
                        .icon(IconName::PanelLeftClose)
                        .tooltip(self.say("收起侧边栏", "Collapse sidebar"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.collapsed = true;
                            this.nav_menu = false;
                            this.send(Cmd::SetCollapse(true));
                            cx.notify();
                        })),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.nav_menu = false;
                    cx.notify();
                }),
            )
    }

    fn nav_button(
        &self,
        page: Page,
        english: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let selected = self.page == page;
        let unlocked = self.marked("menu-unlocked") && !compact;
        let menu_icon_mode = self.snap.verge.menu_icon.as_str();
        let show_icon = compact || menu_icon_mode != "disable";
        let icon_color: Hsla = if menu_icon_mode == "colorful" {
            page_accent(page)
        } else if selected {
            accent(cx)
        } else {
            muted(cx)
        };
        let text_color = if selected { ink(cx) } else { muted(cx) };
        let bg = if selected {
            accent(cx).opacity(if widgets::dark(cx) { 0.16 } else { 0.11 })
        } else {
            gpui_kit::transparent_black()
        };

        h_flex()
            .id(SharedString::from(format!("nav-item-{}", page.id())))
            .relative()
            .h(px(38.))
            .w_full()
            .px(px(if compact { 0. } else { 10. }))
            .rounded(px(10.))
            .items_center()
            .when(compact, |this| this.justify_center())
            .gap(px(10.))
            .bg(bg)
            .hover(|this| {
                if selected {
                    this.bg(accent(cx).opacity(if widgets::dark(cx) { 0.22 } else { 0.15 }))
                } else {
                    this.bg(hover_bg(cx))
                }
            })
            .cursor_pointer()
            .when(selected && !compact, |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(8.))
                        .bottom(px(8.))
                        .w(px(3.))
                        .rounded(px(999.))
                        .bg(accent(cx)),
                )
            })
            .when(show_icon, |this| {
                this.child(
                    div()
                        .w(px(20.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(icon_color)
                        .child(Icon::new(page_icon(page)).small()),
                )
            })
            .when(!compact, |this| {
                this.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .when(selected, |d| d.font_semibold())
                        .text_ellipsis()
                        .text_color(text_color)
                        .child(page.label(english)),
                )
            })
            .when(unlocked, |this| {
                this.child(
                    h_flex()
                        .gap(px(2.))
                        .child(
                            div()
                                .px(px(5.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .hover(|s| s.bg(well_bg(cx)))
                                .text_xs()
                                .text_color(muted(cx))
                                .child("↑")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.move_nav(page, true);
                                        cx.notify();
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .px(px(5.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .hover(|s| s.bg(well_bg(cx)))
                                .text_xs()
                                .text_color(muted(cx))
                                .child("↓")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.move_nav(page, false);
                                        cx.notify();
                                    }),
                                ),
                        ),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if !this.marked("menu-unlocked") {
                        this.switch_page(page);
                    }
                    this.nav_menu = false;
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    fn nav_menu_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = v_flex()
            .mx(px(10.))
            .mb(px(6.))
            .p(px(4.))
            .rounded(px(10.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line_strong(cx))
            .shadow_md()
            .child(self.menu_item(
                cx,
                if self.collapsed {
                    self.say("展开导航栏", "Expand sidebar")
                } else {
                    self.say("收起导航栏", "Collapse sidebar")
                },
                cx.listener(|this, _, _, cx| {
                    let next = !this.collapsed;
                    this.collapsed = next;
                    this.nav_menu = false;
                    this.send(Cmd::SetCollapse(next));
                    cx.notify();
                }),
            ))
            .child(self.menu_item(
                cx,
                if self.marked("menu-unlocked") {
                    self.say("锁定菜单排序", "Lock order")
                } else {
                    self.say("调整菜单排序", "Reorder menu")
                },
                cx.listener(|this, _, _, cx| {
                    this.toggle_mark("menu-unlocked");
                    this.nav_menu = false;
                    cx.notify();
                }),
            ))
            .child(self.menu_item(
                cx,
                self.say("恢复默认排序", "Restore default"),
                cx.listener(|this, _, _, cx| {
                    this.marks.remove("menu-order");
                    this.send(Cmd::PatchVergeLines {
                        key: "menu_order".into(),
                        lines: Vec::new(),
                    });
                    this.nav_menu = false;
                    cx.notify();
                }),
            ));
        motion::popover_enter(menu, "nav-ctx-menu")
    }

    fn menu_item(
        &self,
        cx: &App,
        label: &str,
        handler: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .h(px(30.))
            .px(px(10.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .text_xs()
            .text_color(ink(cx))
            .hover(|this| this.bg(hover_bg(cx)))
            .cursor_pointer()
            .child(label.to_string())
            .on_mouse_down(MouseButton::Left, handler)
    }

    fn sidebar_footer(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let show_graph = self.snap.verge.traffic_graph && !compact;
        let show_memory = self.snap.verge.enable_memory;
        let is_running = self.snap.core_ok;

        if compact {
            return v_flex()
                .w_full()
                .pb(px(12.))
                .pt(px(8.))
                .gap_2()
                .items_center()
                .border_t_1()
                .border_color(line(cx).opacity(0.6))
                .child(motion::pulsing_dot(
                    "side-dot-compact",
                    if is_running {
                        success_color()
                    } else {
                        widgets::warning_color()
                    },
                    is_running,
                ))
                .child(
                    Button::new("sidebar-expand-btn")
                        .ghost()
                        .xsmall()
                        .icon(IconName::PanelLeftOpen)
                        .tooltip(self.say("展开侧边栏", "Expand sidebar"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.collapsed = false;
                            this.nav_menu = false;
                            this.send(Cmd::SetCollapse(false));
                            cx.notify();
                        })),
                )
                .into_any_element();
        }

        let history = self.graph_history();
        v_flex()
            .gap(px(6.))
            .px(px(12.))
            .pt(px(10.))
            .pb(px(12.))
            .flex_none()
            .border_t_1()
            .border_color(line(cx).opacity(0.6))
            .when(show_graph, |this| {
                this.child(
                    div()
                        .w_full()
                        .rounded(px(8.))
                        .overflow_hidden()
                        .bg(well_bg(cx).opacity(0.6))
                        .border_1()
                        .border_color(line(cx).opacity(0.7))
                        .child(widgets::sidebar_sparkline(
                            &widgets::spark_window(&history),
                            48.0,
                            cx,
                        )),
                )
            })
            .child(
                v_flex()
                    .gap(px(2.))
                    .px(px(2.))
                    .child(self.meter(
                        cx,
                        IconName::ArrowUp,
                        widgets::speed_parts(self.traffic_up),
                        rgb(0xF59E0B),
                    ))
                    .child(self.meter(
                        cx,
                        IconName::ArrowDown,
                        widgets::speed_parts(self.traffic_down),
                        accent(cx),
                    ))
                    .when(show_memory, |this| {
                        this.child(self.meter(
                            cx,
                            IconName::MemoryStick,
                            widgets::byte_parts(self.memory),
                            muted(cx),
                        ))
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .mt(px(2.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .gap_2()
                    .items_center()
                    .bg(if is_running {
                        success_color().opacity(0.11)
                    } else {
                        widgets::warning_color().opacity(0.12)
                    })
                    .border_1()
                    .border_color(if is_running {
                        success_color().opacity(0.24)
                    } else {
                        widgets::warning_color().opacity(0.25)
                    })
                    .child(motion::pulsing_dot(
                        "side-status-dot",
                        if is_running {
                            success_color()
                        } else {
                            widgets::warning_color()
                        },
                        is_running,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_xs()
                            .font_medium()
                            .text_ellipsis()
                            .text_color(if is_running {
                                success_color()
                            } else {
                                widgets::warning_color()
                            })
                            .child(if is_running {
                                self.say("核心运行中", "Core Running").to_string()
                            } else {
                                self.core_status_label()
                            }),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn graph_history(&self) -> Vec<(u64, u64)> {
        self.frozen_history
            .as_ref()
            .unwrap_or(&self.history)
            .iter()
            .copied()
            .collect()
    }

    fn meter(
        &self,
        cx: &App,
        icon: IconName,
        parts: (String, String),
        color: impl Into<Hsla>,
    ) -> impl IntoElement {
        let color = color.into();
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_1()
            .h(px(18.))
            .child(
                h_flex()
                    .flex_1()
                    .items_center()
                    .gap_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .w(px(16.))
                            .flex_shrink_0()
                            .text_color(color)
                            .child(Icon::new(icon).xsmall()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(ink(cx))
                            .child(parts.0),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(subtle(cx))
                    .child(parts.1),
            )
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: gpui_kit::AnyElement = match self.page {
            Page::Home => self.home_page(cx).into_any_element(),
            Page::Proxies => self.proxies_page(window, cx).into_any_element(),
            Page::Profiles => self.profiles_page(window, cx).into_any_element(),
            Page::Connections => self.connections_page(window, cx).into_any_element(),
            Page::Rules => self.rules_page(window, cx).into_any_element(),
            Page::Logs => self.logs_page(cx).into_any_element(),
            Page::Unlock => self.unlock_page(cx).into_any_element(),
            Page::Settings => self.settings_page(window, cx).into_any_element(),
        };
        let anim_id = SharedString::from(format!("page-enter-{}-{}", self.page.id(), self.page_epoch));
        motion::page_enter(div().size_full().min_w(px(0.)).min_h(px(0.)).child(content), anim_id)
    }

    fn toast_stack(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.toasts.is_empty() {
            return None;
        }
        let place = self.snap.verge.notice_position.as_str();
        let bottom = place.contains("bottom");
        let left = place.contains("left");
        let items: Vec<_> = self
            .toasts
            .iter()
            .map(|item| {
                let id = item.id;
                let color = if item.ok { success_color() } else { danger_color() };
                let icon = if item.ok { IconName::CircleCheck } else { IconName::CircleAlert };
                let display_text = if item.text == "内核未运行" {
                    self.say("代理服务未运行", "Proxy service is not running").to_string()
                } else if item.text == "没有找到可用的内核" {
                    self.say("代理服务未就绪", "Service is not ready").to_string()
                } else {
                    item.text.clone()
                };
                let pill = h_flex()
                    .max_w(px(360.))
                    .px(px(12.))
                    .py(px(9.))
                    .gap_2()
                    .items_center()
                    .rounded(px(12.))
                    .bg(card_bg(cx))
                    .border_1()
                    .border_color(color.opacity(0.4))
                    .shadow_lg()
                    .child(Icon::new(icon).small().text_color(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_xs()
                            .font_medium()
                            .whitespace_normal()
                            .text_color(ink(cx))
                            .child(display_text),
                    )
                    .child(
                        div()
                            .px(px(3.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(hover_bg(cx)))
                            .text_color(subtle(cx))
                            .child(Icon::new(IconName::X).xsmall())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.dismiss_toast(id);
                                    cx.notify();
                                }),
                            ),
                    );
                motion::toast_enter(pill, SharedString::from(format!("toast-{id}")), left)
            })
            .collect();

        let mut stack = v_flex().absolute().gap_2();
        stack = if bottom { stack.bottom(px(18.)) } else { stack.top(px(62.)) };
        stack = if left { stack.left(px(84.)) } else { stack.right(px(20.)) };
        Some(stack.children(items))
    }

    fn window_controls(&self, window: &Window, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        if cfg!(target_os = "macos") {
            return None;
        }
        let maximized = window.is_maximized();
        let hover_fill = hover_bg(cx);
        let close_hover = danger_color();
        let fg = muted(cx);
        let fg_hover = ink(cx);
        let is_windows = cfg!(target_os = "windows");

        let min_btn = div()
            .id("win-ctrl-min")
            .w(px(44.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(fg)
            .hover(move |s| s.bg(hover_fill).text_color(fg_hover))
            .when(is_windows, |d| d.window_control_area(WindowControlArea::Min))
            .when(!is_windows, |d| {
                d.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.minimize_window())
            })
            .child(Icon::new(IconName::WindowMinimize).xsmall());

        let max_btn = div()
            .id("win-ctrl-max")
            .w(px(44.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(fg)
            .hover(move |s| s.bg(hover_fill).text_color(fg_hover))
            .when(is_windows, |d| d.window_control_area(WindowControlArea::Max))
            .when(!is_windows, |d| {
                d.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.zoom_window())
            })
            .child(
                Icon::new(if maximized {
                    IconName::WindowRestore
                } else {
                    IconName::WindowMaximize
                })
                .xsmall(),
            );

        let close_btn = div()
            .id("win-ctrl-close")
            .w(px(44.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(fg)
            .hover(move |s| s.bg(close_hover).text_color(rgb(0xFFFFFF)))
            .when(is_windows, |d| d.window_control_area(WindowControlArea::Close))
            .when(!is_windows, |d| {
                d.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.remove_window())
            })
            .child(Icon::new(IconName::WindowClose).xsmall());

        Some(
            h_flex()
                .absolute()
                .top_0()
                .right_0()
                .h(px(widgets::HEADER_HEIGHT - 1.0))
                .items_center()
                .child(div().w(px(1.)).h(px(18.)).mr(px(4.)).bg(line(cx)))
                .child(min_btn)
                .child(max_btn)
                .child(close_btn)
                .into_any_element(),
        )
    }

    pub(crate) fn close_viewer(&mut self) {
        self.viewer_open = false;
        self.viewer_body = None;
        self.set_mark("profile-editor", "");
        self.set_mark("viewer-hint", "");
        self.set_mark("viewer-label", "");
        self.marks.remove("editor-ready");
        self.marks.remove("editor-source");
    }

    fn viewer_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.viewer_open {
            return None;
        }
        let title = self.viewer_title.clone();
        let uid = self.viewer_uid.clone();
        let body = self.viewer_body.clone();
        let structured = matches!(
            self.mark_text("profile-editor").as_str(),
            "rules" | "nodes" | "groups"
        );
        let hint = self.viewer_hint_text();
        let script_file = uid.as_deref() == Some("Script") && !structured;

        let content = if structured {
            self.profile_editor(window, cx)
        } else if let Some(body) = body {
            Textarea::new(&body).h(px(440.)).into_any_element()
        } else {
            div()
                .w_full()
                .p(px(10.))
                .rounded(px(8.))
                .bg(well_bg(cx))
                .text_xs()
                .child(self.viewer_cache.clone())
                .into_any_element()
        };

        let modal_body = v_flex()
            .w_full()
            .gap_3()
            .when(!hint.is_empty(), |col| {
                col.child(
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .bg(well_bg(cx))
                        .border_1()
                        .border_color(line(cx))
                        .text_xs()
                        .text_color(muted(cx))
                        .whitespace_normal()
                        .child(hint),
                )
            })
            .child(content);

        let footer = if uid.is_some() && !structured {
            Some(
                h_flex()
                    .gap_2()
                    .when(script_file, |row| {
                        row.child(
                            Button::new("reset-script")
                                .ghost()
                                .small()
                                .label(self.say("重置为默认值", "Reset to Default"))
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.reset_script_draft(window, cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("cancel-viewer")
                            .ghost()
                            .small()
                            .label(self.say("取消", "Cancel"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.close_viewer();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-viewer")
                            .primary()
                            .small()
                            .loading(self.busy_prefix("profile:") || self.busy("pac-save"))
                            .label(self.say("保存", "Save"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let (Some(uid), Some(body)) =
                                    (this.viewer_uid.clone(), this.viewer_body.clone())
                                {
                                    let text = body.read(cx).value().to_string();
                                    if uid == "__pac__" {
                                        this.request("pac-save", Cmd::SavePac(text));
                                    } else {
                                        this.request(
                                            format!("profile:{uid}"),
                                            Cmd::SaveProfileFile { uid, body: text },
                                        );
                                    }
                                    this.close_viewer();
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.close_viewer();
            cx.notify();
        });
        Some(widgets::modal_shell(
            "viewer",
            800.0,
            520.0,
            title,
            Some((IconName::FileCode, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            modal_body,
            footer,
            cx,
        ))
    }

    fn home_settings_layer(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let cards = self.snap.verge.home_cards.clone();
        let body = v_flex().gap_1().children(cards.pairs().into_iter().map(|(key, label, on)| {
            let key = key.to_string();
            let label = self.card_label(label);
            widgets::setting_row(
                label,
                Switch::new(SharedString::from(format!("card-{key}")))
                    .checked(on)
                    .on_change(cx.listener(move |this, checked, _, cx| {
                        this.send(Cmd::SetHomeCard {
                            key: key.clone(),
                            on: *checked,
                        });
                        cx.notify();
                    })),
                cx,
            )
        }));
        let footer = Some(
            Button::new("close-home-settings")
                .primary()
                .small()
                .label(self.say("完成", "Done"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.home_settings = false;
                    cx.notify();
                }))
                .into_any_element(),
        );
        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.home_settings = false;
            cx.notify();
        });
        widgets::modal_shell(
            "home-settings",
            380.0,
            460.0,
            self.say("首页卡片设置", "Home Cards"),
            Some((IconName::LayoutGrid, accent(cx))),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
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

fn page_accent(page: Page) -> Hsla {
    match page {
        Page::Home => rgb(0x3B82F6).into(),
        Page::Proxies => rgb(0x10B981).into(),
        Page::Profiles => rgb(0x8B5CF6).into(),
        Page::Connections => rgb(0x06B6D4).into(),
        Page::Rules => rgb(0xF59E0B).into(),
        Page::Logs => rgb(0xEC4899).into(),
        Page::Unlock => rgb(0x14B8A6).into(),
        Page::Settings => rgb(0x6366F1).into(),
    }
}

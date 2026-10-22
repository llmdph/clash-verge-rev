use crate::style::*;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant, SystemTime};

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
    pub secret_visible: bool,
    pub seeded: bool,
    pub proxy_query: String,
    pub rule_query: String,
    pub conn_query: String,
    pub log_query: String,
    pub name_draft: String,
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
        let proxy_input = cx.new(|cx| InputState::new(window, cx).placeholder("过滤节点"));
        let rule_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索规则"));
        let conn_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索连接"));
        let log_input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索日志"));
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
        let hotkey_input = cx.new(|cx| InputState::new(window, cx).placeholder("例如 Ctrl+Shift+A"));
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
                }).is_err() { break; }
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
            collapsed: false,
            snap: Snapshot::default(),
            notice: None,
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
            secret_visible: false,
            seeded: false,
            proxy_query: String::new(),
            rule_query: String::new(),
            conn_query: String::new(),
            log_query: String::new(),
            name_draft: String::new(),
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

    pub fn send(&self, cmd: Cmd) { let _ = self.cmd_tx.send(Work { job: None, cmd }); }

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
        if node.is_empty() || matches!(node.as_str(), "DIRECT" | "REJECT" | "REJECT-DROP" | "PASS" | "PASS-RULE") {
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
            Event::Delay { name, ms } => {
                self.release_job(&format!("delay:{name}"));
                self.delays.insert(name, ms);
            }
            Event::Delays(map) => {
                for (name, ms) in map {
                    self.release_job(&format!("delay:{name}"));
                    self.delays.insert(name, ms);
                }
            }
            Event::Settled { job } => {
                if let Some(job) = job { self.finish_job(&job); }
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
                if source.is_empty() { self.marks.remove("dns-confirm"); } else { self.marks.insert("dns-confirm".into(), source); }
            }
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
                let label = self.mark_text("viewer-label");
                self.viewer_title = if label.is_empty() { title } else { label };
                self.set_mark("viewer-label", "");
                self.viewer_uid = profile_uid;
                self.viewer_open = true;
                self.viewer_body = None;
                self.pending_seed = self.pending_seed.clone();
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
                "hide" => { crate::tray::hide_main(); }
                _ => crate::tray::show_main(),
            }
        }
        if self.mark_text("net-gear") == "tun" && !self.marked("tun-seeded") {
            let detail = self.snap.verge.tun_detail.clone();
            set_input(&self.tun_device, &detail.device, window, cx);
            set_input(&self.tun_dns, &detail.dns_hijack, window, cx);
            set_input(&self.tun_exclude, &detail.route_exclude, window, cx);
            set_input(&self.tun_mtu_input, &detail.mtu.to_string(), window, cx);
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
            if Theme::global(cx).mode != mode { Theme::change(mode, None, cx); }
        }
        if let Some(color) = parse_theme_color(&self.snap.verge.theme.primary_color) {
            Theme::update(cx, |theme| theme.primary = color);
        }
        let font = self.snap.verge.theme.font_family.trim();
        if !font.is_empty() {
            let font = font.to_string();
            Theme::update(cx, |theme| theme.font_family = font.into());
        }
    }

    pub fn delay_of(&self, name: &str) -> Option<i64> { self.delays.get(name).copied().or_else(|| self.snap.groups.iter().flat_map(|group| group.nodes.iter()).find(|node| node.name == name).and_then(|node| node.delay)) }

    pub fn testing(&self, name: &str) -> bool { self.busy(&format!("delay:{name}")) }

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
        let Some(count) = self.jobs.get_mut(job) else { return; };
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
        let routes = pages.iter().map(|page| page.route().to_string()).collect::<Vec<_>>();
        self.set_mark("menu-order", routes.join(","));
        self.send(Cmd::PatchVergeLines { key: "menu_order".into(), lines: routes });
    }

    pub fn nav_pages(&self) -> Vec<Page> {
        let raw = {
            let marked = self.mark_text("menu-order");
            if marked.is_empty() { self.snap.verge.menu_order.join(",") } else { marked }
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
        for (flag, zh, en) in [("case", "大小写", "Aa"), ("word", "全字", "Word"), ("regex", "正则", ".*")] {
            let on = self.marked(&format!("{kind}-{flag}"));
            let key = format!("{kind}-{flag}");
            let label = self.say(zh, en).to_string();
            let mut button = Button::new(SharedString::from(format!("search-{kind}-{flag}"))).xsmall().label(SharedString::from(label));
            button = if on { button.primary() } else { button.ghost() };
            row = row.child(button.on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_mark(&key);
                cx.notify();
            })));
        }
        if invalid {
            row = row.child(div().text_xs().text_color(rgb(0xFF453A)).child(self.say("无效的正则表达式", "Invalid regular expression")));
        }
        row.into_any_element()
    }
}

fn parse_theme_color(text: &str) -> Option<gpui_kit::Hsla> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 { return None; }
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
            if custom.is_empty() { "Segoe UI".to_string() } else { custom.to_string() }
        };
        v_flex().relative().size_full().overflow_hidden().bg(page_bg(cx)).text_color(ink(cx)).font_family(font)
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
            .when(self.working(), |this| this.child(widgets::spin()))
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
                this.send(Cmd::PatchVergeLines { key: "menu_order".into(), lines: Vec::new() });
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

    pub(crate) fn graph_history(&self) -> Vec<(u64, u64)> {
        self.frozen_history.as_ref().unwrap_or(&self.history).iter().copied().collect()
    }

    fn sparkline(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let history = self.graph_history();
        widgets::traffic_plot("side", &widgets::spark_window(&history), 56.0, false, "", "", false)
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
            Page::Proxies => self.proxies_page(window, cx).into_any_element(),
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

    pub(crate) fn close_viewer(&mut self) {
        self.viewer_open = false;
        self.viewer_body = None;
        self.set_mark("profile-editor", "");
        self.set_mark("viewer-hint", "");
        self.set_mark("viewer-label", "");
        self.marks.remove("editor-ready");
        self.marks.remove("editor-source");
    }

    fn viewer_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.viewer_open { return None; }
        let title = self.viewer_title.clone();
        let uid = self.viewer_uid.clone();
        let body = self.viewer_body.clone();
        let structured = matches!(self.mark_text("profile-editor").as_str(), "rules" | "nodes" | "groups");
        let hint = self.viewer_hint_text();
        let script_file = uid.as_deref() == Some("Script") && !structured;
        let content = if structured {
            self.profile_editor(window, cx)
        } else if let Some(body) = body {
            Textarea::new(&body).h(px(420.)).into_any_element()
        } else {
            div().w_full().child(self.viewer_cache.clone()).into_any_element()
        };
        Some(
            div()
                .id("profile-viewer-mask")
                .absolute()
                .top(px(36.))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.))
                .bg(rgb(0x000000).opacity(0.45))
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.close_viewer();
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .id("profile-viewer")
                        .w(px(760.))
                        .max_w_full()
                        .max_h_full()
                        .overflow_hidden()
                        .bg(card_bg(cx))
                        .rounded(px(12.))
                        .p(px(14.))
                        .gap_2()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .child(div().flex_1().min_w(px(0.)).font_semibold().text_ellipsis().child(title))
                                .child(
                                    Button::new("close-viewer")
                                        .ghost()
                                        .small()
                                        .label(self.say("关闭", "Close"))
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.close_viewer();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .when(!hint.is_empty(), |this| {
                            this.child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .whitespace_normal()
                                    .child(hint.clone()),
                            )
                        })
                        .child(
                            div()
                                .w_full()
                                .max_h(px(460.))
                                .overflow_y_scrollbar()
                                .id("profile-viewer-body")
                                .child(content),
                        )
                        .when(uid.is_some() && !structured, |this| {
                            this.child(
                                h_flex()
                                    .flex_shrink_0()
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
                                        Button::new("save-viewer")
                                            .primary()
                                            .small()
                                            .loading(self.busy_prefix("profile:") || self.busy("pac-save"))
                                            .label(self.say("保存", "Save"))
                                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                                if let (Some(uid), Some(body)) = (this.viewer_uid.clone(), this.viewer_body.clone()) {
                                                    let text = body.read(cx).value().to_string();
                                                    if uid == "__pac__" {
                                                        this.request("pac-save", Cmd::SavePac(text));
                                                    } else {
                                                        this.request(format!("profile:{uid}"), Cmd::SaveProfileFile { uid, body: text });
                                                    }
                                                    this.close_viewer();
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            )
                        }),
                ),
        )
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

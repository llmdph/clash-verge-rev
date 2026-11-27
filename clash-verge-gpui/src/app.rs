use crate::motion;
use crate::style::*;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant, SystemTime};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement as _, Window, WindowControlArea, div, px, rgb,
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
    pub seeded: bool,
    theme_fingerprint: String,
    last_english: Option<bool>,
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
        let initial_verge = crate::store::Store::new().load().verge;
        let initial_page = Page::from_nav(&initial_verge.start_page).unwrap_or(Page::Home);
        let initial_collapsed = initial_verge.collapse_navbar;
        let initial_snap = Snapshot {
            verge: initial_verge,
            ..Snapshot::default()
        };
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
                this.import_source(text);
                cx.notify();
            }
        }).detach();

        cx.observe_window_appearance(window, |this, window, cx| {
            this.sync_theme(window, cx);
            cx.notify();
        })
        .detach();

        root_focus.focus(window, cx);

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

        let mut app = Self {
            page: initial_page,
            page_epoch: 0,
            start_page_applied: true,
            collapsed: initial_collapsed,
            snap: initial_snap,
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
            seeded: false,
            theme_fingerprint: String::new(),
            last_english: None,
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
        };
        app.sync_theme(window, cx);
        app.sync_input_placeholders(window, cx);
        app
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
            for key in [
                "hotkey-rec",
                "settings-panel",
                "dns-confirm",
                "profile-dialog",
                "profile-new",
                "script-console",
                "conn-detail",
                "conn-rule-open",
                "conn-rule",
                "conn-cols",
                "rule-providers",
                "show-providers",
                "proxy-providers",
                "chain-confirm",
                "home-menu",
                "home-draft",
            ] {
                self.set_mark(key, "");
            }
            self.nav_menu = false;
        }
    }

    /// Closes the top-most open modal, drawer, or popover (used by `Escape` shortcut).
    pub fn close_top_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let closed = self.close_top_overlay_state();
        if closed {
            self.root_focus.focus(window, cx);
        }
        closed
    }

    fn close_top_overlay_state(&mut self) -> bool {
        let menu = self.mark_text("home-menu");
        if !menu.is_empty() && menu != "0" {
            self.set_mark("home-menu", "");
            return true;
        }
        if self.viewer_open {
            self.close_viewer();
            return true;
        }
        for key in [
            "hotkey-rec",
            "home-draft",
            "net-gear",
            "conn-rule-open",
            "conn-detail",
            "conn-cols",
            "chain-confirm",
            "show-providers",
            "rule-providers",
            "profile-dialog",
            "profile-new",
            "script-console",
            "dns-confirm",
            "settings-panel",
        ] {
            let val = self.mark_text(key);
            if !val.is_empty() && val != "0" {
                self.set_mark(key, "");
                if key == "profile-dialog" {
                    self.set_mark("profile-new", "");
                } else if key == "settings-panel" {
                    self.set_mark("hotkey-rec", "");
                }
                return true;
            }
        }
        if self.nav_menu {
            self.nav_menu = false;
            return true;
        }
        false
    }

    pub(crate) fn try_enter_lightweight(&mut self) {
        if !self.snap.verge.enable_tray_icon {
            self.toast(
                false,
                self.say(
                    "请先在设置中启用托盘图标，再进入轻量模式",
                    "Enable the system tray icon in Settings before entering Lite Mode",
                ),
            );
            return;
        }
        crate::tray::enter_lightweight();
    }

    pub fn core_status_label(&self) -> String {
        match self.snap.core_message.as_str() {
            "正在启动" => self.say("服务启动中...", "Starting service...").to_string(),
            "没有找到可用的内核" => self.say("代理服务未就绪", "Service is not ready").to_string(),
            "内核启动失败" => self.say("服务启动失败", "Failed to start service").to_string(),
            "内核没有响应" => self.say("服务无响应", "Service is not responding").to_string(),
            "服务没有把内核拉起来" => {
                self.say("服务未能启动内核", "Service failed to start core").to_string()
            }
            "还没有可用的配置" => self.say("尚未选择配置", "No profile selected").to_string(),
            "服务模式" => self.say("服务模式", "Service Mode").to_string(),
            "用户模式" => self.say("用户模式", "User Mode").to_string(),
            "代理服务未运行" | "服务未启动" | "内核未运行" | "" => {
                self.say("服务未启动", "Service stopped").to_string()
            }
            other => self.translate_notice(other),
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
                let previous: HashMap<&str, (u64, u64)> = self
                    .snap
                    .connections
                    .iter()
                    .map(|row| (row.id.as_str(), (row.upload, row.download)))
                    .collect();
                self.conn_seen = Instant::now();
                for row in &mut snap.connections {
                    if let Some((up, down)) = previous.get(row.id.as_str()) {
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
                if !self.busy("collapse") {
                    self.collapsed = snap.verge.collapse_navbar;
                }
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
                self.viewer_title = if label.is_empty() {
                    self.translate_viewer_title(&title)
                } else {
                    label
                };
                self.set_mark("viewer-label", "");
                self.viewer_uid = profile_uid;
                self.viewer_open = true;
                self.viewer_body = None;
                self.viewer_cache = body;
                self.marks.remove("editor-ready");
            }
            Event::Seed(seed) => self.pending_seed = Some(seed),
            Event::Webdav(files) => self.webdav_files = files,
            Event::Window(action) => match action.as_str() {
                "lite" => self.try_enter_lightweight(),
                "toggle" => crate::tray::toggle_main(),
                "hide" => {
                    crate::tray::hide_main();
                }
                _ => crate::tray::show_main(),
            },
            Event::Ifaces(rows) => self.ifaces = rows,
        }
    }

    pub fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_active = window.is_window_active();
        if self.window_active || !self.snap.verge.pause_traffic_on_blur {
            self.frozen_history = None;
        }
        self.drain();
        self.sync_theme(window, cx);
        self.sync_input_placeholders(window, cx);
        // Restore root focus if an unmounted modal input left the window with no focus target.
        if !self.marked("hotkey-rec") && window.focused(cx).is_none() {
            self.root_focus.focus(window, cx);
        }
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
        if self.mark_text("net-gear") == "system" && !self.marked("sysproxy-seeded") {
            let host = self.snap.verge.proxy_host.clone();
            let bypass = self.snap.verge.bypass.clone();
            set_input(&self.host_input, &host, window, cx);
            set_input(&self.bypass_input, &bypass, window, cx);
            self.set_mark("sysproxy-seeded", "1");
        }
        if self.mark_text("net-gear") != "system" {
            self.set_mark("sysproxy-seeded", "0");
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

    fn sync_theme(&mut self, window: &Window, cx: &mut App) {
        let target_mode = match self.snap.verge.theme_mode.as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::from(window.appearance()),
        };
        let is_dark = target_mode.is_dark();
        let theme_cfg = &self.snap.verge.theme;
        let custom_font = parse_font_family(&theme_cfg.font_family);
        let fingerprint = format!(
            "{:?}|{}|{}|{}|{}",
            target_mode,
            theme_cfg.primary_color,
            theme_cfg.secondary_color,
            custom_font,
            is_dark,
        );
        if fingerprint == self.theme_fingerprint && Theme::global(cx).mode == target_mode {
            return;
        }
        self.theme_fingerprint = fingerprint;

        if Theme::global(cx).mode != target_mode {
            Theme::change(target_mode, None, cx);
        }

        let custom_primary = parse_theme_color(&self.snap.verge.theme.primary_color);
        let primary = custom_primary.unwrap_or_else(|| {
            if is_dark {
                rgb(0x3B82F6).into()
            } else {
                rgb(0x2563EB).into()
            }
        });
        let primary_hover: Hsla = if custom_primary.is_some() {
            primary.opacity(0.88)
        } else if is_dark {
            rgb(0x60A5FA).into()
        } else {
            rgb(0x1D4ED8).into()
        };
        let primary_active = primary.opacity(0.82);
        let primary_fg = contrast_foreground(primary);

        let custom_secondary = parse_theme_color(&self.snap.verge.theme.secondary_color);
        let (secondary, secondary_hover, secondary_active, secondary_fg): (Hsla, Hsla, Hsla, Hsla) =
            if let Some(sec) = custom_secondary {
                (sec, sec.opacity(0.88), sec.opacity(0.82), contrast_foreground(sec))
            } else if is_dark {
                (
                    rgb(0x232836).into(),
                    rgb(0x2B3143).into(),
                    rgb(0x32394E).into(),
                    rgb(0xF1F4FA).into(),
                )
            } else {
                (
                    rgb(0xF1F3F7).into(),
                    rgb(0xE6EAF2).into(),
                    rgb(0xDCE1EC).into(),
                    rgb(0x141824).into(),
                )
            };

        let danger: Hsla = if is_dark { rgb(0xEF4444).into() } else { rgb(0xDC2626).into() };
        let warning: Hsla = if is_dark { rgb(0xF59E0B).into() } else { rgb(0xD97706).into() };
        let success: Hsla = if is_dark { rgb(0x22C55E).into() } else { rgb(0x16A34A).into() };
        let danger_fg = contrast_foreground(danger);
        let warning_fg = contrast_foreground(warning);
        let success_fg = contrast_foreground(success);

        Theme::update(cx, |theme| {
            if is_dark {
                theme.background = rgb(0x151821).into();
                theme.foreground = rgb(0xF1F4FA).into();
                theme.muted = rgb(0x232836).into();
                theme.muted_foreground = rgb(0x94A0B8).into();
                theme.accent = rgb(0x272D3E).into();
                theme.accent_foreground = rgb(0xF1F4FA).into();
                theme.border = rgb(0x2A3042).into();
                theme.input = rgb(0x373F56).into();
                theme.popover = rgb(0x1C202B).into();
                theme.popover_foreground = rgb(0xF1F4FA).into();
                theme.tab_bar = rgb(0x161922).into();
                theme.tab_bar_segmented = rgb(0x232836).into();
                theme.tab_active = rgb(0x31384B).into();
                theme.tab_active_foreground = rgb(0xF1F4FA).into();
                theme.tab_foreground = rgb(0x94A0B8).into();
                theme.list_hover = rgb(0x272D3E).into();
                theme.switch = rgb(0x373F56).into();
                theme.skeleton = rgb(0x2B3245).into();
                theme.chart_grid = Hsla::from(rgb(0x373F56)).opacity(0.45);
                theme.scrollbar_thumb = Hsla::from(rgb(0x94A0B8)).opacity(0.28);
                theme.scrollbar_thumb_hover = Hsla::from(rgb(0x94A0B8)).opacity(0.48);
                theme.caret = rgb(0xF1F4FA).into();
            } else {
                theme.background = rgb(0xFFFFFF).into();
                theme.foreground = rgb(0x141824).into();
                theme.muted = rgb(0xF1F3F7).into();
                theme.muted_foreground = rgb(0x5E6A82).into();
                theme.accent = rgb(0xEEF2F8).into();
                theme.accent_foreground = rgb(0x141824).into();
                theme.border = rgb(0xE4E8F0).into();
                theme.input = rgb(0xCFD6E4).into();
                theme.popover = rgb(0xFFFFFF).into();
                theme.popover_foreground = rgb(0x141824).into();
                theme.tab_bar = rgb(0xFAFBFD).into();
                theme.tab_bar_segmented = rgb(0xEBEEF5).into();
                theme.tab_active = rgb(0xFFFFFF).into();
                theme.tab_active_foreground = rgb(0x141824).into();
                theme.tab_foreground = rgb(0x647087).into();
                theme.list_hover = rgb(0xEEF2F8).into();
                theme.switch = rgb(0xCBD3E1).into();
                theme.skeleton = rgb(0xE2E7F0).into();
                theme.chart_grid = Hsla::from(rgb(0xCBD5E1)).opacity(0.65);
                theme.scrollbar_thumb = Hsla::from(rgb(0x647087)).opacity(0.26);
                theme.scrollbar_thumb_hover = Hsla::from(rgb(0x647087)).opacity(0.46);
                theme.caret = rgb(0x141824).into();
            }
            theme.switch_thumb = rgb(0xFFFFFF).into();
            theme.secondary = secondary;
            theme.secondary_hover = secondary_hover;
            theme.secondary_active = secondary_active;
            theme.secondary_foreground = secondary_fg;
            theme.button_secondary = secondary;
            theme.button_secondary_hover = secondary_hover;
            theme.button_secondary_active = secondary_active;
            theme.button_secondary_foreground = secondary_fg;

            theme.primary = primary;
            theme.primary_hover = primary_hover;
            theme.primary_active = primary_active;
            theme.primary_foreground = primary_fg;
            theme.button_primary = primary;
            theme.button_primary_hover = primary_hover;
            theme.button_primary_active = primary_active;
            theme.button_primary_foreground = primary_fg;

            theme.danger = danger;
            theme.danger_hover = danger.opacity(0.88);
            theme.danger_active = danger.opacity(0.80);
            theme.danger_foreground = danger_fg;
            theme.button_danger = danger;
            theme.button_danger_hover = danger.opacity(0.88);
            theme.button_danger_active = danger.opacity(0.80);
            theme.button_danger_foreground = danger_fg;

            theme.warning = warning;
            theme.warning_hover = warning.opacity(0.88);
            theme.warning_active = warning.opacity(0.80);
            theme.warning_foreground = warning_fg;
            theme.button_warning = warning;
            theme.button_warning_hover = warning.opacity(0.88);
            theme.button_warning_active = warning.opacity(0.80);
            theme.button_warning_foreground = warning_fg;

            theme.success = success;
            theme.success_hover = success.opacity(0.88);
            theme.success_active = success.opacity(0.80);
            theme.success_foreground = success_fg;
            theme.button_success = success;
            theme.button_success_hover = success.opacity(0.88);
            theme.button_success_active = success.opacity(0.80);
            theme.button_success_foreground = success_fg;

            theme.progress_bar = primary;
            theme.ring = primary;
            theme.slider_bar = primary;
            theme.sidebar_primary = primary;
            theme.sidebar_primary_foreground = primary_fg;

            theme.font_family = if custom_font.is_empty() {
                ".SystemUIFont".into()
            } else {
                custom_font.into()
            };
        });
    }

    fn sync_input_placeholders(&mut self, window: &mut Window, cx: &mut App) {
        let english = self.en();
        if self.last_english == Some(english) {
            return;
        }
        self.last_english = Some(english);
        let t = |zh: &'static str, en: &'static str| if english { en } else { zh };

        set_placeholder(&self.import_input, t("订阅链接或本地文件", "Subscription URL or local file"), window, cx);
        set_placeholder(&self.proxy_input, t("过滤节点...", "Filter proxies..."), window, cx);
        set_placeholder(&self.rule_input, t("搜索规则...", "Search rules..."), window, cx);
        set_placeholder(&self.conn_input, t("搜索连接...", "Search connections..."), window, cx);
        set_placeholder(&self.log_input, t("搜索日志...", "Search logs..."), window, cx);
        set_placeholder(&self.settings_search_input, t("搜索设置...", "Search settings..."), window, cx);
        set_placeholder(&self.conn_rule_input, t("域名、进程或 CIDR", "Domain, process, or CIDR"), window, cx);
        set_placeholder(&self.name_input, t("名称", "Name"), window, cx);
        set_placeholder(&self.url_input, t("订阅链接", "Subscription URL"), window, cx);
        set_placeholder(&self.desc_input, t("描述", "Description"), window, cx);
        set_placeholder(&self.ua_input, "User-Agent", window, cx);
        set_placeholder(&self.interval_input, t("分钟，留空为不自动更新", "Minutes (blank to disable)"), window, cx);
        set_placeholder(&self.timeout_input, t("秒，默认 20", "Seconds (default 20)"), window, cx);
        set_placeholder(&self.port_input, t("混合端口", "Mixed port"), window, cx);
        set_placeholder(&self.latency_input, t("延迟测试链接", "Latency test URL"), window, cx);
        set_placeholder(&self.bypass_input, t("绕过规则", "Bypass rules"), window, cx);
        set_placeholder(&self.webdav_url, t("WebDAV 地址", "WebDAV URL"), window, cx);
        set_placeholder(&self.webdav_user, t("用户名", "Username"), window, cx);
        set_placeholder(&self.webdav_pass, t("密码", "Password"), window, cx);
        set_placeholder(&self.socks_input, t("SOCKS 端口", "SOCKS port"), window, cx);
        set_placeholder(&self.http_input, t("HTTP 端口", "HTTP port"), window, cx);
        set_placeholder(&self.web_input, t("网页界面地址", "Web UI URL"), window, cx);
        set_placeholder(&self.host_input, t("代理主机", "Proxy host"), window, cx);
        set_placeholder(&self.tunnel_addr, t("本地地址:端口", "Local host:port"), window, cx);
        set_placeholder(&self.tunnel_target, t("目标地址:端口", "Target host:port"), window, cx);
        set_placeholder(&self.tunnel_proxy, t("出站节点", "Outbound proxy"), window, cx);
        set_placeholder(&self.edit_a, t("名称", "Name"), window, cx);
        set_placeholder(&self.edit_b, t("内容", "Content"), window, cx);
        set_placeholder(&self.edit_c, t("策略或端口", "Policy or port"), window, cx);
        set_placeholder(&self.edit_find, t("搜索", "Search"), window, cx);
        set_placeholder(&self.test_name, t("名称", "Name"), window, cx);
        set_placeholder(&self.test_url, t("测试地址", "Test URL"), window, cx);
        set_placeholder(&self.test_icon, t("图标", "Icon"), window, cx);
        set_placeholder(&self.redir_input, t("Redir 透明代理端口", "Redir port"), window, cx);
        set_placeholder(&self.tproxy_input, t("Tproxy 透明代理端口", "Tproxy port"), window, cx);
        set_placeholder(&self.secret_input, t("访问密钥", "Access secret"), window, cx);
        set_placeholder(&self.cors_input, t("允许的来源", "Allowed origin"), window, cx);

        let filter_ph = t(
            "过滤节点（支持 delay<200 / type=ss）",
            "Filter nodes (supports delay<200 / type=ss)",
        );
        for input in self.filter_inputs.values() {
            set_placeholder(input, filter_ph, window, cx);
        }
        let latency_ph = t(
            "自定义测速链接（留空使用全局默认）",
            "Custom test URL (blank for global default)",
        );
        for input in self.latency_inputs.values() {
            set_placeholder(input, latency_ph, window, cx);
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
            if self.close_top_overlay(window, cx) {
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

fn parse_font_family(raw: &str) -> String {
    raw.split(',')
        .map(|part| part.trim().trim_matches(|ch| ch == '"' || ch == '\''))
        .find(|part| !part.is_empty())
        .unwrap_or("")
        .to_string()
}

fn contrast_foreground(color: Hsla) -> Hsla {
    if widgets::relative_luminance(color) > 0.42 {
        rgb(0x111827).into()
    } else {
        rgb(0xFFFFFF).into()
    }
}

pub(crate) fn set_input(input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_value(value.to_string(), window, cx));
}

fn set_placeholder(input: &Entity<InputState>, text: &str, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_placeholder(text.to_string(), window, cx));
}

impl Render for VergeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare(window, cx);
        let english = self.en();
        let font = cx.theme().font_family.clone();
        v_flex()
            .id("verge-root")
            .track_focus(&self.root_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.marked("hotkey-rec") && !this.root_focus.contains_focused(window, cx) {
                        this.root_focus.focus(window, cx);
                    }
                    if this.nav_menu {
                        this.nav_menu = false;
                        cx.notify();
                    }
                }),
            )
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
            .when(self.nav_menu, |this| this.child(self.nav_menu_popup(cx)))
            .children(self.viewer_layer(window, cx))
            .children(self.net_settings_layer(cx))
            // Keep window controls above root modals so Min/Max/Close stay clickable.
            .children(self.window_controls(window, cx))
            .children(self.toast_stack(cx))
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
            .when(cfg!(target_os = "macos"), |s| s.pt(px(28.)))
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
                                .text_color(widgets::warning_text(cx))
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
                div()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .id("sidebar-nav-scroll")
                    .child(v_flex().w_full().gap(px(3.)).px(px(10.)).py(px(6.)).children(items))
            })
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
            .relative()
            .h(px(widgets::HEADER_HEIGHT))
            .px(px(if compact { 0. } else { 14. }))
            .items_center()
            .when(compact, |r| r.justify_center())
            .when(!compact, |r| r.justify_between())
            .gap_2()
            .flex_none()
            .border_b_1()
            .border_color(line(cx))
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .when(compact, |r| r.justify_center())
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
                            ),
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
            .when(!update.is_empty(), |this| {
                let update_url = update.clone();
                let btn = Button::new("logo-update-dot")
                    .ghost()
                    .xsmall()
                    .compact()
                    .tooltip(self.say(
                        "发现新版本，点击前往下载",
                        "New version available — click to download",
                    ))
                    .child(motion::pulsing_dot("logo-update-indicator", danger_color(), true))
                    .on_click(move |_, _, _| open_url(&update_url));
                this.child(
                    div()
                        .flex_shrink_0()
                        .when(compact, |d| d.absolute().top(px(4.)).right(px(4.)))
                        .child(btn),
                )
            })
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
                            this.request("collapse", Cmd::SetCollapse(true));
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

        let nav_label = SharedString::from(page.label(english));
        h_flex()
            .id(SharedString::from(format!("nav-item-{}", page.id())))
            .relative()
            .h(px(38.))
            .w_full()
            .px(px(if compact { 0. } else { 10. }))
            .rounded(px(10.))
            .items_center()
            .when(compact, |this| {
                let tip = nav_label.clone();
                this.justify_center()
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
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
            .id("nav-ctx-menu-box")
            .w(px(180.))
            .p(px(4.))
            .rounded(px(10.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line_strong(cx))
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.nav_menu {
                    this.nav_menu = false;
                    cx.notify();
                }
            }))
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
                    this.request("collapse", Cmd::SetCollapse(next));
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
        div()
            .absolute()
            .left(px(12.))
            .top(px(58.))
            .child(motion::popover_enter(menu, "nav-ctx-menu"))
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
                            this.request("collapse", Cmd::SetCollapse(false));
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
                                widgets::success_text(cx)
                            } else {
                                widgets::warning_text(cx)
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

    fn translate_viewer_title(&self, title: &str) -> String {
        if !self.en() {
            return title.to_string();
        }
        if title == "运行时配置" {
            return "Runtime Config".to_string();
        }
        if let Some(uid) = title.strip_prefix("订阅 ") {
            return format!("Profile {uid}");
        }
        title.to_string()
    }

    fn translate_notice(&self, text: &str) -> String {
        if !self.en() {
            return match text {
                "内核未运行" => "代理服务未运行".to_string(),
                "没有找到可用的内核" => "代理服务未就绪".to_string(),
                _ => text.to_string(),
            };
        }
        text.split('\n')
            .map(translate_notice_line_en)
            .collect::<Vec<_>>()
            .join("\n")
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
                let display_text = self.translate_notice(&item.text);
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

        let left_offset = if self.collapsed { px(84.) } else { px(232.) };
        let mut stack = v_flex().absolute().gap_2();
        stack = if bottom { stack.bottom(px(18.)) } else { stack.top(px(62.)) };
        stack = if left { stack.left(left_offset) } else { stack.right(px(20.)) };
        Some(stack.children(items))
    }

    fn window_controls(&self, window: &Window, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        if cfg!(target_os = "macos") {
            return None;
        }
        let is_windows = cfg!(target_os = "windows");
        if !is_windows && !matches!(window.window_decorations(), gpui_kit::Decorations::Client { .. }) {
            return None;
        }
        let maximized = window.is_maximized();
        let hover_fill = hover_bg(cx);
        let close_hover = danger_color();
        let fg = muted(cx);
        let fg_hover = ink(cx);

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
                d.cursor_pointer().on_click(cx.listener(|this, _: &ClickEvent, _, _| {
                    if this.snap.verge.enable_tray_icon && crate::tray::hide_main() {
                        return;
                    }
                    this.send(Cmd::Quit);
                }))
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
        self.set_mark("editor-edit", "");
        self.set_mark("editor-edit-bucket", "");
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
}

fn translate_notice_line_en(line: &str) -> String {
    let trimmed = line.trim();
    if let Some(name) = trimmed.strip_prefix("已自动更新 ") {
        return format!("Auto-updated {name}");
    }
    if let Some(name) = trimmed.strip_suffix(" 更新成功") {
        return format!("{name} updated successfully");
    }
    if let Some(code) = trimmed.strip_prefix("内核返回 ") {
        return format!("Core returned {code}");
    }
    if let Some(status) = trimmed.strip_prefix("下载内核失败 ") {
        return format!("Failed to download core ({status})");
    }
    match trimmed {
        "内核未运行" | "代理服务未运行" => "Proxy service is not running",
        "没有找到可用的内核" => "Service is not ready",
        "服务没有把内核拉起来" => "Service failed to start core",
        "当前系统没有命名管道" => "Named pipes are not supported on this platform",
        "读取内核配置失败" => "Failed to read core config",
        "内核响应无法解析" => "Failed to parse core response",
        "内核没有接受这次修改" => "Core rejected this change",
        "重载配置失败" => "Failed to reload configuration",
        "创建代理失败" => "Failed to create proxy",
        "创建代理客户端失败" => "Failed to create proxy client",
        "创建下载客户端失败" => "Failed to create download client",
        "流媒体测试完成" => "Streaming unlock test completed",
        "虚拟网卡没有打开，当前内核没有权限创建网卡" => "Failed to enable TUN: core lacks privileges",
        "虚拟网卡没有关闭" => "Failed to disable TUN",
        "虚拟网卡模式已开启" => "TUN mode enabled",
        "虚拟网卡模式已关闭" => "TUN mode disabled",
        "虚拟网卡设置已保存" => "TUN settings saved",
        "代理模式已切换" => "Proxy mode switched",
        "切换节点失败" => "Failed to switch proxy node",
        "节点已切换" => "Proxy node switched",
        "取消固定失败" => "Failed to unpin proxy node",
        "已取消固定" => "Proxy node unpinned",
        "延迟测试完成" => "Latency test completed",
        "延迟测试链接无效" => "Invalid latency test URL",
        "延迟测试链接已保存" => "Latency test URL saved",
        "关闭连接失败" => "Failed to close connection",
        "连接已关闭" => "Connection closed",
        "系统代理已开启" => "System proxy enabled",
        "系统代理已关闭" => "System proxy disabled",
        "混合端口已更新" => "Mixed port updated",
        "SOCKS 端口已保存" => "SOCKS port saved",
        "HTTP 端口已保存" => "HTTP port saved",
        "Redir 端口已保存" => "Redir port saved",
        "Tproxy 端口已保存" => "Tproxy port saved",
        "已设置开机自启" => "Launch at login enabled",
        "已关闭开机自启" => "Launch at login disabled",
        "无效的代理绕过格式" => "Invalid proxy bypass format",
        "绕过规则已保存" => "Bypass rules saved",
        "WebDAV 配置已保存" => "WebDAV settings saved",
        "已上传到 WebDAV" => "Uploaded backup to WebDAV",
        "WebDAV 备份已删除" => "WebDAV backup deleted",
        "WebDAV 备份已恢复" => "WebDAV backup restored",
        "订阅已删除" => "Profile deleted",
        "订阅已创建" => "Profile created",
        "订阅已导入" => "Profile imported",
        "订阅已更新" => "Profile updated",
        "订阅已全部更新" => "All profiles updated",
        "订阅已切换" => "Profile switched",
        "订阅已切换，但内核没有响应" => "Profile switched, but core did not respond",
        "原版还在运行，订阅没有切到内核上" => "Original client is running; profile was not applied",
        "订阅已重新加载" => "Profile reloaded",
        "订阅已重新生成，但内核没有响应" => "Profile regenerated, but core did not respond",
        "订阅文件已保存" => "Profile file saved",
        "订阅信息已保存" => "Profile info saved",
        "没有正在使用的订阅" => "No active profile",
        "请输入订阅链接" => "Enter a subscription URL",
        "找不到订阅文件" => "Profile file not found",
        "读取订阅文件失败" => "Failed to read profile file",
        "导入订阅失败" => "Failed to import profile",
        "读取订阅失败" => "Failed to read subscription response",
        "订阅内容不是有效的配置" => "Subscription content is not a valid configuration",
        "订阅里没有节点或节点集合" => "Profile contains no proxies or providers",
        "这个订阅没有更新地址" => "This profile has no update URL",
        "已跳过禁止自动更新的订阅" => "Skipped profile with auto-update disabled",
        "配置已重载" => "Configuration reloaded",
        "设置已保存" => "Settings saved",
        "内核已切换" => "Core switched",
        "内核已重启" => "Core restarted",
        "已经是最新内核版本" => "Core is already up to date",
        "内核版本已更新" => "Core updated",
        "DNS 配置已保存" => "DNS configuration saved",
        "DNS 覆写已开启" => "DNS override enabled",
        "DNS 覆写已关闭" => "DNS override disabled",
        "检测到当前订阅包含自定义 DNS 配置，已自动关闭 DNS 覆写。" => {
            "Custom DNS detected in profile; DNS override was disabled."
        }
        "流量隧道已保存" => "Traffic tunnels saved",
        "更新地理数据失败" => "Failed to update geo data",
        "地理数据已更新" => "Geo data updated",
        "规则已更新并生效" => "Rule updated and applied",
        "规则已添加并生效" => "Rule added and applied",
        "本地备份已创建" => "Local backup created",
        "备份已恢复" => "Backup restored",
        "备份已删除" => "Backup deleted",
        "备份已导入" => "Backup imported",
        "备份已导出" => "Backup exported",
        "已请求安装服务，请在系统提示中确认" => "Service install requested; confirm the system prompt",
        "已请求卸载服务，请在系统提示中确认" => "Service uninstall requested; confirm the system prompt",
        "已请求修复服务，请在系统提示中确认" => "Service repair requested; confirm the system prompt",
        "已请求重新安装服务，请在系统提示中确认" => "Service reinstall requested; confirm the system prompt",
        "服务安装失败" => "Service installation failed",
        "本次改为 Sidecar 运行" => "Switched to Sidecar mode for this session",
        "链式代理已断开" => "Proxy chain disconnected",
        "链式代理已断开，但内核没有响应" => "Proxy chain disconnected, but core did not respond",
        "链式代理已写入并重载" => "Proxy chain applied and reloaded",
        "链式代理已写入，但内核没有响应" => "Proxy chain saved, but core did not respond",
        "更新集合失败" => "Failed to update provider",
        "外部控制器已保存" => "External controller saved",
        "控制器地址不能为空" => "Controller address cannot be empty",
        "访问密钥不能为空" => "Access secret cannot be empty",
        "跨域设置已保存" => "CORS settings saved",
        "已打开 UWP 工具" => "Opened UWP loopback tool",
        "无法打开 UWP 工具" => "Failed to open UWP loopback tool",
        "当前系统没有 UWP 工具" => "UWP loopback tool is unavailable on this platform",
        "测试项已保存" => "Test sites saved",
        "主题已保存" => "Theme saved",
        "PAC 已保存" => "PAC script saved",
        "无法启动 PAC 服务" => "Failed to start PAC server",
        "请在系统设置中修改代理" => "Configure system proxy in OS settings",
        "请在系统设置中修改开机自启" => "Configure launch at login in OS settings",
        "有新版本可用" => "A new version is available",
        "当前已是最新版本" => "Already up to date",
        "检查更新失败" => "Failed to check for updates",
        "没有可下载的安装包" => "No downloadable installer found",
        "开始下载更新" => "Started downloading update",
        "正在取消下载" => "Cancelling download",
        "已取消下载" => "Download cancelled",
        "下载更新失败" => "Failed to download update",
        "无法保存安装包" => "Failed to save installer",
        "安装程序已启动" => "Installer launched",
        "无法读取内核版本" => "Failed to read core version",
        "当前系统没有可下载的内核" => "No downloadable core binary for this platform",
        "内核安装包过大" => "Core package exceeds size limit",
        "解压内核失败" => "Failed to extract core package",
        "读取代理失败" => "Failed to fetch proxies",
        "找不到代理组" => "Proxy group not found",
        "找不到当前程序" => "Could not locate current executable",
        "无法重启应用" => "Failed to restart application",
        other => other,
    }
    .to_string()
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

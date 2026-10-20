use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Proxies,
    Profiles,
    Connections,
    Rules,
    Logs,
    Unlock,
    Settings,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Home,
        Page::Proxies,
        Page::Profiles,
        Page::Connections,
        Page::Rules,
        Page::Logs,
        Page::Unlock,
        Page::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Proxies => "proxies",
            Page::Profiles => "profiles",
            Page::Connections => "connections",
            Page::Rules => "rules",
            Page::Logs => "logs",
            Page::Unlock => "unlock",
            Page::Settings => "settings",
        }
    }

    pub fn label(self, english: bool) -> &'static str {
        match (english, self) {
            (false, Page::Home) => "首 页",
            (false, Page::Proxies) => "代 理",
            (false, Page::Profiles) => "订 阅",
            (false, Page::Connections) => "连 接",
            (false, Page::Rules) => "规 则",
            (false, Page::Logs) => "日 志",
            (false, Page::Unlock) => "测 试",
            (false, Page::Settings) => "设 置",
            (true, Page::Home) => "Home",
            (true, Page::Proxies) => "Proxies",
            (true, Page::Profiles) => "Profiles",
            (true, Page::Connections) => "Connections",
            (true, Page::Rules) => "Rules",
            (true, Page::Logs) => "Logs",
            (true, Page::Unlock) => "Tests",
            (true, Page::Settings) => "Settings",
        }
    }

    pub fn mark(self) -> &'static str {
        match self {
            Page::Home => "H",
            Page::Proxies => "P",
            Page::Profiles => "S",
            Page::Connections => "C",
            Page::Rules => "R",
            Page::Logs => "L",
            Page::Unlock => "T",
            Page::Settings => "G",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HomeCards {
    pub profile: bool,
    pub proxy: bool,
    pub network: bool,
    pub mode: bool,
    pub traffic: bool,
    pub clashinfo: bool,
    pub systeminfo: bool,
    pub test: bool,
    pub ip: bool,
}

impl Default for HomeCards {
    fn default() -> Self {
        Self {
            profile: true,
            proxy: true,
            network: true,
            mode: true,
            traffic: true,
            clashinfo: true,
            systeminfo: true,
            test: true,
            ip: true,
        }
    }
}

impl HomeCards {
    pub fn pairs(&self) -> [(&'static str, &'static str, bool); 9] {
        [
            ("profile", "订阅卡", self.profile),
            ("proxy", "当前代理卡", self.proxy),
            ("network", "网络设置卡", self.network),
            ("mode", "代理模式卡", self.mode),
            ("traffic", "流量统计卡", self.traffic),
            ("test", "网站测试卡", self.test),
            ("ip", "IP 信息卡", self.ip),
            ("clashinfo", "Clash 信息卡", self.clashinfo),
            ("systeminfo", "系统信息卡", self.systeminfo),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct VergeView {
    pub language: String,
    pub theme_mode: String,
    pub collapse_navbar: bool,
    pub system_proxy: bool,
    pub tun: bool,
    pub auto_launch: bool,
    pub silent_start: bool,
    pub mixed_port: u16,
    pub allow_lan: bool,
    pub ipv6: bool,
    pub log_level: String,
    pub mode: String,
    pub controller: String,
    pub secret: String,
    pub version: String,
    pub webdav_url: String,
    pub webdav_user: String,
    pub webdav_pass: String,
    pub latency_url: String,
    pub latency_timeout: u64,
    pub home_cards: HomeCards,
    pub traffic_graph: bool,
    pub auto_check_update: bool,
    pub bypass: String,
    pub clash_core: String,
    pub app_home: String,
    pub tray_event: String,
    pub env_type: String,
    pub start_page: String,
    pub startup_script: String,
    pub enable_memory: bool,
    pub enable_group_icon: bool,
    pub menu_icon: String,
    pub notice_position: String,
    pub unified_delay: bool,
    pub enable_dns: bool,
    pub enable_external_controller: bool,
    pub hover_navigator: bool,
    pub pause_traffic_on_blur: bool,
    pub enable_tray_speed: bool,
    pub enable_tray_icon: bool,
    pub enable_global_hotkey: bool,
    pub hotkeys: Vec<String>,
    pub enable_proxy_guard: bool,
    pub proxy_guard_duration: u64,
    pub use_default_bypass: bool,
    pub enable_bypass_check: bool,
    pub proxy_auto_config: bool,
    pub proxy_host: String,
    pub pac_file_content: String,
    pub web_ui_list: Vec<String>,
    pub socks_port: u16,
    pub socks_enabled: bool,
    pub http_port: u16,
    pub http_enabled: bool,
    pub enable_auto_delay: bool,
    pub auto_delay_minutes: u64,
    pub auto_close_connection: bool,
    pub auto_log_clean: i32,
    pub enable_builtin_enhanced: bool,
    pub proxy_layout_column: u8,
    pub auto_backup: bool,
    pub auto_backup_hours: u64,
    pub auto_backup_on_change: bool,
    pub hover_navigator_delay: u64,
    pub dns_text: String,
    pub tunnels: Vec<TunnelRow>,
}

impl Default for VergeView {
    fn default() -> Self {
        Self {
            language: "zh".into(),
            theme_mode: "system".into(),
            collapse_navbar: false,
            system_proxy: false,
            tun: false,
            auto_launch: false,
            silent_start: false,
            mixed_port: 7897,
            allow_lan: false,
            ipv6: false,
            log_level: "info".into(),
            mode: "rule".into(),
            controller: "127.0.0.1:9097".into(),
            secret: String::new(),
            version: String::new(),
            webdav_url: String::new(),
            webdav_user: String::new(),
            webdav_pass: String::new(),
            latency_url: "https://www.gstatic.com/generate_204".into(),
            latency_timeout: 5000,
            home_cards: HomeCards::default(),
            traffic_graph: true,
            auto_check_update: true,
            bypass: String::new(),
            clash_core: "verge-mihomo".into(),
            app_home: String::new(),
            tray_event: "none".into(),
            env_type: "bash".into(),
            start_page: "/".into(),
            startup_script: String::new(),
            enable_memory: true,
            enable_group_icon: true,
            menu_icon: "monochrome".into(),
            notice_position: "top-right".into(),
            unified_delay: false,
            enable_dns: false,
            enable_external_controller: false,
            hover_navigator: true,
            pause_traffic_on_blur: false,
            enable_tray_speed: false,
            enable_tray_icon: true,
            enable_global_hotkey: true,
            hotkeys: Vec::new(),
            enable_proxy_guard: false,
            proxy_guard_duration: 30,
            use_default_bypass: true,
            enable_bypass_check: true,
            proxy_auto_config: false,
            proxy_host: "127.0.0.1".into(),
            pac_file_content: String::new(),
            web_ui_list: Vec::new(),
            socks_port: 7898,
            socks_enabled: false,
            http_port: 7899,
            http_enabled: false,
            enable_auto_delay: false,
            auto_delay_minutes: 10,
            auto_close_connection: true,
            auto_log_clean: 2,
            enable_builtin_enhanced: true,
            proxy_layout_column: 0,
            auto_backup: false,
            auto_backup_hours: 24,
            auto_backup_on_change: true,
            hover_navigator_delay: 280,
            dns_text: String::new(),
            tunnels: Vec::new(),
        }
    }
}

impl VergeView {
    pub fn english(&self) -> bool {
        matches!(self.language.as_str(), "en" | "en-US" | "en-GB")
    }
}

#[derive(Clone, Debug)]
pub struct ProfileCard {
    pub uid: String,
    pub kind: String,
    pub name: String,
    pub file: String,
    pub url: String,
    pub home: String,
    pub updated: Option<i64>,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
    pub current: bool,
}

#[derive(Clone, Debug)]
pub struct ProxyNode {
    pub name: String,
    pub kind: String,
    pub udp: bool,
    pub delay: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ProxyGroup {
    pub name: String,
    pub kind: String,
    pub now: String,
    pub icon: String,
    pub nodes: Vec<ProxyNode>,
}

#[derive(Clone, Debug)]
pub struct ProviderInfo {
    pub name: String,
    pub vehicle: String,
    pub behavior: String,
    pub count: u64,
    pub updated: String,
}

#[derive(Clone, Debug)]
pub struct RuleRow {
    pub kind: String,
    pub payload: String,
    pub proxy: String,
}

#[derive(Clone, Debug)]
pub struct ConnectionRow {
    pub id: String,
    pub host: String,
    pub process: String,
    pub network: String,
    pub kind: String,
    pub rule: String,
    pub chains: String,
    pub upload: u64,
    pub download: u64,
    pub upload_speed: u64,
    pub download_speed: u64,
    pub source: String,
    pub destination: String,
    pub start: String,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub verge: VergeView,
    pub profiles: Vec<ProfileCard>,
    pub groups: Vec<ProxyGroup>,
    pub providers: Vec<ProviderInfo>,
    pub rule_providers: Vec<ProviderInfo>,
    pub rules: Vec<RuleRow>,
    pub connections: Vec<ConnectionRow>,
    pub upload_total: u64,
    pub download_total: u64,
    pub core_ok: bool,
    pub core_message: String,
    pub service_installed: bool,
    pub service_running: bool,
    pub backups: Vec<String>,
    pub chain: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct IpInfo {
    pub ip: String,
    pub country: String,
    pub city: String,
    pub isp: String,
    pub org: String,
    pub asn: String,
    pub timezone: String,
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub level: String,
    pub payload: String,
}

#[derive(Clone, Debug)]
pub struct Viewer {
    pub title: String,
    pub profile_uid: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    SetMode(String),
    SelectProxy { group: String, name: String },
    DelayOne { name: String },
    DelayGroup { group: String },
    CloseConnection(String),
    CloseAllConnections,
    SetSystemProxy(bool),
    SetTun(bool),
    SetAllowLan(bool),
    SetIpv6(bool),
    SetLogLevel(String),
    SetMixedPort(u16),
    SetTheme(String),
    SetLanguage(String),
    SetCollapse(bool),
    SetAutoLaunch(bool),
    SetSilentStart(bool),
    SetTrafficGraph(bool),
    SetAutoCheckUpdate(bool),
    SetHomeCard { key: String, on: bool },
    SetLatencyUrl(String),
    SetBypass(String),
    SaveWebdav { url: String, user: String, pass: String },
    ImportProfile(String),
    DeleteProfile(String),
    UpdateProfile(String),
    UpdateAllProfiles,
    ActivateProfile(String),
    ReorderProfile { uid: String, up: bool },
    ReloadRuntime,
    ViewProfile(String),
    ViewRuntime,
    SaveProfileFile { uid: String, body: String },
    TestSite { name: String, url: String },
    RefreshIp,
    UnlockAll,
    UnlockOne(String),
    CreateBackup,
    RestoreBackup(String),
    DeleteBackup(String),
    OpenDir(DirKind),
    InstallService,
    UninstallService,
    ApplyChain(Vec<String>),
    UpdateProvider { rules: bool, name: String },
    PatchVergeBool { key: String, on: bool },
    PatchVergeText { key: String, value: String },
    PatchVergeNumber { key: String, value: i64 },
    PatchClashBool { key: String, on: bool },
    PatchClashText { key: String, value: String },
    RenameProfile { uid: String, name: String },
    CreateProfile { kind: String, name: String },
    SetSocks { port: u16, enabled: bool },
    SetHttp { port: u16, enabled: bool },
    PatchVergeLines { key: String, lines: Vec<String> },
    SaveDns(String),
    SaveTunnels(Vec<TunnelRow>),
}

#[derive(Clone, Copy, Debug)]
pub enum DirKind {
    App,
    Logs,
    Core,
}

#[derive(Clone, Debug)]
pub enum Event {
    Snapshot(Snapshot),
    Notice { ok: bool, text: String },
    Delay { name: String, ms: i64 },
    Delays(HashMap<String, i64>),
    Traffic { up: u64, down: u64 },
    Memory(u64),
    Log(LogLine),
    ClearLogs,
    Ip(IpInfo),
    Site { name: String, text: String },
    Unlocks(Vec<UnlockRow>),
    UnlockItem(UnlockRow),
    Viewer { title: String, body: String, profile_uid: Option<String> },
    Seed(Seed),
    UpdateAvailable { url: String },
}

#[derive(Clone, Debug, Default)]
pub struct EditorRow {
    pub title: String,
    pub detail: String,
    pub kind: String,
    pub extra: String,
    pub raw: String,
}

#[derive(Clone, Debug)]
pub struct TunnelRow {
    pub network: String,
    pub address: String,
    pub target: String,
    pub proxy: String,
}

#[derive(Clone, Debug)]
pub struct UnlockRow {
    pub name: String,
    pub status: String,
    pub region: String,
    pub time: String,
}

#[derive(Clone, Debug, Default)]
pub struct Seed {
    pub import_url: String,
    pub port: String,
    pub latency_url: String,
    pub bypass: String,
    pub webdav_url: String,
    pub webdav_user: String,
    pub webdav_pass: String,
    pub socks: String,
    pub http: String,
    pub host: String,
}

pub fn mode_label(mode: &str, english: bool) -> &'static str {
    match (english, mode) {
        (false, "global") => "全局",
        (false, "direct") => "直连",
        (false, _) => "规则",
        (true, "global") => "Global",
        (true, "direct") => "Direct",
        (true, _) => "Rule",
    }
}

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

    pub fn route(self) -> &'static str {
        match self {
            Page::Home => "/",
            Page::Proxies => "/proxies",
            Page::Profiles => "/profile",
            Page::Connections => "/connections",
            Page::Rules => "/rules",
            Page::Logs => "/logs",
            Page::Unlock => "/unlock",
            Page::Settings => "/settings",
        }
    }

    pub fn from_nav(token: &str) -> Option<Page> {
        let token = token.trim();
        Page::ALL.into_iter().find(|page| page.route() == token || page.id() == token)
    }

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

#[derive(Clone, Debug, Default)]
pub struct ThemeSetting {
    pub primary_color: String,
    pub secondary_color: String,
    pub primary_text: String,
    pub secondary_text: String,
    pub info_color: String,
    pub warning_color: String,
    pub error_color: String,
    pub success_color: String,
    pub font_family: String,
    pub css_injection: String,
}

#[derive(Clone, Debug, Default)]
pub struct ProfileDnsSetting {
    pub enabled: bool,
    pub confirmation: String,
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
    pub web_ui_set: bool,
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
    pub app_log_level: String,
    pub app_log_max_size: u64,
    pub app_log_max_count: u64,
    pub tun_detail: TunView,
    pub auto_lightweight: bool,
    pub lightweight_minutes: u64,
    pub redir_port: u16,
    pub redir_enabled: bool,
    pub tproxy_port: u16,
    pub tproxy_enabled: bool,
    pub cors_private: bool,
    pub cors_origins: Vec<String>,
    pub cors_set: bool,
    pub test_list: Vec<TestSite>,
    pub test_list_set: bool,
    pub theme: ThemeSetting,
    pub menu_order: Vec<String>,
    pub tray_groups_mode: String,
    pub tray_inline_outbound: bool,
    pub common_tray_icon: bool,
    pub sysproxy_tray_icon: bool,
    pub tun_tray_icon: bool,
    pub proxy_tools_left: bool,
    pub profile_dns: HashMap<String, ProfileDnsSetting>,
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
            tray_event: "main_window".into(),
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
            web_ui_set: false,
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
            app_log_level: "info".into(),
            app_log_max_size: 128,
            app_log_max_count: 8,
            tun_detail: TunView::default(),
            auto_lightweight: false,
            lightweight_minutes: 10,
            redir_port: 7895,
            redir_enabled: false,
            tproxy_port: 7896,
            tproxy_enabled: false,
            cors_private: true,
            cors_origins: Vec::new(),
            cors_set: false,
            test_list: Vec::new(),
            test_list_set: false,
            theme: ThemeSetting::default(),
            menu_order: Vec::new(),
            tray_groups_mode: "default".into(),
            tray_inline_outbound: false,
            common_tray_icon: false,
            sysproxy_tray_icon: false,
            tun_tray_icon: false,
            proxy_tools_left: false,
            profile_dns: HashMap::new(),
        }
    }
}

impl VergeView {
    pub fn dns_request(&self, uid: &str) -> (bool, String) {
        if let Some(row) = self.profile_dns.get(uid) {
            (row.enabled, row.confirmation.clone())
        } else {
            (self.enable_dns, String::new())
        }
    }
}

impl VergeView {
    pub fn english(&self) -> bool {
        matches!(self.language.as_str(), "en" | "en-US" | "en-GB")
    }
}

#[derive(Clone, Debug)]
pub struct ProfileOption {
    pub user_agent: String,
    pub with_proxy: bool,
    pub self_proxy: bool,
    pub update_interval: u64,
    pub timeout_seconds: u64,
    pub invalid_certs: bool,
    pub allow_auto: bool,
    pub merge: String,
    pub script: String,
    pub rules: String,
    pub proxies: String,
    pub groups: String,
}

impl Default for ProfileOption {
    fn default() -> Self {
        Self {
            user_agent: String::new(),
            with_proxy: false,
            self_proxy: false,
            update_interval: 0,
            timeout_seconds: 0,
            invalid_certs: false,
            allow_auto: true,
            merge: String::new(),
            script: String::new(),
            rules: String::new(),
            proxies: String::new(),
            groups: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProfileCard {
    pub uid: String,
    pub kind: String,
    pub name: String,
    pub desc: String,
    pub file: String,
    pub url: String,
    pub home: String,
    pub updated: Option<i64>,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
    pub current: bool,
    pub option: ProfileOption,
    pub selected: Vec<(String, String)>,
    pub latency_urls: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct ProfileForm {
    pub uid: String,
    pub name: String,
    pub desc: String,
    pub url: String,
    pub user_agent: String,
    pub update_interval: u64,
    pub timeout_seconds: u64,
    pub with_proxy: bool,
    pub self_proxy: bool,
    pub invalid_certs: bool,
    pub allow_auto: bool,
}

#[derive(Clone, Debug)]
pub struct ProxyNode {
    pub name: String,
    pub kind: String,
    pub udp: bool,
    pub tfo: bool,
    pub xudp: bool,
    pub mptcp: bool,
    pub smux: bool,
    pub delay: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ProxyGroup {
    pub name: String,
    pub kind: String,
    pub now: String,
    pub fixed: String,
    pub icon: String,
    pub hidden: bool,
    pub nodes: Vec<ProxyNode>,
}

fn default_show_detail() -> bool { true }

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ProxyHeadState {
    #[serde(default)]
    pub sort: String,
    #[serde(default = "default_show_detail")]
    pub show: bool,
    #[serde(default)]
    pub filter: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub whole_word: bool,
    #[serde(default)]
    pub use_regex: bool,
    #[serde(default)]
    pub filter_open: bool,
    #[serde(default)]
    pub url_open: bool,
}

impl Default for ProxyHeadState {
    fn default() -> Self {
        Self {
            sort: String::new(),
            show: true,
            filter: String::new(),
            case_sensitive: false,
            whole_word: false,
            use_regex: false,
            filter_open: false,
            url_open: false,
        }
    }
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
    pub raw_host: String,
    pub process: String,
    pub process_path: String,
    pub network: String,
    pub kind: String,
    pub rule: String,
    pub rule_payload: String,
    pub chains: String,
    pub upload: u64,
    pub download: u64,
    pub upload_speed: u64,
    pub download_speed: u64,
    pub source: String,
    pub source_ip: String,
    pub source_port: String,
    pub destination: String,
    pub destination_ip: String,
    pub destination_port: String,
    pub remote_destination: String,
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
    pub script_logs: HashMap<String, Vec<(String, String)>>,
    pub os_proxy_on: bool,
    pub os_proxy_server: String,
    pub os_proxy_pac: String,
    pub last_check: String,
}

#[derive(Clone, Debug)]
pub struct IpInfo {
    pub ip: String,
    pub country: String,
    pub country_code: String,
    pub region: String,
    pub city: String,
    pub isp: String,
    pub org: String,
    pub asn: String,
    pub timezone: String,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub ok: bool,
    pub text: String,
    pub created: std::time::Instant,
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub level: String,
    pub payload: String,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    SetMode(String),
    SelectProxy { group: String, name: String },
    DelayOne { name: String, url: String },
    DelayGroup { group: String, url: String },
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
    UpdateProfile { uid: String, via: String },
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
    ApplyChain { nodes: Vec<String>, group: String },
    UpdateProvider { rules: bool, name: String },
    PatchVergeBool { key: String, on: bool },
    PatchVergeText { key: String, value: String },
    PatchVergeNumber { key: String, value: i64 },
    PatchClashBool { key: String, on: bool },
    CreateProfile { kind: String, name: String },
    SetSocks { port: u16, enabled: bool },
    SetHttp { port: u16, enabled: bool },
    PatchVergeLines { key: String, lines: Vec<String> },
    SaveDns(String),
    SetDnsOverride { enabled: bool, confirmation: String },
    SaveLatencyUrl { group: String, url: String },
    SaveTunnels(Vec<TunnelRow>),
    SaveProfileForm(ProfileForm),
    OpenProfileFile(String),
    OpenLinked { parent: String, kind: String },
    UnfixProxy { group: String },
    UpdateGeo,
    SaveTun(TunView),
    SetRedir { port: u16, enabled: bool },
    SetTproxy { port: u16, enabled: bool },
    SetController { address: String, secret: String, enabled: bool },
    SaveCors { private_network: bool, origins: Vec<String> },
    RestartCore,
    OpenUwp,
    ListIfaces,
    SaveTests(Vec<TestSite>),
    SaveTheme(ThemeSetting),
    UpgradeCore,
    UploadWebdav,
    ListWebdav,
    DeleteWebdav(String),
    RestoreWebdav(String),
    RunHotkey(String),
    ImportBackup(String),
    ExportBackup { name: String, dest: String },
    SavePac(String),
    CheckUpdate,
    DownloadUpdate,
    CancelUpdate,
    ReinstallService,
    RepairService,
    ContinueSidecar,
    SaveConnectionRule { rule_type: String, rule_value: String, policy: String },
    Quit,
    RestartApp,
}

#[derive(Clone, Debug)]
pub struct Work {
    pub job: Option<String>,
    pub cmd: Cmd,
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
    Delays(HashMap<String, i64>),
    Traffic { up: u64, down: u64 },
    Memory(u64),
    Log(LogLine),
    Ip(IpInfo),
    Site { name: String, text: String },
    Unlocks(Vec<UnlockRow>),
    UnlockItem(UnlockRow),
    Viewer { title: String, body: String, profile_uid: Option<String> },
    Seed(Seed),
    UpdateAvailable { url: String, asset: String },
    UpdateBusy(bool),
    DnsPrompt(String),
    Settled { job: Option<String> },
    Webdav(Vec<String>),
    Window(String),
    Ifaces(Vec<NetIface>),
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
pub struct TestSite {
    pub uid: String,
    pub name: String,
    pub url: String,
    pub icon: String,
}

#[derive(Clone, Debug)]
pub struct NetIface {
    pub name: String,
    pub mac: String,
    pub v4: Vec<String>,
    pub v6: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TunView {
    pub stack: String,
    pub device: String,
    pub auto_route: bool,
    pub auto_redirect: bool,
    pub auto_detect: bool,
    pub strict_route: bool,
    pub dns_hijack: String,
    pub dns_mode: String,
    pub route_exclude: String,
    pub mtu: u64,
}

impl Default for TunView {
    fn default() -> Self {
        Self {
            stack: "gvisor".into(),
            device: "Mihomo".into(),
            auto_route: true,
            auto_redirect: false,
            auto_detect: true,
            strict_route: false,
            dns_hijack: "any:53".into(),
            dns_mode: String::new(),
            route_exclude: String::new(),
            mtu: 1500,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TunnelRow {
    pub network: String,
    pub address: String,
    pub target: String,
    pub proxy: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct UnlockRow {
    pub name: String,
    pub status: String,
    pub region: String,
    pub time: String,
}

#[derive(Clone, Debug, Default)]
pub struct Seed {
    pub port: String,
    pub latency_url: String,
    pub bypass: String,
    pub webdav_url: String,
    pub webdav_user: String,
    pub webdav_pass: String,
    pub socks: String,
    pub http: String,
    pub host: String,
    pub redir: String,
    pub tproxy: String,
    pub controller: String,
    pub secret: String,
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

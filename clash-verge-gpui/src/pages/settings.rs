use crate::app::{VergeApp, set_input};
use crate::bridge::open_url;
use crate::model::*;
use crate::motion;
use crate::style::*;
use crate::widgets::{
    accent, card_bg, danger_color, hover_bg, info_color, ink, line, line_strong, modal_shell,
    muted, page_frame, proto_badge, section_card_icon, segmented_tabs, setting_link_icon,
    setting_row, setting_row_desc, status_pill, subtle, success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, Keystroke, MouseButton, ParentElement, SharedString, Window, div, px, rgb,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const LITE_DELAY_CHOICES: [(&str, &str, &str, i64); 5] = [
    ("lite-5", "5 分钟", "5 min", 5),
    ("lite-10", "10 分钟", "10 min", 10),
    ("lite-15", "15 分钟", "15 min", 15),
    ("lite-30", "30 分钟", "30 min", 30),
    ("lite-60", "60 分钟", "60 min", 60),
];

#[derive(Clone, Copy)]
enum SearchTarget {
    Panel(&'static str),
    NetGear(&'static str),
    Section(&'static str),
    ActionRuntime,
}

#[derive(Clone, Copy)]
struct SearchEntry {
    id: &'static str,
    zh: &'static str,
    en: &'static str,
    section_zh: &'static str,
    section_en: &'static str,
    path_zh: &'static str,
    path_en: &'static str,
    keywords: &'static str,
    icon: IconName,
    target: SearchTarget,
    platform: Option<&'static str>,
}

const SETTINGS_CATALOG: &[SearchEntry] = &[
    // System Settings
    SearchEntry {
        id: "sys-tun",
        zh: "虚拟网卡模式 (TUN)",
        en: "TUN Mode",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "虚拟网卡设置",
        path_en: "TUN Settings",
        keywords: "tun vpn virtual nic stack device mtu dns hijack auto route strict route 虚拟网卡 堆栈 设备 路由",
        icon: IconName::Shield,
        target: SearchTarget::NetGear("tun"),
        platform: None,
    },
    SearchEntry {
        id: "sys-tun-detail",
        zh: "TUN 堆栈 / 设备 / MTU / DNS 劫持",
        en: "TUN Stack / Device / MTU / DNS Hijack",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "虚拟网卡设置",
        path_en: "TUN Settings",
        keywords: "gvisor system mixed route exclude address auto detect redirect 排除网段 严格路由 自动路由",
        icon: IconName::EthernetPort,
        target: SearchTarget::NetGear("tun"),
        platform: None,
    },
    SearchEntry {
        id: "sys-proxy",
        zh: "系统代理",
        en: "System Proxy",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "系统代理设置",
        path_en: "System Proxy Settings",
        keywords: "system proxy sysproxy pac bypass guard host 系统代理 绕过 守卫 代理主机",
        icon: IconName::Monitor,
        target: SearchTarget::NetGear("system"),
        platform: None,
    },
    SearchEntry {
        id: "sys-pac",
        zh: "PAC 模式与代理绕过",
        en: "PAC Mode & Proxy Bypass",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "系统代理设置",
        path_en: "System Proxy Settings",
        keywords: "pac script bypass default guard duration proxy host 脚本 绕过 守卫间隔",
        icon: IconName::FileCode,
        target: SearchTarget::NetGear("system"),
        platform: None,
    },
    SearchEntry {
        id: "sys-autolaunch",
        zh: "开机自启",
        en: "Launch at Login",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "系统设置",
        path_en: "System Settings",
        keywords: "auto launch startup boot login 开机 自启 启动",
        icon: IconName::Power,
        target: SearchTarget::Section("system"),
        platform: None,
    },
    SearchEntry {
        id: "sys-silent",
        zh: "静默启动",
        en: "Silent Start",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "系统设置",
        path_en: "System Settings",
        keywords: "silent start minimize tray hidden 静默 启动 托盘",
        icon: IconName::Shield,
        target: SearchTarget::Section("system"),
        platform: None,
    },
    SearchEntry {
        id: "sys-service",
        zh: "服务模式 / 安装 / 卸载 / 修复 / Sidecar",
        en: "Service Mode / Install / Uninstall / Repair / Sidecar",
        section_zh: "系统设置",
        section_en: "System Settings",
        path_zh: "运行模式",
        path_en: "Running Mode",
        keywords: "service install uninstall reinstall repair sidecar running mode 服务 安装 卸载 重装 修复 运行模式",
        icon: IconName::Server,
        target: SearchTarget::Section("system"),
        platform: None,
    },
    // Clash Settings
    SearchEntry {
        id: "clash-lan",
        zh: "允许局域网连接",
        en: "Allow LAN",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "Clash 设置",
        path_en: "Clash Settings",
        keywords: "allow lan local network share 局域网 共享",
        icon: IconName::Cpu,
        target: SearchTarget::Section("clash"),
        platform: None,
    },
    SearchEntry {
        id: "clash-dns",
        zh: "DNS 覆写与高级配置",
        en: "DNS Override & Configuration",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "DNS 配置",
        path_en: "DNS Settings",
        keywords: "dns override fake-ip redir-host nameserver fallback hosts geoip h3 listen policy 域名解析 覆写 黑名单 白名单",
        icon: IconName::Globe,
        target: SearchTarget::Panel("dns"),
        platform: None,
    },
    SearchEntry {
        id: "clash-ipv6",
        zh: "IPv6",
        en: "IPv6",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "Clash 设置",
        path_en: "Clash Settings",
        keywords: "ipv6 v6 dual stack 双栈",
        icon: IconName::Globe,
        target: SearchTarget::Section("clash"),
        platform: None,
    },
    SearchEntry {
        id: "clash-unified-delay",
        zh: "统一延迟",
        en: "Unified Delay",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "Clash 设置",
        path_en: "Clash Settings",
        keywords: "unified delay latency ping 统一延迟 测速",
        icon: IconName::Zap,
        target: SearchTarget::Section("clash"),
        platform: None,
    },
    SearchEntry {
        id: "clash-loglevel",
        zh: "Clash 日志等级",
        en: "Clash Log Level",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "Clash 设置",
        path_en: "Clash Settings",
        keywords: "log level debug info warning error silent 日志 等级",
        icon: IconName::FileText,
        target: SearchTarget::Section("clash"),
        platform: None,
    },
    SearchEntry {
        id: "clash-ports",
        zh: "端口设置 (Mixed / SOCKS / HTTP / Redir / Tproxy)",
        en: "Port Config (Mixed / SOCKS / HTTP / Redir / Tproxy)",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "端口设置",
        path_en: "Port Config",
        keywords: "port mixed socks http redir tproxy random 端口 混合 随机 透明代理",
        icon: IconName::Plug,
        target: SearchTarget::Panel("ports"),
        platform: None,
    },
    SearchEntry {
        id: "clash-controller",
        zh: "外部控制器与 CORS 跨域",
        en: "External Controller & CORS",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "外部控制器",
        path_en: "External Controller",
        keywords: "external controller address secret api cors origins private network 外部控制器 密钥 跨域",
        icon: IconName::Terminal,
        target: SearchTarget::Panel("controller"),
        platform: None,
    },
    SearchEntry {
        id: "clash-webui",
        zh: "网页界面 (Web UI)",
        en: "Web UI Dashboards",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "网页界面",
        path_en: "Web UI",
        keywords: "web ui dashboard metacubexd yacd zash 面板 网页界面",
        icon: IconName::ExternalLink,
        target: SearchTarget::Panel("web"),
        platform: None,
    },
    SearchEntry {
        id: "clash-core",
        zh: "Clash 内核 / 升级 / 重启 / UWP",
        en: "Clash Core / Upgrade / Restart / UWP",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "Clash 内核",
        path_en: "Clash Core",
        keywords: "core mihomo alpha release upgrade restart uwp 内核 升级 重启 正式版 预览版",
        icon: IconName::Cpu,
        target: SearchTarget::Panel("core"),
        platform: None,
    },
    SearchEntry {
        id: "clash-iface",
        zh: "网络接口",
        en: "Network Interfaces",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "网络接口",
        path_en: "Network Interfaces",
        keywords: "network interface ip ipv4 ipv6 mac adapter 网卡 接口 地址",
        icon: IconName::Network,
        target: SearchTarget::Panel("iface"),
        platform: None,
    },
    SearchEntry {
        id: "clash-geo",
        zh: "更新地理数据 (GeoIP / GeoSite)",
        en: "Update Geo Data (GeoIP / GeoSite)",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "地理数据",
        path_en: "Geo Data",
        keywords: "geo geoip geosite mmdb update 地理数据 更新",
        icon: IconName::RefreshCw,
        target: SearchTarget::Panel("geo"),
        platform: None,
    },
    SearchEntry {
        id: "clash-tunnels",
        zh: "流量隧道",
        en: "Tunnels",
        section_zh: "Clash 设置",
        section_en: "Clash Settings",
        path_zh: "流量隧道",
        path_en: "Tunnels",
        keywords: "tunnel tcp udp forward local target proxy 隧道 转发",
        icon: IconName::Cable,
        target: SearchTarget::Panel("tunnels"),
        platform: None,
    },
    // Verge Basic
    SearchEntry {
        id: "basic-lang",
        zh: "语言",
        en: "Language",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "language locale zh en chinese english 语言 中文 英文",
        icon: IconName::Languages,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-theme-mode",
        zh: "主题模式 (浅色 / 深色 / 跟随系统)",
        en: "Theme Mode (Light / Dark / System)",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "theme mode light dark system appearance 主题 浅色 深色 暗色 跟随系统",
        icon: IconName::Palette,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-theme-custom",
        zh: "主题配色 / 字体 / CSS 注入",
        en: "Theme Colors / Font / CSS Injection",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "主题设置",
        path_en: "Theme Setting",
        keywords: "theme color primary secondary font family css injection 主题 配色 颜色 字体 注入",
        icon: IconName::Palette,
        target: SearchTarget::Panel("theme"),
        platform: None,
    },
    SearchEntry {
        id: "basic-tray-click",
        zh: "托盘点击事件",
        en: "Tray Click Event",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "tray click event main window menu system proxy tun 托盘 点击 事件",
        icon: IconName::SlidersHorizontal,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-env",
        zh: "复制环境变量",
        en: "Copy Env Type",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "copy env terminal bash cmd powershell nushell fish http_proxy 环境变量 终端 复制",
        icon: IconName::Terminal,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-start-page",
        zh: "启动页",
        en: "Start Page",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "start page default route home proxies profiles 启动页 默认页面",
        icon: IconName::LayoutGrid,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-startup-script",
        zh: "启动脚本",
        en: "Startup Script",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "Verge 基础设置",
        path_en: "Verge Basic",
        keywords: "startup script browse 启动脚本",
        icon: IconName::FileCode,
        target: SearchTarget::Section("basic"),
        platform: None,
    },
    SearchEntry {
        id: "basic-layout",
        zh: "界面设置 (侧边栏 / 流量图 / 通知 / 托盘图标)",
        en: "Layout Settings (Sidebar / Traffic Graph / Notice / Tray Icons)",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "界面设置",
        path_en: "Layout Settings",
        keywords: "layout sidebar collapse traffic graph memory group icon toast notice tray speed menu icon navigator 界面 布局 侧边栏 流量图 内存 通知 托盘图标",
        icon: IconName::LayoutGrid,
        target: SearchTarget::Panel("layout"),
        platform: None,
    },
    SearchEntry {
        id: "basic-misc",
        zh: "杂项设置 (日志 / 延迟测试 / 代理列数 / 守卫)",
        en: "Misc Settings (App Log / Latency Test / Columns / Guard)",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "杂项设置",
        path_en: "Misc Settings",
        keywords: "misc auto update app log size count close connection builtin enhanced proxy column clean delay latency timeout url bypass guard pac 杂项 自动更新 日志清理 延迟测试 代理列数",
        icon: IconName::SlidersHorizontal,
        target: SearchTarget::Panel("misc"),
        platform: None,
    },
    SearchEntry {
        id: "basic-hotkey",
        zh: "全局热键与快捷键",
        en: "Global Hotkeys & Shortcuts",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "热键设置",
        path_en: "Hotkey Settings",
        keywords: "hotkey shortcut global keybind rule global direct dashboard proxy tun lite 热键 快捷键",
        icon: IconName::Keyboard,
        target: SearchTarget::Panel("hotkey"),
        platform: None,
    },
    SearchEntry {
        id: "basic-lite",
        zh: "轻量模式设置",
        en: "Lite Mode Settings",
        section_zh: "Verge 基础设置",
        section_en: "Verge Basic",
        path_zh: "轻量模式设置",
        path_en: "Lite Mode Settings",
        keywords: "lite lightweight mode auto enter delay close window 轻量模式 自动进入 延迟",
        icon: IconName::Feather,
        target: SearchTarget::Panel("lite"),
        platform: None,
    },
    // Verge Advanced
    SearchEntry {
        id: "adv-backup",
        zh: "备份与 WebDAV 云备份",
        en: "Backup & WebDAV Cloud Sync",
        section_zh: "Verge 高级设置",
        section_en: "Verge Advanced",
        path_zh: "备份设置",
        path_en: "Backup & WebDAV",
        keywords: "backup restore import export local webdav cloud schedule interval zip 备份 恢复 导出 导入 云备份",
        icon: IconName::DatabaseBackup,
        target: SearchTarget::Panel("backup"),
        platform: None,
    },
    SearchEntry {
        id: "adv-runtime",
        zh: "查看运行时配置",
        en: "View Runtime Config",
        section_zh: "Verge 高级设置",
        section_en: "Verge Advanced",
        path_zh: "运行时配置",
        path_en: "Runtime Config",
        keywords: "runtime config yaml view inspect 运行时配置 查看",
        icon: IconName::FileCode,
        target: SearchTarget::ActionRuntime,
        platform: None,
    },
    SearchEntry {
        id: "adv-folders",
        zh: "打开配置 / 内核 / 日志目录",
        en: "Open App / Core / Logs Folder",
        section_zh: "Verge 高级设置",
        section_en: "Verge Advanced",
        path_zh: "Verge 高级设置",
        path_en: "Verge Advanced",
        keywords: "open folder dir conf core logs directory 打开目录 配置目录 内核目录 日志目录",
        icon: IconName::FolderOpen,
        target: SearchTarget::Section("advanced"),
        platform: None,
    },
    SearchEntry {
        id: "adv-update",
        zh: "检查更新与版本信息",
        en: "Check Updates & Version",
        section_zh: "Verge 高级设置",
        section_en: "Verge Advanced",
        path_zh: "Verge 高级设置",
        path_en: "Verge Advanced",
        keywords: "check update download release version diagnostics quit 检查更新 下载 版本 诊断 退出",
        icon: IconName::Download,
        target: SearchTarget::Section("advanced"),
        platform: None,
    },
];

impl VergeApp {
    pub(crate) fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.settings_query.trim().to_string();
        let has_query = !query.is_empty();

        let search_input = div().w(px(210.)).child(
            Input::new(&self.settings_search_input)
                .small()
                .prefix(Icon::new(IconName::Search).xsmall().text_color(subtle(cx)))
                .when(has_query, |input| {
                    input.suffix(
                        Button::new("settings-search-clear")
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .tooltip(self.say("清空搜索", "Clear search"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                set_input(&this.settings_search_input, "", window, cx);
                                this.settings_query.clear();
                                cx.notify();
                            })),
                    )
                }),
        );

        let actions = h_flex()
            .gap_1()
            .items_center()
            .child(search_input)
            .child(
                Button::new("doc")
                    .ghost()
                    .small()
                    .icon(IconName::BookOpen)
                    .tooltip(self.say("使用手册", "Manual"))
                    .on_click(|_, _, _| open_url("https://clash-verge-rev.github.io/index.html")),
            )
            .child(
                Button::new("tg")
                    .ghost()
                    .small()
                    .icon(IconName::Send)
                    .tooltip("Telegram")
                    .on_click(|_, _, _| open_url("https://t.me/clash_verge_re")),
            )
            .child(
                Button::new("gh")
                    .ghost()
                    .small()
                    .icon(IconName::Github)
                    .tooltip("GitHub")
                    .on_click(|_, _, _| open_url("https://github.com/clash-verge-rev/clash-verge-rev")),
            );

        let panel = self.mark_text("settings-panel");
        // Release modal draft caches when closed (including via Escape in app.rs).
        if panel.is_empty() {
            self.clear_panel_drafts();
        }
        let dns_confirm = self.mark_text("dns-confirm");
        let action_confirm = self.mark_text("settings-confirm");

        let body = v_flex()
            .w_full()
            .gap_4()
            .when(has_query, |col| col.child(self.settings_search_results(&query, cx)))
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_4()
                    .flex_wrap()
                    .child(
                        v_flex()
                            .w(px(460.))
                            .min_w(px(320.))
                            .flex_grow(1.)
                            .gap_4()
                            .child(self.system_settings(cx))
                            .child(self.clash_settings(cx)),
                    )
                    .child(
                        v_flex()
                            .w(px(460.))
                            .min_w(px(320.))
                            .flex_grow(1.)
                            .gap_4()
                            .child(self.verge_settings(cx))
                            .child(self.backup_settings(cx)),
                    ),
            );

        let page = page_frame(cx, self.say("设置", "Settings"), actions, body);
        let panel_modal = if panel.is_empty() {
            None
        } else {
            Some(self.settings_panel_modal(window, &panel, cx))
        };
        let dns_modal = if dns_confirm.is_empty() {
            None
        } else {
            Some(self.dns_confirm_modal(&dns_confirm, cx))
        };
        let confirm_modal = if action_confirm.is_empty() {
            None
        } else {
            Some(self.settings_confirm_modal(&action_confirm, cx))
        };

        div()
            .relative()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(page)
            .children(panel_modal)
            .children(dns_modal)
            .children(confirm_modal)
    }

    fn clear_panel_drafts(&mut self) {
        if self.marked("hotkey-rec") || !self.hotkey_keys.is_empty() {
            self.set_mark("hotkey-rec", "0");
            self.hotkey_keys.clear();
        }
        if self.marked("dns-ready") || !self.dns_inputs.is_empty() || !self.dns_flags.is_empty() {
            self.marks.remove("dns-ready");
            self.marks.remove("dns-reset");
            self.dns_inputs.clear();
            self.dns_flags.clear();
        }
        if self.marked("theme-ready") || !self.theme_inputs.is_empty() || self.theme_css.is_some() {
            self.marks.remove("theme-ready");
            self.theme_inputs.clear();
            self.theme_css = None;
        }
        self.marks.remove("panel-seeded");
        self.marks.remove("controller-ready");
        self.marks.remove("controller-on");
        self.marks.remove("cors-ready");
        self.marks.remove("cors-private");
        self.marks.remove("secret-masked");
        self.marks.remove("webdav-pass-masked");
    }

    fn close_settings_panel(&mut self) {
        self.set_mark("settings-panel", "");
        self.clear_panel_drafts();
    }

    fn settings_search_results(&mut self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        let matches = search_settings_catalog(query);
        let count = matches.len();
        let header_title = if self.en() {
            format!("Search Results ({count})")
        } else {
            format!("搜索结果 ({count})")
        };

        let content: AnyElement = if matches.is_empty() {
            h_flex()
                .w_full()
                .py(px(18.))
                .px(px(12.))
                .items_center()
                .justify_center()
                .gap_2()
                .text_sm()
                .text_color(muted(cx))
                .child(Icon::new(IconName::Search).small().text_color(subtle(cx)))
                .child(self.say("没有找到匹配的设置项", "No matching settings found"))
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .gap(px(2.))
                .children(matches.into_iter().take(16).map(|entry| {
                    let title = self.say(entry.zh, entry.en).to_string();
                    let section = self.say(entry.section_zh, entry.section_en).to_string();
                    let path = self.say(entry.path_zh, entry.path_en).to_string();
                    let breadcrumb = if section == path {
                        section
                    } else {
                        format!("{section} / {path}")
                    };
                    let target = entry.target;
                    let badge_text = match target {
                        SearchTarget::Panel(_) | SearchTarget::NetGear(_) => {
                            self.say("弹窗", "Modal")
                        }
                        SearchTarget::ActionRuntime => self.say("查看", "View"),
                        SearchTarget::Section(_) => self.say("定位", "Locate"),
                    }
                    .to_string();

                    h_flex()
                        .id(SharedString::from(format!("settings-hit-{}", entry.id)))
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .cursor_pointer()
                        .hover(|s| s.bg(hover_bg(cx)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                set_input(&this.settings_search_input, "", window, cx);
                                this.settings_query.clear();
                                match target {
                                    SearchTarget::Panel(panel_id) => {
                                        this.set_mark("settings-highlight", "");
                                        this.set_mark("settings-panel", panel_id);
                                    }
                                    SearchTarget::NetGear(gear) => {
                                        this.set_mark("settings-highlight", "");
                                        this.set_mark("net-gear", gear);
                                    }
                                    SearchTarget::Section(sec) => {
                                        this.set_mark("settings-highlight", sec);
                                    }
                                    SearchTarget::ActionRuntime => {
                                        this.set_mark("settings-highlight", "");
                                        this.send(Cmd::ViewRuntime);
                                    }
                                }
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
                                        .w(px(26.))
                                        .h(px(26.))
                                        .rounded(px(7.))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(accent(cx).opacity(0.11))
                                        .text_color(accent(cx))
                                        .child(Icon::new(entry.icon).xsmall()),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(ink(cx))
                                                .text_ellipsis()
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted(cx))
                                                .text_ellipsis()
                                                .child(breadcrumb),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_shrink_0()
                                .child(proto_badge(badge_text, cx))
                                .child(Icon::new(IconName::ChevronRight).xsmall().text_color(subtle(cx))),
                        )
                }))
                .into_any_element()
        };

        let card = v_flex()
            .w_full()
            .rounded(px(14.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(accent(cx).opacity(0.45))
            .shadow_md()
            .overflow_hidden()
            .child(
                h_flex()
                    .w_full()
                    .px(px(14.))
                    .py(px(10.))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .border_b_1()
                    .border_color(line(cx))
                    .bg(well_bg(cx).opacity(0.5))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(IconName::Search).xsmall().text_color(accent(cx)))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(ink(cx))
                                    .child(header_title),
                            ),
                    )
                    .child(
                        Button::new("search-results-clear")
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .label(self.say("清空", "Clear"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                set_input(&this.settings_search_input, "", window, cx);
                                this.settings_query.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(div().w_full().p(px(8.)).child(content));

        motion::popover_enter(card, "settings-search-results")
    }

    fn highlight_wrap(&self, section_id: &str, card: AnyElement, cx: &Context<Self>) -> AnyElement {
        if self.mark_text("settings-highlight") != section_id {
            return card;
        }
        div()
            .w_full()
            .rounded(px(16.))
            .border_2()
            .border_color(accent(cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.set_mark("settings-highlight", "");
                    cx.notify();
                }),
            )
            .child(card)
            .into_any_element()
    }

    fn link_row_icon(
        &self,
        cx: &Context<Self>,
        panel_id: &'static str,
        icon: IconName,
        icon_color: Hsla,
        label: impl Into<SharedString>,
        hint: impl Into<SharedString>,
    ) -> AnyElement {
        let hint_text: SharedString = hint.into();
        let trailing = if hint_text.is_empty() {
            None
        } else {
            Some(hint_chip(cx, hint_text))
        };
        self.link_row_custom(cx, panel_id, icon, icon_color, label, trailing)
    }

    fn link_row_custom(
        &self,
        cx: &Context<Self>,
        panel_id: &'static str,
        icon: IconName,
        icon_color: Hsla,
        label: impl Into<SharedString>,
        trailing: Option<AnyElement>,
    ) -> AnyElement {
        div()
            .w_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.set_mark("settings-highlight", "");
                    this.set_mark("settings-panel", panel_id);
                    cx.notify();
                }),
            )
            .child(setting_link_icon(cx, icon, icon_color, label, trailing))
            .into_any_element()
    }

    fn select_text_dropdown(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        key: &'static str,
        current: &str,
        min_w: f32,
        items: &[(&'static str, &'static str, &'static str)],
    ) -> AnyElement {
        let current_label = items
            .iter()
            .find(|(_, _, val)| *val == current)
            .or_else(|| items.first())
            .map(|(zh, en, _)| self.say(zh, en).to_string())
            .unwrap_or_else(|| current.to_string());
        let app = cx.entity();
        let options: Vec<(String, String, bool)> = items
            .iter()
            .map(|(zh, en, val)| (self.say(zh, en).to_string(), (*val).to_string(), *val == current))
            .collect();
        let key_owned = key.to_string();

        Button::new(id)
            .small()
            .outline()
            .dropdown_caret(true)
            .min_w(px(min_w))
            .label(current_label)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (label, value, checked) in &options {
                    let app = app.clone();
                    let key = key_owned.clone();
                    let value = value.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label.clone())
                            .checked(*checked)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |this, cx| {
                                    this.send(Cmd::PatchVergeText {
                                        key: key.clone(),
                                        value: value.clone(),
                                    });
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    fn select_number_dropdown(
        &self,
        cx: &Context<Self>,
        id: &'static str,
        key: &'static str,
        current: u64,
        min_w: f32,
        items: &[(&'static str, &'static str, i64)],
    ) -> AnyElement {
        let current_label = items
            .iter()
            .find(|(_, _, val)| *val == current as i64)
            .map(|(zh, en, _)| self.say(zh, en).to_string())
            .unwrap_or_else(|| {
                if self.en() {
                    format!("{current} min")
                } else {
                    format!("{current} 分钟")
                }
            });
        let app = cx.entity();
        let options: Vec<(String, i64, bool)> = items
            .iter()
            .map(|(zh, en, val)| (self.say(zh, en).to_string(), *val, *val == current as i64))
            .collect();
        let key_owned = key.to_string();

        Button::new(id)
            .small()
            .outline()
            .dropdown_caret(true)
            .min_w(px(min_w))
            .label(current_label)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (label, value, checked) in &options {
                    let app = app.clone();
                    let key = key_owned.clone();
                    let value = *value;
                    menu = menu.item(
                        PopupMenuItem::new(label.clone())
                            .checked(*checked)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |this, cx| {
                                    this.send(Cmd::PatchVergeNumber {
                                        key: key.clone(),
                                        value,
                                    });
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    fn dns_confirm_modal(&mut self, source: &str, cx: &mut Context<Self>) -> AnyElement {
        let confirm = source.to_string();
        let body = v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(warning_color().opacity(0.09))
                    .border_1()
                    .border_color(warning_color().opacity(0.32))
                    .text_sm()
                    .text_color(ink(cx))
                    .whitespace_normal()
                    .child(self.say(
                        "当前订阅包含自定义 DNS 配置。开启 DNS 覆写可能覆盖这些配置，导致节点无法连接或部分网站无法访问。是否仍要开启？",
                        "This profile includes its own DNS settings. Turning override on can replace them and break connections. Turn it on anyway?",
                    )),
            );

        let footer = Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new("dns-keep")
                        .small()
                        .ghost()
                        .label(self.say("保持关闭", "Keep Off"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.marks.remove("dns-confirm");
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("dns-anyway")
                        .small()
                        .primary()
                        .loading(self.busy("dns-override"))
                        .label(self.say("仍然开启", "Turn On Anyway"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.request(
                                "dns-override",
                                Cmd::SetDnsOverride {
                                    enabled: true,
                                    confirmation: confirm.clone(),
                                },
                            );
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.marks.remove("dns-confirm");
            cx.notify();
        });

        modal_shell(
            "dns-confirm",
            440.0,
            320.0,
            self.say("是否开启 DNS 覆写？", "Turn on DNS override?"),
            Some((IconName::TriangleAlert, warning_color())),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn settings_confirm_modal(&mut self, action: &str, cx: &mut Context<Self>) -> AnyElement {
        let target = self.mark_text("settings-confirm-target");
        let english = self.en();
        let (title, desc, confirm_label): (&str, String, &str) = match action {
            "service-uninstall" => (
                self.say("卸载服务", "Uninstall Service"),
                self.say(
                    "卸载系统服务后，TUN 虚拟网卡模式将无法在非管理员权限下运行，核心将退回 Sidecar 模式。确定要继续吗？",
                    "Uninstalling the system service disables non-admin TUN mode and falls back to Sidecar mode. Continue?",
                )
                .to_string(),
                self.say("确认卸载", "Uninstall"),
            ),
            "backup-restore" => (
                self.say("恢复本地备份", "Restore Local Backup"),
                if english {
                    format!(
                        "Restore \"{target}\"? This will overwrite your current configuration and profiles and cannot be undone."
                    )
                } else {
                    format!(
                        "确定要使用本地备份“{target}”恢复吗？这会覆盖当前的全部配置与订阅文件，且无法撤销。"
                    )
                },
                self.say("确认恢复", "Restore"),
            ),
            "backup-delete" => (
                self.say("删除本地备份", "Delete Local Backup"),
                if english {
                    format!("Permanently delete local backup \"{target}\"? This cannot be undone.")
                } else {
                    format!("确定要永久删除本地备份“{target}”吗？此操作无法撤销。")
                },
                self.say("确认删除", "Delete"),
            ),
            "webdav-restore" => (
                self.say("恢复 WebDAV 备份", "Restore WebDAV Backup"),
                if english {
                    format!(
                        "Download and restore \"{target}\" from WebDAV? Your current configuration and profiles will be overwritten."
                    )
                } else {
                    format!(
                        "确定要从 WebDAV 恢复备份“{target}”吗？这会覆盖当前的全部配置与订阅文件。"
                    )
                },
                self.say("确认恢复", "Restore"),
            ),
            _ => (
                self.say("删除 WebDAV 备份", "Delete WebDAV Backup"),
                if english {
                    format!(
                        "Permanently delete \"{target}\" from the WebDAV server? This cannot be undone."
                    )
                } else {
                    format!("确定要从 WebDAV 服务器永久删除备份“{target}”吗？此操作无法撤销。")
                },
                self.say("确认删除", "Delete"),
            ),
        };

        let body = v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(danger_color().opacity(0.09))
                    .border_1()
                    .border_color(danger_color().opacity(0.32))
                    .text_sm()
                    .text_color(ink(cx))
                    .whitespace_normal()
                    .child(desc),
            );

        let action_owned = action.to_string();
        let target_owned = target;
        let footer = Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new("settings-confirm-cancel")
                        .small()
                        .ghost()
                        .label(self.say("取消", "Cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.marks.remove("settings-confirm");
                            this.marks.remove("settings-confirm-target");
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("settings-confirm-ok")
                        .small()
                        .danger()
                        .label(confirm_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            match action_owned.as_str() {
                                "service-uninstall" => {
                                    this.request("service", Cmd::UninstallService);
                                }
                                "backup-restore" => {
                                    this.request(
                                        format!("backup:{target_owned}"),
                                        Cmd::RestoreBackup(target_owned.clone()),
                                    );
                                }
                                "backup-delete" => {
                                    this.request(
                                        format!("backup-del:{target_owned}"),
                                        Cmd::DeleteBackup(target_owned.clone()),
                                    );
                                }
                                "webdav-restore" => {
                                    this.request(
                                        format!("webdav:{target_owned}"),
                                        Cmd::RestoreWebdav(target_owned.clone()),
                                    );
                                }
                                "webdav-delete" => {
                                    this.request(
                                        format!("webdav-del:{target_owned}"),
                                        Cmd::DeleteWebdav(target_owned.clone()),
                                    );
                                }
                                _ => {}
                            }
                            this.marks.remove("settings-confirm");
                            this.marks.remove("settings-confirm-target");
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.marks.remove("settings-confirm");
            this.marks.remove("settings-confirm-target");
            cx.notify();
        });

        modal_shell(
            "settings-confirm",
            440.0,
            300.0,
            title,
            Some((IconName::TriangleAlert, danger_color())),
            move |window, cx| on_close(&(), window, cx),
            body,
            footer,
            cx,
        )
    }

    fn system_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let (service_label, service_color) = if self.snap.service_running {
            (self.say("服务模式运行中", "Service Active"), success_color())
        } else if self.snap.service_installed {
            (self.say("服务已安装 (未运行)", "Service Installed"), warning_color())
        } else {
            (self.say("Sidecar 模式", "Sidecar Mode"), muted(cx))
        };
        let app = cx.entity();
        let service_actions: Vec<(String, IconName, Cmd)> = vec![
            (
                self.say("安装服务", "Install Service").to_string(),
                IconName::Shield,
                Cmd::InstallService,
            ),
            (
                self.say("重新安装服务", "Reinstall Service").to_string(),
                IconName::RefreshCw,
                Cmd::ReinstallService,
            ),
            (
                self.say("修复服务", "Repair Service").to_string(),
                IconName::Wrench,
                Cmd::RepairService,
            ),
            (
                self.say("卸载服务", "Uninstall Service").to_string(),
                IconName::Trash,
                Cmd::UninstallService,
            ),
            (
                self.say("本次改用 Sidecar", "Use Sidecar Mode").to_string(),
                IconName::Terminal,
                Cmd::ContinueSidecar,
            ),
        ];
        let service_menu_btn = Button::new("service-manage-menu")
            .loading(self.busy("service"))
            .small()
            .outline()
            .dropdown_caret(true)
            .label(if self.snap.service_running {
                self.say("管理", "Manage")
            } else {
                self.say("选项", "Options")
            })
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (idx, (label, icon, cmd)) in service_actions.iter().enumerate() {
                    if idx == 4 {
                        menu = menu.item(PopupMenuItem::separator());
                    }
                    let app = app.clone();
                    let cmd = cmd.clone();
                    menu = menu.item(PopupMenuItem::new(label.clone()).icon(*icon).on_click(
                        move |_, _, cx| {
                            app.update(cx, |this, cx| {
                                if matches!(cmd, Cmd::UninstallService) {
                                    this.set_mark("settings-confirm", "service-uninstall");
                                    this.set_mark("settings-confirm-target", "");
                                } else {
                                    this.request("service", cmd.clone());
                                }
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            });

        let card = section_card_icon(
            cx,
            IconName::Shield,
            success_color(),
            self.say("系统设置", "System Settings"),
            v_flex()
                .gap(px(2.))
                .child(setting_row_desc(
                    self.say("虚拟网卡模式 (TUN)", "TUN Mode"),
                    self.say(
                        "接管系统所有流量，启用时通常无需再开启系统代理",
                        "Takes over all system traffic; system proxy is usually unnecessary.",
                    ),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("set-tun-gear")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Settings)
                                .tooltip(self.say("虚拟网卡设置", "TUN Settings"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_mark("net-gear", "tun");
                                    cx.notify();
                                })),
                        )
                        .child(self.hold(
                            "tun",
                            Switch::new("set-tun")
                                .checked(verge.tun)
                                .disabled(self.busy("tun"))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.request("tun", Cmd::SetTun(*on));
                                    cx.notify();
                                })),
                        )),
                    cx,
                ))
                .child(setting_row_desc(
                    self.say("系统代理", "System Proxy"),
                    self.say(
                        "自动修改操作系统代理设置，点击齿轮可调整绕过规则",
                        "Modifies OS proxy settings automatically; click gear for bypass rules.",
                    ),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("set-proxy-gear")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Settings)
                                .tooltip(self.say("系统代理设置", "System Proxy Settings"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_mark("net-gear", "system");
                                    cx.notify();
                                })),
                        )
                        .child(self.hold(
                            "sysproxy",
                            Switch::new("set-proxy")
                                .checked(verge.system_proxy)
                                .disabled(self.busy("sysproxy"))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.request("sysproxy", Cmd::SetSystemProxy(*on));
                                    cx.notify();
                                })),
                        )),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("开机自启", "Launch at Login"),
                    self.hold(
                        "autolaunch",
                        Switch::new("set-launch")
                            .checked(verge.auto_launch)
                            .disabled(self.busy("autolaunch"))
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.request("autolaunch", Cmd::SetAutoLaunch(*on));
                                cx.notify();
                            })),
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("静默启动", "Silent Start"),
                    Switch::new("set-silent")
                        .checked(verge.silent_start)
                        .on_change(cx.listener(|this, on, _, cx| {
                            this.send(Cmd::SetSilentStart(*on));
                            cx.notify();
                        })),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("运行模式", "Running Mode"),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(motion::pulsing_dot(
                            "settings-service-dot",
                            service_color,
                            self.snap.service_running,
                        ))
                        .child(status_pill(service_label, service_color))
                        .when(!self.snap.service_running, |row| {
                            row.child(
                                Button::new("install-service-quick")
                                    .loading(self.busy("service"))
                                    .small()
                                    .primary()
                                    .label(self.say("安装服务", "Install"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request("service", Cmd::InstallService);
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(service_menu_btn),
                    cx,
                )),
        );

        self.highlight_wrap("system", card, cx)
    }

    fn clash_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let log_levels: [(&str, &str); 5] = [
            ("Debug", "debug"),
            ("Info", "info"),
            ("Warning", "warning"),
            ("Error", "error"),
            ("Silent", "silent"),
        ];
        let current_log_label = log_levels
            .iter()
            .find(|(_, val)| *val == verge.log_level.as_str())
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Info");
        let app = cx.entity();
        let current_log_val = verge.log_level.clone();
        let log_dropdown = Button::new("clash-log-level-menu")
            .small()
            .outline()
            .dropdown_caret(true)
            .loading(self.busy_prefix("log:"))
            .min_w(px(116.))
            .label(current_log_label)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (lbl, val) in log_levels {
                    let app = app.clone();
                    let checked = current_log_val == val;
                    menu = menu.item(PopupMenuItem::new(lbl).checked(checked).on_click(
                        move |_, _, cx| {
                            app.update(cx, |this, cx| {
                                this.request(
                                    format!("log:{val}"),
                                    Cmd::SetLogLevel(val.to_string()),
                                );
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            });

        let dns_on = self
            .snap
            .profiles
            .iter()
            .find(|item| item.current)
            .map(|item| verge.dns_request(&item.uid).0)
            .unwrap_or(false);
        let dns_locked = self.snap.profiles.iter().all(|item| !item.current)
            || !self.mark_text("dns-confirm").is_empty();

        let controller_hint = if !verge.enable_external_controller {
            self.say("已关闭", "Off").to_string()
        } else if verge.controller.is_empty() {
            "—".to_string()
        } else {
            verge.controller.clone()
        };
        let web_hint = format!("{}", self.web_list(cx).len());
        let iface_hint = if self.ifaces.is_empty() {
            String::new()
        } else {
            format!("{}", self.ifaces.len())
        };
        let tunnels_hint = if verge.tunnels.is_empty() {
            self.say("无", "None").to_string()
        } else {
            format!("{}", verge.tunnels.len())
        };

        let card = section_card_icon(
            cx,
            IconName::Cpu,
            accent(cx),
            self.say("Clash 设置", "Clash Settings"),
            v_flex()
                .gap(px(2.))
                .child(setting_row(
                    self.say("允许局域网连接", "Allow LAN"),
                    self.hold(
                        "allow-lan",
                        Switch::new("allow-lan")
                            .checked(verge.allow_lan)
                            .disabled(self.busy("allow-lan"))
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.request("allow-lan", Cmd::SetAllowLan(*on));
                                cx.notify();
                            })),
                    ),
                    cx,
                ))
                .child(setting_row_desc(
                    self.say("DNS 覆写", "DNS Override"),
                    self.say(
                        "按订阅独立保存，仅对当前激活订阅生效",
                        "Saved separately per profile for the active subscription.",
                    ),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("open-dns")
                                .xsmall()
                                .ghost()
                                .icon(IconName::Settings)
                                .tooltip(self.say("配置 DNS", "Configure DNS"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_mark("settings-panel", "dns");
                                    cx.notify();
                                })),
                        )
                        .child(self.hold(
                            "dns-override",
                            Switch::new("dns-override")
                                .checked(dns_on)
                                .disabled(dns_locked)
                                .on_change(cx.listener(|this, on, _, cx| {
                                    if *on {
                                        this.request(
                                            "dns-override",
                                            Cmd::SetDnsOverride {
                                                enabled: true,
                                                confirmation: String::new(),
                                            },
                                        );
                                    } else {
                                        this.marks.remove("dns-confirm");
                                        this.request(
                                            "dns-override",
                                            Cmd::SetDnsOverride {
                                                enabled: false,
                                                confirmation: String::new(),
                                            },
                                        );
                                    }
                                    cx.notify();
                                })),
                        )),
                    cx,
                ))
                .child(setting_row(
                    "IPv6",
                    self.hold(
                        "ipv6",
                        Switch::new("ipv6")
                            .checked(verge.ipv6)
                            .disabled(self.busy("ipv6"))
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.request("ipv6", Cmd::SetIpv6(*on));
                                cx.notify();
                            })),
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("统一延迟", "Unified Delay"),
                    self.hold(
                        "unified-delay",
                        Switch::new("unified-delay")
                            .checked(verge.unified_delay)
                            .disabled(self.busy("unified-delay"))
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.request(
                                    "unified-delay",
                                    Cmd::PatchClashBool {
                                        key: "unified-delay".into(),
                                        on: *on,
                                    },
                                );
                                cx.notify();
                            })),
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("日志等级", "Log Level"),
                    log_dropdown,
                    cx,
                ))
                .child(row_divider(cx))
                .child(self.link_row_icon(
                    cx,
                    "ports",
                    IconName::Plug,
                    accent(cx),
                    self.say("端口设置", "Port Config"),
                    format!(":{}", verge.mixed_port),
                ))
                .child(self.link_row_icon(
                    cx,
                    "controller",
                    IconName::Server,
                    rgb(0x0EA5E9).into(),
                    self.say("外部控制器", "External Controller"),
                    controller_hint,
                ))
                .child(self.link_row_icon(
                    cx,
                    "web",
                    IconName::Globe,
                    rgb(0x6366F1).into(),
                    self.say("网页界面", "Web UI"),
                    web_hint,
                ))
                .child(self.link_row_icon(
                    cx,
                    "core",
                    IconName::Cpu,
                    rgb(0x10B981).into(),
                    self.say("Clash 内核", "Clash Core"),
                    verge.clash_core.clone(),
                ))
                .child(self.link_row_icon(
                    cx,
                    "iface",
                    IconName::EthernetPort,
                    rgb(0xF59E0B).into(),
                    self.say("网络接口", "Network Interfaces"),
                    iface_hint,
                ))
                .child(setting_row(
                    self.say("更新地理数据", "Update Geo Data"),
                    Button::new("update-geo")
                        .loading(self.busy("geo"))
                        .small()
                        .outline()
                        .icon(IconName::RefreshCw)
                        .label(self.say("更新", "Update"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.request("geo", Cmd::UpdateGeo);
                            cx.notify();
                        })),
                    cx,
                ))
                .child(self.link_row_icon(
                    cx,
                    "tunnels",
                    IconName::Cable,
                    rgb(0xEC4899).into(),
                    self.say("流量隧道", "Tunnels"),
                    tunnels_hint,
                )),
        );

        self.highlight_wrap("clash", card, cx)
    }

    fn verge_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let lang_idx = if self.en() { 1 } else { 0 };
        let theme_idx = match verge.theme_mode.as_str() {
            "light" => 0,
            "dark" => 1,
            _ => 2,
        };
        let theme_hint = if verge.theme.primary_color.trim().is_empty() {
            self.say("默认", "Default").to_string()
        } else {
            verge.theme.primary_color.clone()
        };
        let theme_swatch_color = parse_hex_color(&verge.theme.primary_color).unwrap_or_else(|| accent(cx));
        let theme_trailing = Some(
            h_flex()
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .bg(well_bg(cx))
                .border_1()
                .border_color(line(cx))
                .items_center()
                .gap(px(6.))
                .child(div().w(px(8.)).h(px(8.)).rounded(px(999.)).bg(theme_swatch_color))
                .child(div().text_xs().text_color(muted(cx)).child(theme_hint))
                .into_any_element(),
        );
        let lite_hint = if verge.auto_lightweight {
            if self.en() {
                format!("{} min", verge.lightweight_minutes)
            } else {
                format!("{} 分钟", verge.lightweight_minutes)
            }
        } else {
            self.say("已关闭", "Off").to_string()
        };
        let hotkey_hint = if verge.hotkeys.is_empty() {
            self.say("未设置", "None").to_string()
        } else if self.en() {
            format!("{} set", verge.hotkeys.len())
        } else {
            format!("{} 项", verge.hotkeys.len())
        };
        let script_name = if verge.startup_script.trim().is_empty() {
            self.say("未设置", "Not set").to_string()
        } else {
            std::path::Path::new(&verge.startup_script)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&verge.startup_script)
                .to_string()
        };
        let has_script = !verge.startup_script.trim().is_empty();

        let card = section_card_icon(
            cx,
            IconName::SlidersHorizontal,
            rgb(0x8B5CF6).into(),
            self.say("Verge 基础设置", "Verge Basic"),
            v_flex()
                .gap(px(2.))
                .child(setting_row(
                    self.say("语言", "Language"),
                    segmented_tabs(
                        "verge-lang-tabs",
                        vec!["中文".into(), "English".into()],
                        lang_idx,
                        cx.listener(|this, idx: &usize, _, cx| {
                            let lang = if *idx == 1 { "en" } else { "zh" };
                            this.send(Cmd::SetLanguage(lang.to_string()));
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("主题模式", "Theme Mode"),
                    segmented_tabs(
                        "verge-theme-tabs",
                        vec![
                            SharedString::from(self.say("浅色", "Light").to_string()),
                            SharedString::from(self.say("深色", "Dark").to_string()),
                            SharedString::from(self.say("跟随系统", "System").to_string()),
                        ],
                        theme_idx,
                        cx.listener(|this, idx: &usize, _, cx| {
                            let mode = match *idx {
                                0 => "light",
                                1 => "dark",
                                _ => "system",
                            };
                            this.send(Cmd::SetTheme(mode.to_string()));
                            cx.notify();
                        }),
                    ),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("托盘点击事件", "Tray Click Event"),
                    self.select_text_dropdown(
                        cx,
                        "verge-tray-event-select",
                        "tray_event",
                        &verge.tray_event,
                        140.0,
                        &[
                            ("显示主窗口", "Main Window", "main_window"),
                            ("显示托盘菜单", "Tray Menu", "tray_menu"),
                            ("系统代理", "System Proxy", "system_proxy"),
                            ("虚拟网卡", "TUN Mode", "tun_mode"),
                            ("停用", "Disable", "disable"),
                        ],
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("复制环境变量", "Copy Env Type"),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("copy-env")
                                .small()
                                .outline()
                                .icon(IconName::Copy)
                                .tooltip(self.say("复制环境变量到剪贴板", "Copy proxy env to clipboard"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let text = this.clash_env_text();
                                    this.copy_text(cx, &text);
                                })),
                        )
                        .child(self.select_text_dropdown(
                            cx,
                            "verge-env-type-select",
                            "env_type",
                            &verge.env_type,
                            122.0,
                            &[
                                ("PowerShell", "PowerShell", "powershell"),
                                ("Bash", "Bash", "bash"),
                                ("CMD", "CMD", "cmd"),
                                ("Nushell", "Nushell", "nushell"),
                                ("Fish", "Fish", "fish"),
                            ],
                        )),
                    cx,
                ))
                .child(setting_row(
                    self.say("启动页", "Start Page"),
                    self.select_text_dropdown(
                        cx,
                        "verge-start-page-select",
                        "start_page",
                        &verge.start_page,
                        140.0,
                        &[
                            ("首页", "Home", "/"),
                            ("代理", "Proxies", "/proxies"),
                            ("订阅", "Profiles", "/profile"),
                            ("连接", "Connections", "/connections"),
                            ("规则", "Rules", "/rules"),
                            ("日志", "Logs", "/logs"),
                            ("测试", "Tests", "/unlock"),
                            ("设置", "Settings", "/settings"),
                        ],
                    ),
                    cx,
                ))
                .child(setting_row(
                    self.say("启动脚本", "Startup Script"),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .max_w(px(130.))
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(well_bg(cx))
                                .border_1()
                                .border_color(line(cx))
                                .text_xs()
                                .text_ellipsis()
                                .text_color(if has_script { ink(cx) } else { muted(cx) })
                                .child(script_name),
                        )
                        .child(
                            Button::new("browse-script")
                                .small()
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label(self.say("浏览", "Browse"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(path) = crate::bridge::pick_file(
                                        this.say("选择启动脚本", "Choose startup script"),
                                    ) {
                                        this.send(Cmd::PatchVergeText {
                                            key: "startup_script".into(),
                                            value: path,
                                        });
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(has_script, |row| {
                            row.child(
                                Button::new("clear-script")
                                    .small()
                                    .ghost()
                                    .icon(IconName::X)
                                    .tooltip(self.say("清除启动脚本", "Clear startup script"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.send(Cmd::PatchVergeText {
                                            key: "startup_script".into(),
                                            value: String::new(),
                                        });
                                        cx.notify();
                                    })),
                            )
                        }),
                    cx,
                ))
                .child(row_divider(cx))
                .child(self.link_row_custom(
                    cx,
                    "theme",
                    IconName::Palette,
                    rgb(0x8B5CF6).into(),
                    self.say("主题定制", "Theme Customization"),
                    theme_trailing,
                ))
                .child(self.link_row_icon(
                    cx,
                    "lite",
                    IconName::Feather,
                    rgb(0xF59E0B).into(),
                    self.say("轻量模式设置", "Lite Mode Settings"),
                    lite_hint,
                ))
                .child(self.link_row_icon(
                    cx,
                    "layout",
                    IconName::LayoutGrid,
                    accent(cx),
                    self.say("界面设置", "Layout Settings"),
                    "",
                ))
                .child(self.link_row_icon(
                    cx,
                    "misc",
                    IconName::SlidersHorizontal,
                    rgb(0x14B8A6).into(),
                    self.say("杂项设置", "Misc Settings"),
                    "",
                ))
                .child(self.link_row_icon(
                    cx,
                    "hotkey",
                    IconName::Keyboard,
                    rgb(0xEC4899).into(),
                    self.say("热键设置", "Hotkey Settings"),
                    hotkey_hint,
                )),
        );

        self.highlight_wrap("basic", card, cx)
    }

    fn text_choices(
        &self,
        cx: &Context<Self>,
        key: &str,
        current: &str,
        items: &[(&str, &str, &str, &str)],
    ) -> AnyElement {
        let key = key.to_string();
        let current = current.to_string();
        h_flex()
            .px(px(10.))
            .gap_1()
            .flex_wrap()
            .children(items.iter().map(|(id, zh, en, value)| {
                let selected = current == *value;
                let value = (*value).to_string();
                let key = key.clone();
                let label = self.say(zh, en).to_string();
                let mut button = Button::new(SharedString::from((*id).to_string()))
                    .xsmall()
                    .label(label);
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.send(Cmd::PatchVergeText {
                        key: key.clone(),
                        value: value.clone(),
                    });
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    fn number_choices(
        &self,
        cx: &Context<Self>,
        key: &str,
        current: u64,
        items: &[(&str, &str, &str, i64)],
    ) -> AnyElement {
        let key = key.to_string();
        h_flex()
            .px(px(10.))
            .gap_1()
            .flex_wrap()
            .children(items.iter().map(|(id, zh, en, value)| {
                let selected = current as i64 == *value;
                let value = *value;
                let key = key.clone();
                let label = self.say(zh, en).to_string();
                let mut button = Button::new(SharedString::from((*id).to_string()))
                    .xsmall()
                    .label(label);
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.send(Cmd::PatchVergeNumber {
                        key: key.clone(),
                        value,
                    });
                    cx.notify();
                }))
            }))
            .into_any_element()
    }

    fn backup_settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let core_version = if self.snap.verge.version.is_empty() {
            "—".to_string()
        } else {
            self.snap.verge.version.clone()
        };
        let backup_hint = if self.snap.backups.is_empty() {
            String::new()
        } else {
            format!("{}", self.snap.backups.len())
        };

        let card = section_card_icon(
            cx,
            IconName::Wrench,
            rgb(0xF59E0B).into(),
            self.say("Verge 高级设置", "Verge Advanced"),
            v_flex()
                .gap(px(2.))
                .child(self.link_row_icon(
                    cx,
                    "backup",
                    IconName::DatabaseBackup,
                    accent(cx),
                    self.say("备份与 WebDAV", "Backup & WebDAV"),
                    backup_hint,
                ))
                .child(
                    div()
                        .w_full()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.send(Cmd::ViewRuntime);
                                cx.notify();
                            }),
                        )
                        .child(setting_link_icon(
                            cx,
                            IconName::FileCode,
                            rgb(0x8B5CF6).into(),
                            self.say("查看运行时配置", "View Runtime Config"),
                            Some(hint_chip(cx, self.say("查看", "View"))),
                        )),
                )
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("打开配置目录", "Open App Folder"),
                    self.dir_button("open-app", DirKind::App, cx),
                    cx,
                ))
                .child(setting_row(
                    self.say("打开内核目录", "Open Core Folder"),
                    self.dir_button("open-core-dir", DirKind::Core, cx),
                    cx,
                ))
                .child(setting_row(
                    self.say("打开日志目录", "Open Logs Folder"),
                    self.dir_button("open-logs-set", DirKind::Logs, cx),
                    cx,
                ))
                .child(setting_row(
                    self.say("检查更新", "Check Updates"),
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("check-update")
                                .loading(self.busy("check-update"))
                                .small()
                                .outline()
                                .icon(IconName::RefreshCw)
                                .label(self.say("检查", "Check"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.request("check-update", Cmd::CheckUpdate);
                                    cx.notify();
                                })),
                        )
                        .when(!self.update_url.is_empty(), |row| {
                            let url = self.update_url.clone();
                            row.child(
                                Button::new("open-release")
                                    .small()
                                    .outline()
                                    .icon(IconName::ExternalLink)
                                    .label(self.say("发布页", "Release"))
                                    .on_click(move |_, _, _| open_url(&url)),
                            )
                        })
                        .when(!self.update_asset.is_empty(), |row| {
                            row.child(
                                Button::new("download-update")
                                    .small()
                                    .primary()
                                    .loading(self.update_busy)
                                    .icon(IconName::Download)
                                    .label(self.say("下载安装", "Download"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.send(Cmd::DownloadUpdate);
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(self.update_busy, |row| {
                            row.child(
                                Button::new("cancel-update")
                                    .small()
                                    .ghost()
                                    .label(self.say("取消下载", "Cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.send(Cmd::CancelUpdate);
                                        cx.notify();
                                    })),
                            )
                        }),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("自动进入轻量模式", "Auto Lightweight Mode"),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("lite-mode")
                                .small()
                                .outline()
                                .label(self.say("立即进入", "Enter Now"))
                                .on_click(|_, _, _| crate::tray::enter_lightweight()),
                        )
                        .child(
                            Switch::new("lite-auto")
                                .checked(self.snap.verge.auto_lightweight)
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.send(Cmd::PatchVergeBool {
                                        key: "enable_auto_light_weight_mode".into(),
                                        on: *on,
                                    });
                                    cx.notify();
                                })),
                        ),
                    cx,
                ))
                .child(setting_row(
                    self.say("关闭窗口后延迟", "Auto-Enter Delay"),
                    self.select_number_dropdown(
                        cx,
                        "verge-lite-delay-select",
                        "auto_light_weight_minutes",
                        self.snap.verge.lightweight_minutes,
                        116.0,
                        &[
                            ("5 分钟", "5 min", 5),
                            ("10 分钟", "10 min", 10),
                            ("15 分钟", "15 min", 15),
                            ("30 分钟", "30 min", 30),
                            ("60 分钟", "60 min", 60),
                        ],
                    ),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("导出诊断信息", "Export Diagnostics"),
                    Button::new("diag")
                        .small()
                        .outline()
                        .icon(IconName::Copy)
                        .label(self.say("导出", "Export"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let text = crate::bridge::diagnostic_text(
                                this.snap.service_running,
                                this.snap.core_ok,
                                &this.snap.core_message,
                            );
                            this.copy_text(cx, &text);
                        })),
                    cx,
                ))
                .child(setting_row(
                    self.say("版本信息", "Version"),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(proto_badge(format!("v{APP_VERSION} / {core_version}"), cx))
                        .child(
                            Button::new("copy-version")
                                .small()
                                .outline()
                                .icon(IconName::Copy)
                                .tooltip(self.say("复制版本号", "Copy version"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_text(cx, APP_VERSION);
                                })),
                        ),
                    cx,
                ))
                .child(row_divider(cx))
                .child(setting_row(
                    self.say("退出应用", "Quit App"),
                    Button::new("quit-app")
                        .small()
                        .danger()
                        .icon(IconName::Power)
                        .label(self.say("退出", "Quit"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.send(Cmd::Quit);
                            cx.notify();
                        })),
                    cx,
                )),
        );

        self.highlight_wrap("advanced", card, cx)
    }

    fn dir_button(&self, id: &str, kind: DirKind, cx: &Context<Self>) -> AnyElement {
        Button::new(SharedString::from(id.to_string()))
            .small()
            .outline()
            .icon(IconName::FolderOpen)
            .label(self.say("打开", "Open"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.send(Cmd::OpenDir(kind));
                cx.notify();
            }))
            .into_any_element()
    }

    fn sync_panel_inputs(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.mark_text("panel-seeded") == id {
            return;
        }
        self.clear_panel_drafts();
        let verge = self.snap.verge.clone();
        match id {
            "ports" => {
                set_input(&self.port_input, &verge.mixed_port.to_string(), window, cx);
                set_input(&self.socks_input, &verge.socks_port.to_string(), window, cx);
                set_input(&self.http_input, &verge.http_port.to_string(), window, cx);
                set_input(&self.redir_input, &verge.redir_port.to_string(), window, cx);
                set_input(&self.tproxy_input, &verge.tproxy_port.to_string(), window, cx);
            }
            "controller" => {
                set_input(&self.controller_input, &verge.controller, window, cx);
                set_input(&self.secret_input, &verge.secret, window, cx);
                self.secret_input
                    .update(cx, |state, cx| state.set_masked(true, window, cx));
                self.set_mark("secret-masked", "1");
                set_input(&self.cors_input, "", window, cx);
            }
            "backup" => {
                set_input(&self.webdav_url, &verge.webdav_url, window, cx);
                set_input(&self.webdav_user, &verge.webdav_user, window, cx);
                set_input(&self.webdav_pass, &verge.webdav_pass, window, cx);
                self.webdav_pass
                    .update(cx, |state, cx| state.set_masked(true, window, cx));
                self.set_mark("webdav-pass-masked", "1");
            }
            "misc" => {
                set_input(&self.latency_input, &verge.latency_url, window, cx);
                set_input(&self.bypass_input, &verge.bypass, window, cx);
                set_input(&self.host_input, &verge.proxy_host, window, cx);
            }
            "web" => {
                self.set_mark("web-edit", "");
                set_input(&self.web_input, "", window, cx);
            }
            "tunnels" => {
                set_input(&self.tunnel_addr, "", window, cx);
                set_input(&self.tunnel_target, "", window, cx);
                set_input(&self.tunnel_proxy, "", window, cx);
            }
            _ => {}
        }
        self.set_mark("panel-seeded", id);
    }

    fn settings_panel_modal(
        &mut self,
        window: &mut Window,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.sync_panel_inputs(id, window, cx);
        let (title, icon, color): (&str, IconName, Hsla) = match id {
            "ports" => (self.say("端口设置", "Port Config"), IconName::Plug, accent(cx)),
            "dns" => (self.say("DNS 配置", "DNS Settings"), IconName::Globe, info_color()),
            "controller" => (
                self.say("外部控制器与 CORS", "External Controller & CORS"),
                IconName::Terminal,
                rgb(0x8B5CF6).into(),
            ),
            "web" => (self.say("网页界面", "Web UI"), IconName::ExternalLink, info_color()),
            "core" => (self.say("Clash 内核", "Clash Core"), IconName::Cpu, accent(cx)),
            "iface" => (
                self.say("网络接口", "Network Interfaces"),
                IconName::Network,
                success_color(),
            ),
            "geo" => (self.say("地理数据", "Geo Data"), IconName::Globe, success_color()),
            "tunnels" => (
                self.say("流量隧道", "Tunnels"),
                IconName::Cable,
                rgb(0x06B6D4).into(),
            ),
            "theme" => (
                self.say("主题定制", "Theme Customization"),
                IconName::Palette,
                rgb(0xEC4899).into(),
            ),
            "layout" => (
                self.say("界面设置", "Layout Settings"),
                IconName::LayoutGrid,
                rgb(0x8B5CF6).into(),
            ),
            "misc" => (
                self.say("杂项设置", "Misc Settings"),
                IconName::SlidersHorizontal,
                warning_color(),
            ),
            "hotkey" => (
                self.say("热键设置", "Hotkey Settings"),
                IconName::Keyboard,
                rgb(0x6366F1).into(),
            ),
            "backup" => (
                self.say("备份与 WebDAV", "Backup & WebDAV"),
                IconName::DatabaseBackup,
                warning_color(),
            ),
            "lite" => (
                self.say("轻量模式设置", "Lite Mode Settings"),
                IconName::Feather,
                success_color(),
            ),
            _ => ("", IconName::Settings, accent(cx)),
        };

        let inner: AnyElement = match id {
            "ports" => self.ports_panel(cx),
            "controller" => {
                if !self.marked("secret-masked") {
                    self.secret_input
                        .update(cx, |state, cx| state.set_masked(true, window, cx));
                    self.set_mark("secret-masked", "1");
                }
                self.controller_panel(cx)
            }
            "iface" => self.iface_panel(cx),
            "web" => self.web_panel(cx),
            "dns" => self.dns_panel(window, cx),
            "core" => self.core_panel(cx),
            "geo" => v_flex()
                .gap_3()
                .child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(well_bg(cx))
                        .border_1()
                        .border_color(line(cx))
                        .text_sm()
                        .text_color(muted(cx))
                        .whitespace_normal()
                        .child(self.say(
                            "向内核请求更新 GeoIP 与 GeoSite 地理数据库文件。",
                            "Ask the core to download and reload GeoIP & GeoSite databases.",
                        )),
                )
                .child(
                    h_flex().justify_end().child(
                        Button::new("reload-geo")
                            .loading(self.busy("geo"))
                            .small()
                            .primary()
                            .icon(IconName::RefreshCw)
                            .label(self.say("更新地理数据", "Update Geo Data"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request("geo", Cmd::UpdateGeo);
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element(),
            "tunnels" => self.tunnels_panel(cx),
            "theme" => self.theme_panel(window, cx),
            "layout" => self.layout_panel(cx),
            "misc" => self.misc_panel(cx),
            "hotkey" => self.hotkey_panel(cx),
            "backup" => {
                if !self.marked("webdav-pass-masked") {
                    self.webdav_pass
                        .update(cx, |state, cx| state.set_masked(true, window, cx));
                    self.set_mark("webdav-pass-masked", "1");
                }
                self.backup_panel(cx)
            }
            "lite" => self.lite_panel(cx),
            _ => div().into_any_element(),
        };

        let has_explicit_action = matches!(
            id,
            "ports"
                | "dns"
                | "controller"
                | "web"
                | "tunnels"
                | "theme"
                | "misc"
                | "hotkey"
                | "backup"
                | "core"
                | "geo"
        );
        let mut close_btn = Button::new("close-panel").small().label(if has_explicit_action {
            self.say("关闭", "Close")
        } else {
            self.say("完成", "Done")
        });
        close_btn = if has_explicit_action {
            close_btn.ghost()
        } else {
            close_btn.primary()
        };
        let footer = Some(
            close_btn
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_settings_panel();
                    cx.notify();
                }))
                .into_any_element(),
        );

        let on_close = cx.listener(|this, _: &(), _, cx| {
            this.close_settings_panel();
            cx.notify();
        });

        modal_shell(
            "settings-sub",
            560.0,
            440.0,
            title,
            Some((icon, color)),
            move |window, cx| on_close(&(), window, cx),
            inner,
            footer,
            cx,
        )
    }

    fn layout_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("导航与显示", "Navigation & Display"),
                v_flex()
                    .gap_1()
                    .child(setting_row(
                        self.say("收起侧边导航栏", "Collapse Navigation Bar"),
                        Switch::new("collapse-nav")
                            .checked(verge.collapse_navbar)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::SetCollapse(*on));
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("流量图", "Traffic Graph"),
                        Switch::new("traffic-graph")
                            .checked(verge.traffic_graph)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::SetTrafficGraph(*on));
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("内存占用", "Memory Usage"),
                        Switch::new("mem-usage")
                            .checked(verge.enable_memory)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_memory_usage".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("代理组图标", "Proxy Group Icons"),
                        Switch::new("group-icon")
                            .checked(verge.enable_group_icon)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_group_icon".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("失焦暂停流量动画", "Pause Traffic Graph When Blurred"),
                        Switch::new("pause-graph")
                            .checked(verge.pause_traffic_on_blur)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "pause_render_traffic_stats_on_blur".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("悬停字母导航", "Hover Letter Navigator"),
                        Switch::new("hover-nav")
                            .checked(verge.hover_navigator)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_hover_jump_navigator".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("悬浮跳转导航延迟 (ms)", "Navigator Delay (ms)")))
                    .child(self.number_choices(
                        cx,
                        "hover_jump_navigator_delay",
                        verge.hover_navigator_delay,
                        &[
                            ("delay-150", "150 ms", "150 ms", 150),
                            ("delay-280", "280 ms", "280 ms", 280),
                            ("delay-500", "500 ms", "500 ms", 500),
                        ],
                    ))
                    .child(field_label(cx, self.say("菜单图标风格", "Menu Icon Style")))
                    .child(self.text_choices(
                        cx,
                        "menu_icon",
                        &verge.menu_icon,
                        &[
                            ("icon-mono", "单色", "Monochrome", "monochrome"),
                            ("icon-color", "彩色", "Colorful", "colorful"),
                            ("icon-off", "关闭", "Hidden", "disable"),
                        ],
                    ))
                    .child(field_label(cx, self.say("通知位置", "Toast Position")))
                    .child(self.text_choices(
                        cx,
                        "notice_position",
                        &verge.notice_position,
                        &[
                            ("notice-tr", "右上", "Top Right", "top-right"),
                            ("notice-br", "右下", "Bottom Right", "bottom-right"),
                            ("notice-tl", "左上", "Top Left", "top-left"),
                            ("notice-bl", "左下", "Bottom Left", "bottom-left"),
                        ],
                    ))
                    .child(field_label(cx, self.say("代理组工具位置", "Proxy Group Tools Position")))
                    .child(self.text_choices(
                        cx,
                        "proxy_group_tools_position",
                        if verge.proxy_tools_left { "left" } else { "right" },
                        &[
                            ("tools-right", "右侧", "Right", "right"),
                            ("tools-left", "左侧", "Left", "left"),
                        ],
                    )),
            ))
            .child(panel_group(
                cx,
                self.say("托盘与菜单", "Tray & Menu"),
                v_flex()
                    .gap_1()
                    .child(setting_row(
                        self.say("托盘网速", "Tray Speed"),
                        Switch::new("tray-speed")
                            .checked(verge.enable_tray_speed)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_tray_speed".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("托盘图标", "Tray Icon"),
                        Switch::new("tray-icon")
                            .checked(verge.enable_tray_icon)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_tray_icon".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("托盘代理组显示", "Tray Proxy Groups Display")))
                    .child(self.text_choices(
                        cx,
                        "tray_proxy_groups_display_mode",
                        &verge.tray_groups_mode,
                        &[
                            ("tray-g-default", "子菜单", "Submenu", "default"),
                            ("tray-g-inline", "一级菜单", "Inline", "inline"),
                            ("tray-g-off", "关闭", "Hidden", "disable"),
                        ],
                    ))
                    .child(setting_row(
                        self.say("出站模式显示在一级菜单", "Show Outbound Modes Inline"),
                        Switch::new("tray-inline-mode")
                            .checked(verge.tray_inline_outbound)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "tray_inline_outbound_modes".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(self.tray_icon_button(
                        cx,
                        "common",
                        "常规托盘图标",
                        "Normal Tray Icon",
                        verge.common_tray_icon,
                    ))
                    .child(self.tray_icon_button(
                        cx,
                        "sysproxy",
                        "系统代理托盘图标",
                        "System Proxy Tray Icon",
                        verge.sysproxy_tray_icon,
                    ))
                    .child(self.tray_icon_button(
                        cx,
                        "tun",
                        "TUN 模式托盘图标",
                        "TUN Mode Tray Icon",
                        verge.tun_tray_icon,
                    )),
            ))
            .into_any_element()
    }

    fn misc_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("通用与日志", "General & Logging"),
                v_flex()
                    .gap_1()
                    .child(setting_row(
                        self.say("自动检查更新", "Auto Check Updates"),
                        Switch::new("auto-update")
                            .checked(verge.auto_check_update)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::SetAutoCheckUpdate(*on));
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("切换节点时关闭连接", "Close Connections on Switch"),
                        Switch::new("auto-close")
                            .checked(verge.auto_close_connection)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "auto_close_connection".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("内置扩展脚本", "Builtin Enhancement"),
                        Switch::new("builtin-enhanced")
                            .checked(verge.enable_builtin_enhanced)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_builtin_enhanced".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("应用日志等级", "App Log Level")))
                    .child(self.text_choices(
                        cx,
                        "app_log_level",
                        &verge.app_log_level,
                        &[
                            ("log-silent", "silent", "silent", "silent"),
                            ("log-error", "error", "error", "error"),
                            ("log-warn", "warn", "warn", "warn"),
                            ("log-info", "info", "info", "info"),
                            ("log-debug", "debug", "debug", "debug"),
                            ("log-trace", "trace", "trace", "trace"),
                        ],
                    ))
                    .child(field_label(cx, self.say("日志大小上限", "Log Size Limit")))
                    .child(self.number_choices(
                        cx,
                        "app_log_max_size",
                        verge.app_log_max_size,
                        &[
                            ("log-64", "64 KiB", "64 KiB", 64),
                            ("log-128", "128 KiB", "128 KiB", 128),
                            ("log-256", "256 KiB", "256 KiB", 256),
                            ("log-512", "512 KiB", "512 KiB", 512),
                        ],
                    ))
                    .child(field_label(cx, self.say("日志文件数量", "Log File Count")))
                    .child(self.number_choices(
                        cx,
                        "app_log_max_count",
                        verge.app_log_max_count,
                        &[
                            ("logn-4", "4", "4", 4),
                            ("logn-8", "8", "8", 8),
                            ("logn-16", "16", "16", 16),
                        ],
                    ))
                    .child(field_label(cx, self.say("自动清理日志", "Auto Log Cleanup")))
                    .child(self.number_choices(
                        cx,
                        "auto_log_clean",
                        verge.auto_log_clean as u64,
                        &[
                            ("clean-0", "不清理", "Never", 0),
                            ("clean-1", "1 天", "1 Day", 1),
                            ("clean-7", "7 天", "7 Days", 2),
                            ("clean-30", "30 天", "30 Days", 3),
                            ("clean-90", "90 天", "90 Days", 4),
                        ],
                    )),
            ))
            .child(panel_group(
                cx,
                self.say("代理与延迟测试", "Proxy & Latency Test"),
                v_flex()
                    .gap_2()
                    .child(field_label(cx, self.say("代理列数", "Proxy Layout Columns")))
                    .child(self.number_choices(
                        cx,
                        "proxy_layout_column",
                        if verge.proxy_layout_column == 0 {
                            6
                        } else {
                            verge.proxy_layout_column as u64
                        },
                        &[
                            ("col-auto", "自动", "Auto", 6),
                            ("col-1", "1", "1", 1),
                            ("col-2", "2", "2", 2),
                            ("col-3", "3", "3", 3),
                            ("col-4", "4", "4", 4),
                            ("col-5", "5", "5", 5),
                        ],
                    ))
                    .child(setting_row(
                        self.say("自动检测当前节点延迟", "Auto Delay Detection"),
                        Switch::new("auto-delay")
                            .checked(verge.enable_auto_delay)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_auto_delay_detection".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(self.number_choices(
                        cx,
                        "auto_delay_detection_interval_minutes",
                        verge.auto_delay_minutes,
                        &[
                            ("delay-m-5", "5 分钟", "5 min", 5),
                            ("delay-m-10", "10 分钟", "10 min", 10),
                            ("delay-m-30", "30 分钟", "30 min", 30),
                        ],
                    ))
                    .child(field_label(cx, self.say("延迟测试超时", "Latency Timeout")))
                    .child(self.number_choices(
                        cx,
                        "default_latency_timeout",
                        verge.latency_timeout,
                        &[
                            ("lat-3", "3 秒", "3s", 3000),
                            ("lat-5", "5 秒", "5s", 5000),
                            ("lat-10", "10 秒", "10s", 10000),
                        ],
                    ))
                    .child(field_label(cx, self.say("延迟测试链接", "Default Latency Test URL")))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.latency_input).small()))
                            .child(
                                Button::new("save-latency")
                                    .loading(self.busy("latency-url"))
                                    .small()
                                    .primary()
                                    .label(self.say("保存", "Save"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let url = this.latency_input.read(cx).value().trim().to_string();
                                        if !url.is_empty() && !is_http_url(&url) {
                                            this.toast(
                                                false,
                                                this.say(
                                                    "请输入以 http:// 或 https:// 开头的有效网址",
                                                    "Enter a valid http:// or https:// URL",
                                                ),
                                            );
                                        } else {
                                            this.request("latency-url", Cmd::SetLatencyUrl(url));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            ))
            .child(panel_group(
                cx,
                self.say("系统代理与守卫", "System Proxy & Guard"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("代理守卫", "Proxy Guard"),
                        Switch::new("proxy-guard")
                            .checked(verge.enable_proxy_guard)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_proxy_guard".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("守卫间隔", "Guard Interval")))
                    .child(self.number_choices(
                        cx,
                        "proxy_guard_duration",
                        verge.proxy_guard_duration,
                        &[
                            ("guard-30", "30 秒", "30s", 30),
                            ("guard-60", "60 秒", "60s", 60),
                            ("guard-300", "5 分钟", "5 min", 300),
                        ],
                    ))
                    .child(setting_row(
                        self.say("始终使用默认绕过", "Always Use Default Bypass"),
                        Switch::new("default-bypass")
                            .checked(verge.use_default_bypass)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "use_default_bypass".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("验证代理绕过格式", "Validate Bypass Format"),
                        Switch::new("bypass-check")
                            .checked(verge.enable_bypass_check)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_bypass_check".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("PAC 模式", "PAC Mode"),
                        Switch::new("pac-mode")
                            .checked(verge.proxy_auto_config)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "proxy_auto_config".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("系统代理绕过", "Proxy Bypass")))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.bypass_input).small()))
                            .child(
                                Button::new("save-bypass")
                                    .loading(self.busy("bypass"))
                                    .small()
                                    .primary()
                                    .label(self.say("保存", "Save"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request(
                                            "bypass",
                                            Cmd::SetBypass(
                                                this.bypass_input.read(cx).value().to_string(),
                                            ),
                                        );
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(field_label(cx, self.say("代理主机", "Proxy Host")))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.host_input).small()))
                            .child(
                                Button::new("save-host")
                                    .small()
                                    .primary()
                                    .label(self.say("保存", "Save"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.send(Cmd::PatchVergeText {
                                            key: "proxy_host".into(),
                                            value: this.host_input.read(cx).value().to_string(),
                                        });
                                        cx.notify();
                                    })),
                            ),
                    ),
            ))
            .into_any_element()
    }

    fn backup_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("自动备份", "Auto Backup"),
                v_flex()
                    .gap_1()
                    .child(setting_row(
                        self.say("定时备份", "Scheduled Backup"),
                        Switch::new("auto-backup")
                            .checked(verge.auto_backup)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_auto_backup_schedule".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("变更时备份", "Backup on Change"),
                        Switch::new("backup-change")
                            .checked(verge.auto_backup_on_change)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "auto_backup_on_change".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("备份间隔", "Backup Interval")))
                    .child(self.number_choices(
                        cx,
                        "auto_backup_interval_hours",
                        verge.auto_backup_hours,
                        &[
                            ("bak-12", "12 小时", "12 Hours", 12),
                            ("bak-24", "24 小时", "24 Hours", 24),
                            ("bak-72", "72 小时", "72 Hours", 72),
                        ],
                    )),
            ))
            .child(panel_group(
                cx,
                self.say("WebDAV 配置", "WebDAV Configuration"),
                v_flex()
                    .px(px(10.))
                    .gap_2()
                    .child(Input::new(&self.webdav_url).small())
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.webdav_user).small()))
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.webdav_pass).small().mask_toggle()),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .child(
                                Button::new("save-webdav")
                                    .loading(self.busy("webdav"))
                                    .small()
                                    .primary()
                                    .label(self.say("保存 WebDAV", "Save WebDAV"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let url = this.webdav_url.read(cx).value().trim().to_string();
                                        if !url.is_empty() && !is_http_url(&url) {
                                            this.toast(
                                                false,
                                                this.say(
                                                    "请输入以 http:// 或 https:// 开头的有效网址",
                                                    "Enter a valid http:// or https:// URL",
                                                ),
                                            );
                                            cx.notify();
                                            return;
                                        }
                                        this.request(
                                            "webdav",
                                            Cmd::SaveWebdav {
                                                url,
                                                user: this.webdav_user.read(cx).value().to_string(),
                                                pass: this.webdav_pass.read(cx).value().to_string(),
                                            },
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("webdav-upload")
                                    .loading(self.busy("webdav-upload"))
                                    .small()
                                    .ghost()
                                    .icon(IconName::CloudUpload)
                                    .label(self.say("上传", "Upload"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request("webdav-upload", Cmd::UploadWebdav);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("webdav-list")
                                    .loading(self.busy("webdav-list"))
                                    .small()
                                    .ghost()
                                    .icon(IconName::RefreshCw)
                                    .label(self.say("刷新列表", "Refresh"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request("webdav-list", Cmd::ListWebdav);
                                        cx.notify();
                                    })),
                            ),
                    ),
            ))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("create-backup")
                            .loading(self.busy("backup"))
                            .primary()
                            .small()
                            .icon(IconName::DatabaseBackup)
                            .label(self.say("创建本地备份", "Create Local Backup"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request("backup", Cmd::CreateBackup);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("import-backup")
                            .loading(self.busy("backup-import"))
                            .small()
                            .ghost()
                            .icon(IconName::Download)
                            .label(self.say("导入备份", "Import Backup"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(path) = crate::bridge::pick_file(
                                    this.say("导入备份", "Import backup"),
                                ) {
                                    this.request("backup-import", Cmd::ImportBackup(path));
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(panel_group(
                cx,
                self.say("WebDAV 备份记录", "WebDAV Backups"),
                if self.webdav_files.is_empty() {
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("还没有 WebDAV 备份", "No WebDAV backups"))
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(self.webdav_files.clone().into_iter().map(|name| {
                            let restore = name.clone();
                            let delete = name.clone();
                            h_flex()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .hover(|s| s.bg(hover_bg(cx)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_xs()
                                        .text_color(ink(cx))
                                        .text_ellipsis()
                                        .child(name),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "webdav-restore-{restore}"
                                            )))
                                            .loading(self.busy(&format!("webdav:{restore}")))
                                            .xsmall()
                                            .ghost()
                                            .label(self.say("恢复", "Restore"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_mark("settings-confirm", "webdav-restore");
                                                this.set_mark(
                                                    "settings-confirm-target",
                                                    restore.clone(),
                                                );
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "webdav-del-{delete}"
                                            )))
                                            .loading(self.busy(&format!("webdav-del:{delete}")))
                                            .xsmall()
                                            .danger()
                                            .icon(IconName::Trash)
                                            .tooltip(self.say("删除", "Delete"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_mark("settings-confirm", "webdav-delete");
                                                this.set_mark(
                                                    "settings-confirm-target",
                                                    delete.clone(),
                                                );
                                                cx.notify();
                                            })),
                                        ),
                                )
                        }))
                        .into_any_element()
                },
            ))
            .child(panel_group(
                cx,
                self.say("本地备份记录", "Local Backups"),
                if self.snap.backups.is_empty() {
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("还没有本地备份", "No local backups"))
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(self.snap.backups.clone().into_iter().map(|name| {
                            let restore = name.clone();
                            let delete = name.clone();
                            h_flex()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .hover(|s| s.bg(hover_bg(cx)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_xs()
                                        .text_color(ink(cx))
                                        .text_ellipsis()
                                        .child(name),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .when(restore.to_ascii_lowercase().ends_with(".zip"), |row| {
                                            let export_name = restore.clone();
                                            let job = format!("backup-export:{export_name}");
                                            row.child(
                                                Button::new(SharedString::from(job.clone()))
                                                    .loading(self.busy(&job))
                                                    .xsmall()
                                                    .ghost()
                                                    .label(self.say("导出", "Export"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(dest) = crate::bridge::pick_save(
                                                            this.say("导出备份", "Export backup"),
                                                            &export_name,
                                                        ) {
                                                            this.request(
                                                                format!(
                                                                    "backup-export:{export_name}"
                                                                ),
                                                                Cmd::ExportBackup {
                                                                    name: export_name.clone(),
                                                                    dest,
                                                                },
                                                            );
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "restore-{restore}"
                                            )))
                                            .loading(self.busy(&format!("backup:{restore}")))
                                            .xsmall()
                                            .ghost()
                                            .label(self.say("恢复", "Restore"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_mark("settings-confirm", "backup-restore");
                                                this.set_mark(
                                                    "settings-confirm-target",
                                                    restore.clone(),
                                                );
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "backup-del-{delete}"
                                            )))
                                            .loading(self.busy(&format!("backup-del:{delete}")))
                                            .xsmall()
                                            .danger()
                                            .icon(IconName::Trash)
                                            .tooltip(self.say("删除", "Delete"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_mark("settings-confirm", "backup-delete");
                                                this.set_mark(
                                                    "settings-confirm-target",
                                                    delete.clone(),
                                                );
                                                cx.notify();
                                            })),
                                        ),
                                )
                        }))
                        .into_any_element()
                },
            ))
            .into_any_element()
    }

    fn lite_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("轻量模式", "Lightweight Mode"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("立即进入轻量模式", "Enter Lightweight Mode Now"),
                        Button::new("lite-enter-now")
                            .xsmall()
                            .primary()
                            .icon(IconName::Feather)
                            .label(self.say("启用", "Enable"))
                            .on_click(|_, _, _| crate::tray::enter_lightweight()),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("自动进入轻量模式", "Auto Lightweight Mode"),
                        Switch::new("lite-auto-switch")
                            .checked(verge.auto_lightweight)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_auto_light_weight_mode".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .when(verge.auto_lightweight, |this| {
                        this.child(field_label(
                            cx,
                            self.say("自动进入轻量模式延迟", "Auto Enter Delay"),
                        ))
                        .child(self.number_choices(
                            cx,
                            "auto_light_weight_minutes",
                            verge.lightweight_minutes,
                            &LITE_DELAY_CHOICES,
                        ))
                        .child(
                            div()
                                .mx(px(10.))
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(info_color().opacity(0.08))
                                .border_1()
                                .border_color(info_color().opacity(0.24))
                                .text_xs()
                                .text_color(muted(cx))
                                .whitespace_normal()
                                .child(if self.en() {
                                    format!(
                                        "Lite mode will activate {} minutes after the window closes.",
                                        verge.lightweight_minutes
                                    )
                                } else {
                                    format!(
                                        "关闭窗口后，轻量模式将在 {} 分钟后自动激活。",
                                        verge.lightweight_minutes
                                    )
                                }),
                        )
                    }),
            ))
            .into_any_element()
    }

    fn ports_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let active_conflict = self.active_port_conflict();
        v_flex()
            .w_full()
            .gap_3()
            .when_some(active_conflict, |col, msg| {
                col.child(
                    h_flex()
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .gap_2()
                        .items_center()
                        .rounded(px(8.))
                        .bg(warning_color().opacity(0.13))
                        .border_1()
                        .border_color(warning_color().opacity(0.32))
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .xsmall()
                                .text_color(warning_color()),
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
            .child(panel_group(
                cx,
                format!("{} (:{})", self.say("混合代理端口", "Mixed Port"), verge.mixed_port),
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .child(self.port_row("mixed", &self.port_input.clone(), cx)),
            ))
            .child(panel_group(
                cx,
                self.say("独立协议端口", "Protocol Ports"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("SOCKS 代理端口", "SOCKS Port"),
                        self.hold(
                            "socks",
                            Switch::new("socks-on")
                                .checked(verge.socks_enabled)
                                .disabled(self.busy("socks"))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    let raw = this.socks_input.read(cx).value().to_string();
                                    let port = match read_port(&raw) {
                                        Some(port) => port,
                                        None if *on => {
                                            this.toast(
                                                false,
                                                this.say(
                                                    "请输入有效端口 (1–65535)",
                                                    "Enter a valid port (1–65535)",
                                                ),
                                            );
                                            cx.notify();
                                            return;
                                        }
                                        None => this.snap.verge.socks_port,
                                    };
                                    if *on {
                                        if let Some(err) = this.port_conflict_message("socks", port) {
                                            this.toast(false, err);
                                            cx.notify();
                                            return;
                                        }
                                    }
                                    this.request("socks", Cmd::SetSocks { port, enabled: *on });
                                    cx.notify();
                                })),
                        ),
                        cx,
                    ))
                    .child(
                        div()
                            .px(px(10.))
                            .child(self.port_row("socks", &self.socks_input.clone(), cx)),
                    )
                    .child(row_divider(cx))
                    .child(setting_row(
                        self.say("HTTP(S) 代理端口", "HTTP(S) Port"),
                        self.hold(
                            "http",
                            Switch::new("http-on")
                                .checked(verge.http_enabled)
                                .disabled(self.busy("http"))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    let raw = this.http_input.read(cx).value().to_string();
                                    let port = match read_port(&raw) {
                                        Some(port) => port,
                                        None if *on => {
                                            this.toast(
                                                false,
                                                this.say(
                                                    "请输入有效端口 (1–65535)",
                                                    "Enter a valid port (1–65535)",
                                                ),
                                            );
                                            cx.notify();
                                            return;
                                        }
                                        None => this.snap.verge.http_port,
                                    };
                                    if *on {
                                        if let Some(err) = this.port_conflict_message("http", port) {
                                            this.toast(false, err);
                                            cx.notify();
                                            return;
                                        }
                                    }
                                    this.request("http", Cmd::SetHttp { port, enabled: *on });
                                    cx.notify();
                                })),
                        ),
                        cx,
                    ))
                    .child(
                        div()
                            .px(px(10.))
                            .child(self.port_row("http", &self.http_input.clone(), cx)),
                    )
                    .when(cfg!(not(windows)), |this| {
                        this.child(row_divider(cx))
                            .child(setting_row(
                                self.say("Redir 透明代理端口", "Redir Port"),
                                self.hold(
                                    "redir",
                                    Switch::new("redir-on")
                                        .checked(verge.redir_enabled)
                                        .disabled(self.busy("redir"))
                                        .on_change(cx.listener(|this, on, _, cx| {
                                            let raw = this.redir_input.read(cx).value().to_string();
                                            let port = match read_port(&raw) {
                                                Some(port) => port,
                                                None if *on => {
                                                    this.toast(
                                                        false,
                                                        this.say(
                                                            "请输入有效端口 (1–65535)",
                                                            "Enter a valid port (1–65535)",
                                                        ),
                                                    );
                                                    cx.notify();
                                                    return;
                                                }
                                                None => this.snap.verge.redir_port,
                                            };
                                            if *on {
                                                if let Some(err) =
                                                    this.port_conflict_message("redir", port)
                                                {
                                                    this.toast(false, err);
                                                    cx.notify();
                                                    return;
                                                }
                                            }
                                            this.request(
                                                "redir",
                                                Cmd::SetRedir { port, enabled: *on },
                                            );
                                            cx.notify();
                                        })),
                                ),
                                cx,
                            ))
                            .child(
                                div()
                                    .px(px(10.))
                                    .child(self.port_row("redir", &self.redir_input.clone(), cx)),
                            )
                    })
                    .when(cfg!(target_os = "linux"), |this| {
                        this.child(row_divider(cx))
                            .child(setting_row(
                                self.say("Tproxy 透明代理端口", "Tproxy Port"),
                                self.hold(
                                    "tproxy",
                                    Switch::new("tproxy-on")
                                        .checked(verge.tproxy_enabled)
                                        .disabled(self.busy("tproxy"))
                                        .on_change(cx.listener(|this, on, _, cx| {
                                            let raw =
                                                this.tproxy_input.read(cx).value().to_string();
                                            let port = match read_port(&raw) {
                                                Some(port) => port,
                                                None if *on => {
                                                    this.toast(
                                                        false,
                                                        this.say(
                                                            "请输入有效端口 (1–65535)",
                                                            "Enter a valid port (1–65535)",
                                                        ),
                                                    );
                                                    cx.notify();
                                                    return;
                                                }
                                                None => this.snap.verge.tproxy_port,
                                            };
                                            if *on {
                                                if let Some(err) =
                                                    this.port_conflict_message("tproxy", port)
                                                {
                                                    this.toast(false, err);
                                                    cx.notify();
                                                    return;
                                                }
                                            }
                                            this.request(
                                                "tproxy",
                                                Cmd::SetTproxy { port, enabled: *on },
                                            );
                                            cx.notify();
                                        })),
                                ),
                                cx,
                            ))
                            .child(
                                div()
                                    .px(px(10.))
                                    .child(self.port_row("tproxy", &self.tproxy_input.clone(), cx)),
                            )
                    }),
            ))
            .into_any_element()
    }

    fn port_conflict_message(&self, kind: &str, port: u16) -> Option<String> {
        let verge = &self.snap.verge;
        let mut peers: Vec<(&str, &str, u16, bool)> = vec![
            ("mixed", "Mixed", verge.mixed_port, true),
            ("socks", "SOCKS", verge.socks_port, verge.socks_enabled),
            ("http", "HTTP(S)", verge.http_port, verge.http_enabled),
        ];
        if cfg!(not(windows)) {
            peers.push(("redir", "Redir", verge.redir_port, verge.redir_enabled));
        }
        if cfg!(target_os = "linux") {
            peers.push(("tproxy", "Tproxy", verge.tproxy_port, verge.tproxy_enabled));
        }
        if verge.enable_external_controller {
            if let Some(ctrl_port) = listen_port(&verge.controller) {
                peers.push(("controller", "Controller", ctrl_port, true));
            }
        }
        for (peer_kind, label, peer_port, peer_enabled) in peers {
            if peer_kind != kind && peer_enabled && peer_port == port {
                return Some(if self.en() {
                    format!("Port {port} conflicts with {label} port")
                } else {
                    format!("端口 {port} 与 {label} 端口冲突")
                });
            }
        }
        None
    }

    fn active_port_conflict(&self) -> Option<String> {
        let verge = &self.snap.verge;
        let mut active: Vec<(&str, u16)> = vec![("Mixed", verge.mixed_port)];
        if verge.socks_enabled {
            active.push(("SOCKS", verge.socks_port));
        }
        if verge.http_enabled {
            active.push(("HTTP(S)", verge.http_port));
        }
        if cfg!(not(windows)) && verge.redir_enabled {
            active.push(("Redir", verge.redir_port));
        }
        if cfg!(target_os = "linux") && verge.tproxy_enabled {
            active.push(("Tproxy", verge.tproxy_port));
        }
        if verge.enable_external_controller {
            if let Some(ctrl_port) = listen_port(&verge.controller) {
                active.push(("Controller", ctrl_port));
            }
        }
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                if active[i].1 == active[j].1 {
                    let (a, p) = active[i];
                    let b = active[j].0;
                    return Some(if self.en() {
                        format!("Port conflict: {a} and {b} both use port {p}")
                    } else {
                        format!("端口冲突：{a} 与 {b} 均使用了端口 {p}")
                    });
                }
            }
        }
        None
    }

    fn web_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let saved = self.snap.verge.web_ui_set;
        let list = if saved {
            self.snap.verge.web_ui_list.clone()
        } else {
            default_web_uis()
        };
        let editing = self.mark_text("web-edit");
        let controller = self.snap.verge.controller.clone();
        let secret = self.snap.verge.secret.clone();

        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(well_bg(cx))
                    .border_1()
                    .border_color(line(cx))
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say(
                        "支持占位符：%host、%port、%secret",
                        "Supported placeholders: %host, %port, %secret",
                    )),
            )
            .child(panel_group(
                cx,
                self.say("仪表盘列表", "Dashboards"),
                if list.is_empty() {
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("还没有网页界面", "No dashboards configured"))
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(list.iter().enumerate().map(|(index, item)| {
                            let url = item.clone();
                            let controller = controller.clone();
                            let secret = secret.clone();
                            let index_edit = index.to_string();
                            h_flex()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .hover(|s| s.bg(hover_bg(cx)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_xs()
                                        .text_color(ink(cx))
                                        .text_ellipsis()
                                        .child(item.clone()),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .flex_shrink_0()
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "web-open-{index}"
                                            )))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::ExternalLink)
                                            .tooltip(self.say("打开", "Open"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                match expand_web_ui(
                                                    &url,
                                                    &controller,
                                                    &secret,
                                                    this.en(),
                                                ) {
                                                    Ok(opened) => open_url(&opened),
                                                    Err(error) => this.toast(false, error),
                                                }
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "web-edit-{index}"
                                            )))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Pencil)
                                            .tooltip(self.say("编辑", "Edit"))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let current = this.web_list(cx);
                                                if let Some(value) = current.get(index) {
                                                    set_input(&this.web_input, value, window, cx);
                                                    this.set_mark("web-edit", index_edit.clone());
                                                }
                                                cx.notify();
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "web-del-{index}"
                                            )))
                                            .xsmall()
                                            .danger()
                                            .icon(IconName::Trash)
                                            .tooltip(self.say("删除", "Delete"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let mut lines = this.web_list(cx);
                                                if index < lines.len() {
                                                    lines.remove(index);
                                                }
                                                this.set_mark("web-edit", "");
                                                this.send(Cmd::PatchVergeLines {
                                                    key: "web_ui_list".into(),
                                                    lines,
                                                });
                                                cx.notify();
                                            })),
                                        ),
                                )
                        }))
                        .into_any_element()
                },
            ))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.web_input).small()))
                    .child(
                        Button::new("web-add")
                            .small()
                            .primary()
                            .icon(if editing.is_empty() {
                                IconName::Plus
                            } else {
                                IconName::Check
                            })
                            .label(if editing.is_empty() {
                                self.say("添加", "Add")
                            } else {
                                self.say("保存", "Save")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                let url = this.web_input.read(cx).value().trim().to_string();
                                if url.is_empty() {
                                    this.toast(
                                        false,
                                        this.say("请输入网页界面地址", "Enter a dashboard address"),
                                    );
                                } else if !is_http_url(&url) {
                                    this.toast(
                                        false,
                                        this.say(
                                            "请输入以 http:// 或 https:// 开头的有效网址",
                                            "Enter a valid http:// or https:// URL",
                                        ),
                                    );
                                } else {
                                    let mut lines = this.web_list(cx);
                                    let edit = this.mark_text("web-edit");
                                    if let Ok(index) = edit.parse::<usize>() {
                                        if index < lines.len() {
                                            lines[index] = url;
                                        } else {
                                            lines.push(url);
                                        }
                                    } else if !lines.contains(&url) {
                                        lines.push(url);
                                    }
                                    this.set_mark("web-edit", "");
                                    set_input(&this.web_input, "", window, cx);
                                    this.send(Cmd::PatchVergeLines {
                                        key: "web_ui_list".into(),
                                        lines,
                                    });
                                }
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn web_list(&self, _cx: &App) -> Vec<String> {
        if self.snap.verge.web_ui_set {
            self.snap.verge.web_ui_list.clone()
        } else {
            default_web_uis()
        }
    }

    fn hotkey_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let funcs = [
            ("clash_mode_rule", "规则模式", "Rule Mode"),
            ("clash_mode_global", "全局模式", "Global Mode"),
            ("clash_mode_direct", "直连模式", "Direct Mode"),
            ("open_or_close_dashboard", "打开/关闭面板", "Toggle Dashboard"),
            ("toggle_system_proxy", "系统代理", "System Proxy"),
            ("toggle_tun_mode", "TUN 模式", "TUN Mode"),
            ("entry_lightweight_mode", "轻量模式", "Lite Mode"),
            ("reactivate_profiles", "重新激活订阅", "Reactivate Profiles"),
        ];
        let current = if self.mark_text("hotkey-func").is_empty() {
            "toggle_system_proxy".to_string()
        } else {
            self.mark_text("hotkey-func")
        };

        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("快捷键录制", "Shortcut Recorder"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("启用全局热键", "Enable Global Hotkeys"),
                        Switch::new("global-hotkey")
                            .checked(verge.enable_global_hotkey)
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.send(Cmd::PatchVergeBool {
                                    key: "enable_global_hotkey".into(),
                                    on: *on,
                                });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("绑定功能", "Action")))
                    .child(h_flex().px(px(10.)).gap_1().flex_wrap().children(
                        funcs.into_iter().map(|(id, zh, en)| {
                            let selected = crate::hotkey::canonical_hotkey(&current)
                                == crate::hotkey::canonical_hotkey(id);
                            let id = id.to_string();
                            let mut button = Button::new(SharedString::from(format!("hk-fn-{id}")))
                                .xsmall()
                                .label(self.say(zh, en));
                            button = if selected { button.primary() } else { button.ghost() };
                            button.on_click(cx.listener(move |this, _, _, cx| {
                                this.set_mark("hotkey-func", id.clone());
                                cx.notify();
                            }))
                        }),
                    ))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .pt(px(4.))
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().child(self.hotkey_capture(cx)))
                            .child(
                                Button::new("hk-add")
                                    .small()
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(self.say("绑定", "Bind"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let marked = this.mark_text("hotkey-func");
                                        let func = crate::hotkey::canonical_hotkey(
                                            if marked.is_empty() {
                                                "toggle_system_proxy"
                                            } else {
                                                &marked
                                            },
                                        )
                                        .unwrap_or("toggle_system_proxy")
                                        .to_string();
                                        let keys = this.hotkey_keys.clone();
                                        if keys.is_empty() {
                                            this.toast(
                                                false,
                                                this.say("请按下快捷键", "Press a shortcut first"),
                                            );
                                        } else {
                                            this.bind_hotkey(&func, &keys);
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            ))
            .child(panel_group(
                cx,
                self.say("已绑定热键", "Active Shortcuts"),
                if verge.hotkeys.is_empty() {
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("还没有配置热键", "No hotkeys configured"))
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(verge.hotkeys.iter().enumerate().map(|(index, item)| {
                            let raw = item.clone();
                            let (func, key) = raw
                                .split_once(',')
                                .map(|(func, key)| (func.to_string(), key.to_string()))
                                .unwrap_or((raw.clone(), String::new()));
                            let label = self.hotkey_label(&func).to_string();
                            let parts: Vec<String> = key
                                .split('+')
                                .map(str::trim)
                                .filter(|part| !part.is_empty())
                                .map(str::to_string)
                                .collect();
                            h_flex()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .hover(|s| s.bg(hover_bg(cx)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .text_xs()
                                        .font_medium()
                                        .text_color(ink(cx))
                                        .text_ellipsis()
                                        .child(label),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(4.))
                                        .items_center()
                                        .children(parts.into_iter().map(|part| kbd_pill(part, cx))),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("hk-del-{index}")))
                                        .xsmall()
                                        .danger()
                                        .icon(IconName::Trash)
                                        .tooltip(self.say("删除", "Delete"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let lines: Vec<String> = this
                                                .snap
                                                .verge
                                                .hotkeys
                                                .iter()
                                                .filter(|item| *item != &raw)
                                                .cloned()
                                                .collect();
                                            this.send(Cmd::PatchVergeLines {
                                                key: "hotkeys".into(),
                                                lines,
                                            });
                                            cx.notify();
                                        })),
                                )
                        }))
                        .into_any_element()
                },
            ))
            .into_any_element()
    }

    fn tunnels_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.snap.verge.tunnels.clone();
        let current = {
            let net = self.mark_text("tunnel-net");
            if net.is_empty() { "tcp".to_string() } else { net }
        };
        let net_idx = match current.as_str() {
            "udp" => 1,
            "tcp+udp" => 2,
            _ => 0,
        };

        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("新增流量隧道", "Add Tunnel"),
                v_flex()
                    .px(px(10.))
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted(cx))
                                    .child(self.say("协议", "Protocol")),
                            )
                            .child(segmented_tabs(
                                "tunnel-net-tabs",
                                vec!["TCP".into(), "UDP".into(), "TCP+UDP".into()],
                                net_idx,
                                cx.listener(|this, idx: &usize, _, cx| {
                                    let net = match *idx {
                                        1 => "udp",
                                        2 => "tcp+udp",
                                        _ => "tcp",
                                    };
                                    this.set_mark("tunnel-net", net);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(Input::new(&self.tunnel_addr).small())
                    .child(Input::new(&self.tunnel_target).small())
                    .child(Input::new(&self.tunnel_proxy).small())
                    .child(
                        h_flex().justify_end().child(
                            Button::new("tunnel-add")
                                .loading(self.busy("tunnels"))
                                .small()
                                .primary()
                                .icon(IconName::Plus)
                                .label(self.say("添加隧道", "Add Tunnel"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let address = this.tunnel_addr.read(cx).value().trim().to_string();
                                    let target =
                                        this.tunnel_target.read(cx).value().trim().to_string();
                                    if address.is_empty() || target.is_empty() {
                                        this.toast(
                                            false,
                                            this.say(
                                                "请填写本地地址和目标地址",
                                                "Enter both local and target addresses",
                                            ),
                                        );
                                    } else if !is_valid_host_port(&address) {
                                        this.toast(
                                            false,
                                            this.say(
                                                "本地地址格式无效，请使用 主机:端口 (1–65535)",
                                                "Invalid local address; use host:port (1–65535)",
                                            ),
                                        );
                                    } else if !is_valid_host_port(&target) {
                                        this.toast(
                                            false,
                                            this.say(
                                                "目标地址格式无效，请使用 主机:端口 (1–65535)",
                                                "Invalid target address; use host:port (1–65535)",
                                            ),
                                        );
                                    } else {
                                        let mut rows = this.snap.verge.tunnels.clone();
                                        let network = {
                                            let net = this.mark_text("tunnel-net");
                                            if net.is_empty() { "tcp".to_string() } else { net }
                                        };
                                        rows.push(TunnelRow {
                                            network,
                                            address,
                                            target,
                                            proxy: this
                                                .tunnel_proxy
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .to_string(),
                                        });
                                        set_input(&this.tunnel_addr, "", window, cx);
                                        set_input(&this.tunnel_target, "", window, cx);
                                        set_input(&this.tunnel_proxy, "", window, cx);
                                        this.request("tunnels", Cmd::SaveTunnels(rows));
                                    }
                                    cx.notify();
                                })),
                        ),
                    ),
            ))
            .child(panel_group(
                cx,
                self.say("已有隧道", "Configured Tunnels"),
                if rows.is_empty() {
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("还没有流量隧道", "No tunnels configured"))
                        .into_any_element()
                } else {
                    v_flex()
                        .gap_1()
                        .children(rows.iter().enumerate().map(|(index, row)| {
                            h_flex()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .hover(|s| s.bg(hover_bg(cx)))
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .items_center()
                                        .gap_2()
                                        .child(proto_badge(row.network.to_uppercase(), cx))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .text_xs()
                                                .text_color(ink(cx))
                                                .text_ellipsis()
                                                .child(format!("{} → {}", row.address, row.target)),
                                        )
                                        .when(!row.proxy.is_empty(), |r| {
                                            r.child(proto_badge(row.proxy.clone(), cx))
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("tunnel-del-{index}")))
                                        .loading(self.busy("tunnels"))
                                        .xsmall()
                                        .danger()
                                        .icon(IconName::Trash)
                                        .tooltip(self.say("删除", "Delete"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let mut rows = this.snap.verge.tunnels.clone();
                                            if index < rows.len() {
                                                rows.remove(index);
                                            }
                                            this.request("tunnels", Cmd::SaveTunnels(rows));
                                            cx.notify();
                                        })),
                                )
                        }))
                        .into_any_element()
                },
            ))
            .into_any_element()
    }

    fn dns_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_dns_form(window, cx);
        let flags = [
            ("enable", "启用 DNS", "Enable DNS"),
            ("ipv6", "IPv6", "IPv6"),
            ("prefer-h3", "优先使用 HTTP/3", "Prefer HTTP/3"),
            ("respect-rules", "遵循路由规则", "Respect Rules"),
            ("use-hosts", "使用 Hosts", "Use Hosts"),
            ("use-system-hosts", "使用系统 Hosts", "Use System Hosts"),
            (
                "direct-nameserver-follow-policy",
                "直连域名服务器遵循策略",
                "Direct Nameserver Follows Policy",
            ),
            ("geoip", "GeoIP 过滤", "GeoIP Filter"),
        ];
        let texts = [
            ("listen", "DNS 监听地址", "Listen"),
            ("fake-ip-range", "Fake IP 范围", "Fake IP Range"),
            ("fake-ip-range6", "Fake IP 范围 (IPv6)", "Fake IP Range (IPv6)"),
            ("default-nameserver", "默认域名服务器", "Default Nameserver"),
            ("nameserver", "域名服务器", "Nameserver"),
            ("fallback", "回退服务器", "Fallback"),
            ("proxy-server-nameserver", "代理节点 DNS", "Proxy Server Nameserver"),
            ("direct-nameserver", "直连域名服务器", "Direct Nameserver"),
            ("fake-ip-filter", "Fake IP 过滤", "Fake IP Filter"),
            ("nameserver-policy", "域名服务器策略", "Nameserver Policy"),
            ("geoip-code", "GeoIP 国家代码", "GeoIP Code"),
            ("ipcidr", "回退 IP CIDR", "Fallback IP CIDR"),
            ("domain", "回退域名", "Fallback Domains"),
            ("hosts", "Hosts", "Hosts"),
        ];
        let enhanced_idx = if self.dns_enhanced == "redir-host" { 1 } else { 0 };
        let filter_idx = if self.dns_filter_mode == "whitelist" { 1 } else { 0 };

        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("基础开关与模式", "Core Options"),
                v_flex()
                    .gap_1()
                    .children(flags.into_iter().map(|(key, zh, en)| self.dns_switch(cx, key, zh, en)))
                    .child(setting_row(
                        self.say("增强模式", "Enhanced Mode"),
                        segmented_tabs(
                            "dns-enhanced-tabs",
                            vec!["Fake IP".into(), "Redir Host".into()],
                            enhanced_idx,
                            cx.listener(|this, idx: &usize, _, cx| {
                                this.dns_enhanced = if *idx == 1 {
                                    "redir-host".into()
                                } else {
                                    "fake-ip".into()
                                };
                                cx.notify();
                            }),
                        ),
                        cx,
                    ))
                    .child(setting_row(
                        self.say("Fake IP 过滤模式", "Fake IP Filter Mode"),
                        segmented_tabs(
                            "dns-filter-tabs",
                            vec![
                                SharedString::from(self.say("黑名单", "Blacklist").to_string()),
                                SharedString::from(self.say("白名单", "Whitelist").to_string()),
                            ],
                            filter_idx,
                            cx.listener(|this, idx: &usize, _, cx| {
                                this.dns_filter_mode = if *idx == 1 {
                                    "whitelist".into()
                                } else {
                                    "blacklist".into()
                                };
                                cx.notify();
                            }),
                        ),
                        cx,
                    )),
            ))
            .child(panel_group(
                cx,
                self.say("服务器与策略", "Servers & Policies"),
                v_flex()
                    .px(px(10.))
                    .gap_2()
                    .children(texts.into_iter().map(|(key, zh, en)| self.dns_text_row(cx, key, zh, en))),
            ))
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(warning_color().opacity(0.08))
                    .border_1()
                    .border_color(warning_color().opacity(0.24))
                    .text_xs()
                    .text_color(muted(cx))
                    .whitespace_normal()
                    .child(self.say(
                        "如果你不清楚这里的设置请不要修改，并保持 DNS 覆写关闭。",
                        "Leave DNS override off unless you are familiar with these settings.",
                    )),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("reset-dns")
                            .small()
                            .ghost()
                            .icon(IconName::RotateCcw)
                            .label(self.say("重置为默认值", "Reset to Default"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.marks.remove("dns-ready");
                                this.set_mark("dns-reset", "1");
                                this.dns_inputs.clear();
                                this.dns_flags.clear();
                                let default_doc = crate::store::default_dns_document();
                                this.seed_dns_form(&default_doc, window, cx);
                                this.toast(
                                    true,
                                    this.say(
                                        "已填入默认 DNS，请保存后生效",
                                        "Default DNS filled in. Save to apply it.",
                                    ),
                                );
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-dns")
                            .loading(self.busy("dns"))
                            .small()
                            .primary()
                            .label(self.say("保存 DNS", "Save DNS"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                match this.dns_document(cx) {
                                    Ok(body) => {
                                        // Update local snapshot optimistically so reopening or saving
                                        // again before Event::Snap arrives never snaps back to stale YAML.
                                        this.marks.remove("dns-reset");
                                        this.snap.verge.dns_text = body.clone();
                                        this.request("dns", Cmd::SaveDns(body));
                                    }
                                    Err(text) => this.toast(false, text),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn ensure_dns_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("dns-ready") {
            return;
        }
        let raw = self.snap.verge.dns_text.clone();
        self.seed_dns_form(&raw, window, cx);
    }

    fn seed_dns_form(&mut self, raw: &str, window: &mut Window, cx: &mut Context<Self>) {
        let parsed = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(raw)
            .unwrap_or(serde_yaml_ng::Value::Null);
        let hosts_doc = parsed
            .get("hosts")
            .cloned()
            .unwrap_or(serde_yaml_ng::Value::Null);
        let dns = parsed.get("dns").cloned().unwrap_or(parsed);
        self.dns_enhanced = dns_text(&dns, "enhanced-mode", "fake-ip");
        self.dns_filter_mode = dns_text(&dns, "fake-ip-filter-mode", "blacklist");
        self.dns_flags.clear();
        for key in [
            "enable",
            "ipv6",
            "prefer-h3",
            "respect-rules",
            "use-hosts",
            "use-system-hosts",
            "direct-nameserver-follow-policy",
        ] {
            self.dns_flags
                .insert(key.to_string(), dns_bool(&dns, key, key == "enable"));
        }
        let filter = dns
            .get("fallback-filter")
            .cloned()
            .unwrap_or(serde_yaml_ng::Value::Null);
        self.dns_flags
            .insert("geoip".into(), dns_bool(&filter, "geoip", true));
        let values = [
            ("listen", dns_text(&dns, "listen", ":53")),
            ("fake-ip-range", dns_text(&dns, "fake-ip-range", "198.18.0.1/16")),
            (
                "fake-ip-range6",
                dns_text(&dns, "fake-ip-range6", "fdfe:dcba:9876::1/64"),
            ),
            ("default-nameserver", dns_list(&dns, "default-nameserver")),
            ("nameserver", dns_list(&dns, "nameserver")),
            ("fallback", dns_list(&dns, "fallback")),
            (
                "proxy-server-nameserver",
                dns_list(&dns, "proxy-server-nameserver"),
            ),
            ("direct-nameserver", dns_list(&dns, "direct-nameserver")),
            ("fake-ip-filter", dns_list(&dns, "fake-ip-filter")),
            ("nameserver-policy", dns_policy(&dns)),
            ("geoip-code", dns_text(&filter, "geoip-code", "CN")),
            ("ipcidr", dns_list(&filter, "ipcidr")),
            ("domain", dns_list(&filter, "domain")),
            ("hosts", dns_hosts(&hosts_doc)),
        ];
        self.dns_inputs.clear();
        for (key, value) in values {
            let input = cx.new(|cx| {
                let mut state = InputState::new(window, cx);
                state.set_value(value, window, cx);
                state
            });
            self.dns_inputs.insert(key.to_string(), input);
        }
        self.set_mark("dns-ready", "1");
    }

    fn dns_switch(&self, cx: &Context<Self>, key: &str, zh: &str, en: &str) -> AnyElement {
        let on = self.dns_flags.get(key).copied().unwrap_or(false);
        let key_owned = key.to_string();
        setting_row(
            self.say(zh, en),
            Switch::new(SharedString::from(format!("dns-{key}")))
                .checked(on)
                .on_change(cx.listener(move |this, checked, _, cx| {
                    this.dns_flags.insert(key_owned.clone(), *checked);
                    cx.notify();
                })),
            cx,
        )
    }

    fn dns_text_row(&self, cx: &Context<Self>, key: &str, zh: &str, en: &str) -> AnyElement {
        let label = self.say(zh, en).to_string();
        match self.dns_inputs.get(key).cloned() {
            Some(input) => v_flex()
                .gap(px(3.))
                .child(div().text_xs().text_color(muted(cx)).child(label))
                .child(Input::new(&input).small())
                .into_any_element(),
            None => div().into_any_element(),
        }
    }

    fn dns_document(&self, cx: &App) -> Result<String, String> {
        let read = |key: &str| {
            self.dns_inputs
                .get(key)
                .map(|input| input.read(cx).value().to_string())
                .unwrap_or_default()
        };
        let listen = read("listen");
        if !listen.trim().is_empty() && !is_valid_listen_addr(&listen) {
            return Err(self
                .say(
                    "DNS 监听地址无效，请使用 :53 或 主机:端口 (1–65535)",
                    "Invalid DNS listen address; use :53 or host:port (1–65535)",
                )
                .to_string());
        }
        let fake_ip_range = read("fake-ip-range");
        if !fake_ip_range.trim().is_empty() && !is_valid_ipv4_cidr(&fake_ip_range) {
            return Err(self
                .say(
                    "Fake IP 范围必须是有效的 IPv4 CIDR（如 198.18.0.1/16）",
                    "Fake IP range must be a valid IPv4 CIDR (e.g. 198.18.0.1/16)",
                )
                .to_string());
        }
        let fake_ip_range6 = read("fake-ip-range6");
        if !fake_ip_range6.trim().is_empty() && !is_valid_ipv6_cidr(&fake_ip_range6) {
            return Err(self
                .say(
                    "Fake IP (IPv6) 范围必须是有效的 IPv6 CIDR（如 fdfe:dcba:9876::1/64）",
                    "Fake IP (IPv6) range must be a valid IPv6 CIDR (e.g. fdfe:dcba:9876::1/64)",
                )
                .to_string());
        }
        let policy_raw = read("nameserver-policy");
        let parsed_policy = parse_policy_mapping(&policy_raw, self.en())?;
        let hosts_raw = read("hosts");
        let parsed_hosts = parse_hosts_mapping(&hosts_raw, self.en())?;

        // Merge edited keys into the existing YAML document so unmodeled Mihomo DNS keys survive.
        let base_text = if self.marked("dns-reset") {
            crate::store::default_dns_document()
        } else {
            self.snap.verge.dns_text.clone()
        };
        let parsed_base = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&base_text)
            .ok()
            .and_then(|value| value.as_mapping().cloned())
            .unwrap_or_default();
        let (mut root, mut dns) =
            if let Some(existing_dns) = parsed_base.get(serde_yaml_ng::Value::String("dns".into())) {
                let dns_map = existing_dns.as_mapping().cloned().unwrap_or_default();
                (parsed_base, dns_map)
            } else {
                // Legacy flat DNS document without a top-level `dns:` wrapper.
                let mut root = serde_yaml_ng::Mapping::new();
                if let Some(existing_hosts) =
                    parsed_base.get(serde_yaml_ng::Value::String("hosts".into()))
                {
                    root.insert(
                        serde_yaml_ng::Value::String("hosts".into()),
                        existing_hosts.clone(),
                    );
                }
                let mut dns_map = parsed_base;
                dns_map.remove(serde_yaml_ng::Value::String("hosts".into()));
                (root, dns_map)
            };

        let flag = |key: &str| self.dns_flags.get(key).copied().unwrap_or(false);
        dns.insert(
            serde_yaml_ng::Value::String("enable".into()),
            serde_yaml_ng::Value::Bool(flag("enable")),
        );
        dns.insert(
            serde_yaml_ng::Value::String("enhanced-mode".into()),
            serde_yaml_ng::Value::String(self.dns_enhanced.clone()),
        );
        dns.insert(
            serde_yaml_ng::Value::String("fake-ip-filter-mode".into()),
            serde_yaml_ng::Value::String(self.dns_filter_mode.clone()),
        );
        for key in [
            "ipv6",
            "prefer-h3",
            "respect-rules",
            "use-hosts",
            "use-system-hosts",
            "direct-nameserver-follow-policy",
        ] {
            dns.insert(
                serde_yaml_ng::Value::String(key.into()),
                serde_yaml_ng::Value::Bool(flag(key)),
            );
        }
        put_text(&mut dns, "listen", &listen);
        put_text(&mut dns, "fake-ip-range", &fake_ip_range);
        put_text(&mut dns, "fake-ip-range6", &fake_ip_range6);
        for key in [
            "default-nameserver",
            "nameserver",
            "fallback",
            "proxy-server-nameserver",
            "direct-nameserver",
            "fake-ip-filter",
        ] {
            put_list(&mut dns, key, &read(key));
        }
        if parsed_policy.is_empty() {
            dns.remove(serde_yaml_ng::Value::String("nameserver-policy".into()));
        } else {
            dns.insert(
                serde_yaml_ng::Value::String("nameserver-policy".into()),
                serde_yaml_ng::Value::Mapping(parsed_policy),
            );
        }

        let mut filter = dns
            .get(serde_yaml_ng::Value::String("fallback-filter".into()))
            .and_then(serde_yaml_ng::Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        filter.insert(
            serde_yaml_ng::Value::String("geoip".into()),
            serde_yaml_ng::Value::Bool(flag("geoip")),
        );
        put_text(&mut filter, "geoip-code", &read("geoip-code"));
        put_list(&mut filter, "ipcidr", &read("ipcidr"));
        put_list(&mut filter, "domain", &read("domain"));
        dns.insert(
            serde_yaml_ng::Value::String("fallback-filter".into()),
            serde_yaml_ng::Value::Mapping(filter),
        );

        root.insert(
            serde_yaml_ng::Value::String("dns".into()),
            serde_yaml_ng::Value::Mapping(dns),
        );
        if parsed_hosts.is_empty() {
            root.remove(serde_yaml_ng::Value::String("hosts".into()));
        } else {
            root.insert(
                serde_yaml_ng::Value::String("hosts".into()),
                serde_yaml_ng::Value::Mapping(parsed_hosts),
            );
        }
        serde_yaml_ng::to_string(&serde_yaml_ng::Value::Mapping(root))
            .map_err(|_| self.say("DNS 配置无法保存", "Could not save DNS").to_string())
    }

    fn hotkey_capture(&self, cx: &Context<Self>) -> AnyElement {
        let recording = self.marked("hotkey-rec");
        let keys = self.hotkey_keys.clone();
        let placeholder = if recording {
            self.say("正在录制，请按下组合键...", "Recording — press shortcut...")
        } else {
            self.say("点击此处并按下快捷键", "Click here, then press shortcut")
        }
        .to_string();

        h_flex()
            .min_h(px(36.))
            .w_full()
            .px(px(10.))
            .py(px(5.))
            .gap_2()
            .rounded(px(8.))
            .cursor_pointer()
            .bg(if recording {
                accent(cx).opacity(0.08)
            } else {
                card_bg(cx)
            })
            .border_1()
            .when(recording, |el| el.border_2().border_color(accent(cx)))
            .when(!recording, |el| el.border_color(line_strong(cx)))
            .items_center()
            .track_focus(&self.hotkey_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.hotkey_keys.clear();
                    this.set_mark("hotkey-rec", "1");
                    this.hotkey_focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if !this.marked("hotkey-rec") {
                    return;
                }
                if event.keystroke.key.eq_ignore_ascii_case("escape")
                    || event.keystroke.key.eq_ignore_ascii_case("esc")
                {
                    this.hotkey_keys.clear();
                    this.set_mark("hotkey-rec", "0");
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                let combo_keys = hotkey_combo(&event.keystroke);
                this.hotkey_keys = combo_keys.clone();
                if combo_keys.iter().any(|key| !is_hotkey_modifier(key)) {
                    this.set_mark("hotkey-rec", "0");
                    let marked = this.mark_text("hotkey-func");
                    let func = crate::hotkey::canonical_hotkey(if marked.is_empty() {
                        "toggle_system_proxy"
                    } else {
                        &marked
                    })
                    .unwrap_or("toggle_system_proxy")
                    .to_string();
                    this.bind_hotkey(&func, &combo_keys);
                }
                cx.notify();
            }))
            .when(recording, |row| {
                row.child(motion::pulsing_dot("hk-rec-dot", danger_color(), true))
            })
            .child(if keys.is_empty() {
                div()
                    .text_xs()
                    .text_color(if recording { accent(cx) } else { muted(cx) })
                    .child(placeholder)
                    .into_any_element()
            } else {
                h_flex()
                    .gap(px(4.))
                    .items_center()
                    .flex_wrap()
                    .children(keys.into_iter().map(|key| kbd_pill(key, cx)))
                    .into_any_element()
            })
            .into_any_element()
    }

    fn bind_hotkey(&mut self, func: &str, keys: &[String]) {
        if !is_valid_hotkey_combo(keys) {
            self.hotkey_keys.clear();
            self.set_mark("hotkey-rec", "0");
            self.toast(
                false,
                self.say(
                    if cfg!(target_os = "macos") {
                        "快捷键需包含修饰键 (Ctrl/Alt/Shift/Cmd) 或使用 F1–F24"
                    } else {
                        "快捷键需包含修饰键 (Ctrl/Alt/Shift/Win) 或使用 F1–F24"
                    },
                    if cfg!(target_os = "macos") {
                        "Shortcut must include a modifier (Ctrl/Alt/Shift/Cmd) or be F1–F24"
                    } else {
                        "Shortcut must include a modifier (Ctrl/Alt/Shift/Win) or be F1–F24"
                    },
                ),
            );
            return;
        }
        let combo = keys.join("+");
        let target_norm = normalize_hotkey_combo(&combo);
        let duplicate = self.snap.verge.hotkeys.iter().find_map(|item| {
            let (other_fn, other_key) = item.split_once(',')?;
            let other_canon =
                crate::hotkey::canonical_hotkey(other_fn.trim()).unwrap_or(other_fn.trim());
            if other_canon != func && normalize_hotkey_combo(other_key) == target_norm {
                Some(other_canon.to_string())
            } else {
                None
            }
        });
        if let Some(conflict) = duplicate {
            let conflict_label = self.hotkey_label(&conflict).to_string();
            let msg = if self.en() {
                format!("Shortcut {combo} is already bound to \"{conflict_label}\"")
            } else {
                format!("快捷键 {combo} 已被“{conflict_label}”占用")
            };
            self.hotkey_keys.clear();
            self.set_mark("hotkey-rec", "0");
            self.toast(false, msg);
            return;
        }
        let mut lines: Vec<String> = self
            .snap
            .verge
            .hotkeys
            .iter()
            .filter(|item| {
                item.split(',')
                    .next()
                    .and_then(|f| crate::hotkey::canonical_hotkey(f.trim()))
                    != Some(func)
            })
            .cloned()
            .collect();
        lines.push(format!("{func},{combo}"));
        self.hotkey_keys.clear();
        self.set_mark("hotkey-rec", "0");
        self.send(Cmd::PatchVergeLines {
            key: "hotkeys".into(),
            lines,
        });
    }

    fn port_row(
        &self,
        kind: &str,
        input: &Entity<InputState>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let shown = input.clone();
        let random_input = input.clone();
        let save_input = input.clone();
        let kind_owned = kind.to_string();
        h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&shown).small()))
            .child(
                Button::new(SharedString::from(format!("rand-{kind}")))
                    .small()
                    .ghost()
                    .icon(IconName::Shuffle)
                    .label(self.say("随机", "Random"))
                    .on_click(cx.listener(move |_, _, window, cx| {
                        set_input(&random_input, &random_port().to_string(), window, cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("save-{kind}")))
                    .loading(self.busy(&format!("port-{kind}")))
                    .small()
                    .primary()
                    .label(self.say("保存", "Save"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let text = save_input.read(cx).value().to_string();
                        match read_port(&text) {
                            Some(port) => {
                                if let Some(err) = this.port_conflict_message(&kind_owned, port) {
                                    this.toast(false, err);
                                    cx.notify();
                                    return;
                                }
                                match kind_owned.as_str() {
                                    "socks" => this.request(
                                        format!("port-{kind_owned}"),
                                        Cmd::SetSocks {
                                            port,
                                            enabled: this.snap.verge.socks_enabled,
                                        },
                                    ),
                                    "http" => this.request(
                                        format!("port-{kind_owned}"),
                                        Cmd::SetHttp {
                                            port,
                                            enabled: this.snap.verge.http_enabled,
                                        },
                                    ),
                                    "redir" => this.request(
                                        format!("port-{kind_owned}"),
                                        Cmd::SetRedir {
                                            port,
                                            enabled: this.snap.verge.redir_enabled,
                                        },
                                    ),
                                    "tproxy" => this.request(
                                        format!("port-{kind_owned}"),
                                        Cmd::SetTproxy {
                                            port,
                                            enabled: this.snap.verge.tproxy_enabled,
                                        },
                                    ),
                                    _ => this.request(
                                        format!("port-{kind_owned}"),
                                        Cmd::SetMixedPort(port),
                                    ),
                                }
                            }
                            None => this.toast(
                                false,
                                this.say("请输入有效端口 (1–65535)", "Enter a valid port (1–65535)"),
                            ),
                        }
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn controller_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        let origins = verge.cors_origins.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("外部控制器", "External Controller"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("启用外部控制器", "Enable External Controller"),
                        Switch::new("ext-controller")
                            .checked(self.controller_enabled())
                            .on_change(cx.listener(|this, on, _, cx| {
                                this.set_mark("controller-ready", "1");
                                this.set_mark("controller-on", if *on { "1" } else { "0" });
                                cx.notify();
                            })),
                        cx,
                    ))
                    .child(field_label(cx, self.say("监听地址", "Controller Address")))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.controller_input).small()))
                            .child(
                                Button::new("copy-controller")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .label(self.say("复制", "Copy"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let text =
                                            this.controller_input.read(cx).value().to_string();
                                        this.copy_text(cx, &text);
                                    })),
                            ),
                    )
                    .child(field_label(cx, self.say("API 访问密钥", "API Secret")))
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.secret_input).small().mask_toggle()),
                            )
                            .child(
                                Button::new("copy-secret")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .label(self.say("复制", "Copy"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let text = this.secret_input.read(cx).value().to_string();
                                        this.copy_text(cx, &text);
                                    })),
                            ),
                    )
                    .child(
                        h_flex().px(px(10.)).pt(px(4.)).justify_end().child(
                            Button::new("save-controller")
                                .loading(self.busy("controller"))
                                .small()
                                .primary()
                                .label(self.say("保存控制器", "Save Controller"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let address =
                                        this.controller_input.read(cx).value().trim().to_string();
                                    let secret =
                                        this.secret_input.read(cx).value().trim().to_string();
                                    let enabled = this.controller_enabled();
                                    if (enabled && address.is_empty())
                                        || (!address.is_empty() && !is_valid_listen_addr(&address))
                                    {
                                        this.toast(
                                            false,
                                            this.say(
                                                "控制器地址格式无效，请使用 主机:端口 或 :端口 (1–65535)",
                                                "Invalid controller address; use host:port or :port (1–65535)",
                                            ),
                                        );
                                        cx.notify();
                                        return;
                                    }
                                    if enabled {
                                        if let Some(port) = listen_port(&address) {
                                            if let Some(err) =
                                                this.port_conflict_message("controller", port)
                                            {
                                                this.toast(false, err);
                                                cx.notify();
                                                return;
                                            }
                                        }
                                    }
                                    this.request(
                                        "controller",
                                        Cmd::SetController {
                                            address,
                                            secret,
                                            enabled,
                                        },
                                    );
                                    cx.notify();
                                })),
                        ),
                    ),
            ))
            .child(panel_group(
                cx,
                self.say("跨域访问 (CORS)", "External Controller CORS"),
                v_flex()
                    .gap_2()
                    .child(setting_row(
                        self.say("允许专用网络访问", "Allow Private Network"),
                        self.hold(
                            "cors",
                            Switch::new("cors-private")
                                .checked(self.cors_private())
                                .disabled(self.busy("cors"))
                                .on_change(cx.listener(|this, on, _, cx| {
                                    this.set_mark("cors-ready", "1");
                                    this.set_mark("cors-private", if *on { "1" } else { "0" });
                                    this.request(
                                        "cors",
                                        Cmd::SaveCors {
                                            private_network: *on,
                                            origins: this.snap.verge.cors_origins.clone(),
                                        },
                                    );
                                    cx.notify();
                                })),
                        ),
                        cx,
                    ))
                    .child(field_label(cx, self.say("允许的来源", "Allowed Origins")))
                    .child(if origins.is_empty() {
                        div()
                            .px(px(10.))
                            .text_xs()
                            .text_color(muted(cx))
                            .child(self.say("还没有配置允许来源", "No allowed origins"))
                            .into_any_element()
                    } else {
                        v_flex()
                            .gap_1()
                            .children(origins.iter().enumerate().map(|(index, origin)| {
                                let origin = origin.clone();
                                h_flex()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .hover(|s| s.bg(hover_bg(cx)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .text_xs()
                                            .text_color(ink(cx))
                                            .text_ellipsis()
                                            .child(origin.clone()),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("cors-del-{index}")))
                                            .xsmall()
                                            .danger()
                                            .icon(IconName::Trash)
                                            .tooltip(self.say("删除", "Delete"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let origins: Vec<String> = this
                                                    .snap
                                                    .verge
                                                    .cors_origins
                                                    .iter()
                                                    .filter(|item| *item != &origin)
                                                    .cloned()
                                                    .collect();
                                                this.request(
                                                    "cors",
                                                    Cmd::SaveCors {
                                                        private_network: this.cors_private(),
                                                        origins,
                                                    },
                                                );
                                                cx.notify();
                                            })),
                                    )
                            }))
                            .into_any_element()
                    })
                    .child(
                        h_flex()
                            .px(px(10.))
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.cors_input).small()))
                            .child(
                                Button::new("cors-add")
                                    .small()
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(self.say("添加", "Add"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let origin =
                                            this.cors_input.read(cx).value().trim().to_string();
                                        if origin.is_empty()
                                            || !(origin.starts_with("http://")
                                                || origin.starts_with("https://")
                                                || origin == "*")
                                        {
                                            this.toast(
                                                false,
                                                this.say("请输入有效的网址或 *", "Enter a valid URL or *"),
                                            );
                                        } else {
                                            let mut origins = this.snap.verge.cors_origins.clone();
                                            if !origins.iter().any(|item| item == &origin) {
                                                origins.push(origin);
                                            }
                                            set_input(&this.cors_input, "", window, cx);
                                            this.request(
                                                "cors",
                                                Cmd::SaveCors {
                                                    private_network: this.cors_private(),
                                                    origins,
                                                },
                                            );
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            ))
            .into_any_element()
    }

    fn controller_enabled(&self) -> bool {
        if self.marked("controller-ready") {
            self.marked("controller-on")
        } else {
            self.snap.verge.enable_external_controller
        }
    }

    fn cors_private(&self) -> bool {
        if self.marked("cors-ready") {
            self.marked("cors-private")
        } else {
            self.snap.verge.cors_private
        }
    }

    fn theme_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_theme_form(window, cx);
        let color_fields = [
            ("primary_color", "主要颜色", "Primary Color"),
            ("secondary_color", "次要颜色", "Secondary Color"),
            ("primary_text", "文本主要颜色", "Primary Text"),
            ("secondary_text", "文本次要颜色", "Secondary Text"),
            ("info_color", "信息颜色", "Info Color"),
            ("warning_color", "警告颜色", "Warning Color"),
            ("error_color", "错误颜色", "Error Color"),
            ("success_color", "成功颜色", "Success Color"),
        ];

        let mut color_rows = v_flex().px(px(10.)).gap_2();
        for (key, zh, en) in color_fields {
            let Some(input) = self.theme_inputs.get(key).cloned() else {
                continue;
            };
            let current_val = input.read(cx).value().to_string();
            let swatch_color = parse_hex_color(&current_val);
            color_rows = color_rows.child(
                v_flex()
                    .gap(px(3.))
                    .child(div().text_xs().text_color(muted(cx)).child(self.say(zh, en)))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(999.))
                                    .flex_shrink_0()
                                    .border_1()
                                    .border_color(line_strong(cx))
                                    .bg(swatch_color.unwrap_or_else(|| well_bg(cx))),
                            )
                            .child(div().flex_1().child(Input::new(&input).small())),
                    ),
            );
        }

        let font_input = self.theme_inputs.get("font_family").cloned();
        let css_input = self.theme_css.clone();

        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(cx, self.say("主题色板 (#RRGGBB)", "Color Palette (#RRGGBB)"), color_rows))
            .child(panel_group(
                cx,
                self.say("字体与自定义样式", "Typography & CSS"),
                v_flex()
                    .px(px(10.))
                    .gap_2()
                    .when_some(font_input, |col, input| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(muted(cx))
                                .child(self.say("字体系列", "Font Family")),
                        )
                        .child(Input::new(&input).small())
                    })
                    .when_some(css_input, |col, css| {
                        col.child(
                            div()
                                .pt(px(4.))
                                .text_xs()
                                .text_color(muted(cx))
                                .child(self.say("CSS 注入", "CSS Injection")),
                        )
                        .child(Textarea::new(&css).h(px(120.)))
                    }),
            ))
            .child(
                h_flex().justify_end().child(
                    Button::new("save-theme")
                        .loading(self.busy("theme"))
                        .small()
                        .primary()
                        .label(self.say("保存主题", "Save Theme"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let read = |key: &str| {
                                this.theme_inputs
                                    .get(key)
                                    .map(|input| input.read(cx).value().trim().to_string())
                                    .unwrap_or_default()
                            };
                            let color_checks = [
                                ("primary_color", "主要颜色", "Primary Color"),
                                ("secondary_color", "次要颜色", "Secondary Color"),
                                ("primary_text", "文本主要颜色", "Primary Text"),
                                ("secondary_text", "文本次要颜色", "Secondary Text"),
                                ("info_color", "信息颜色", "Info Color"),
                                ("warning_color", "警告颜色", "Warning Color"),
                                ("error_color", "错误颜色", "Error Color"),
                                ("success_color", "成功颜色", "Success Color"),
                            ];
                            for (key, zh, en) in color_checks {
                                let val = read(key);
                                if !val.is_empty() && !is_strict_hex_color(&val) {
                                    let msg = if this.en() {
                                        format!("{en} must be a valid #RRGGBB hex color")
                                    } else {
                                        format!("{zh} 必须为有效的 #RRGGBB 十六进制颜色")
                                    };
                                    this.toast(false, msg);
                                    cx.notify();
                                    return;
                                }
                            }
                            let theme = ThemeSetting {
                                primary_color: read("primary_color"),
                                secondary_color: read("secondary_color"),
                                primary_text: read("primary_text"),
                                secondary_text: read("secondary_text"),
                                info_color: read("info_color"),
                                warning_color: read("warning_color"),
                                error_color: read("error_color"),
                                success_color: read("success_color"),
                                font_family: read("font_family"),
                                css_injection: this
                                    .theme_css
                                    .as_ref()
                                    .map(|input| input.read(cx).value().to_string())
                                    .unwrap_or_default(),
                            };
                            this.snap.verge.theme = theme.clone();
                            this.request("theme", Cmd::SaveTheme(theme));
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }

    fn ensure_theme_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("theme-ready") {
            return;
        }
        let theme = self.snap.verge.theme.clone();
        let values = [
            ("primary_color", theme.primary_color),
            ("secondary_color", theme.secondary_color),
            ("primary_text", theme.primary_text),
            ("secondary_text", theme.secondary_text),
            ("info_color", theme.info_color),
            ("warning_color", theme.warning_color),
            ("error_color", theme.error_color),
            ("success_color", theme.success_color),
            ("font_family", theme.font_family),
        ];
        self.theme_inputs.clear();
        for (key, value) in values {
            let input = cx.new(|cx| {
                let mut state = InputState::new(window, cx);
                state.set_value(value, window, cx);
                state
            });
            self.theme_inputs.insert(key.to_string(), input);
        }
        let css = theme.css_injection;
        self.theme_css = Some(cx.new(|cx| {
            let mut state = TextareaState::new(window, cx);
            state.set_value(css, window, cx);
            state
        }));
        self.set_mark("theme-ready", "1");
    }

    fn core_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(panel_group(
                cx,
                self.say("内核版本", "Core Variant"),
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .px(px(10.))
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .child(self.say("当前使用内核", "Active Core")),
                            )
                            .child(status_pill(verge.clash_core.clone(), accent(cx))),
                    )
                    .child(self.text_choices(
                        cx,
                        "clash_core",
                        &verge.clash_core,
                        &[
                            ("core-release", "Mihomo (正式版)", "Mihomo (Release)", "verge-mihomo"),
                            (
                                "core-alpha",
                                "Mihomo Alpha (预览版)",
                                "Mihomo Alpha (Preview)",
                                "verge-mihomo-alpha",
                            ),
                        ],
                    )),
            ))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("upgrade-core")
                            .loading(self.busy("upgrade"))
                            .small()
                            .primary()
                            .icon(IconName::Download)
                            .label(self.say("升级内核", "Upgrade Core"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request("upgrade", Cmd::UpgradeCore);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("restart-core")
                            .loading(self.busy("core-restart"))
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label(self.say("重启内核", "Restart Core"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request("core-restart", Cmd::RestartCore);
                                cx.notify();
                            })),
                    )
                    .when(cfg!(windows), |this| {
                        this.child(
                            Button::new("open-uwp")
                                .loading(self.busy("uwp"))
                                .small()
                                .ghost()
                                .icon(IconName::Wrench)
                                .label(self.say("UWP 回环工具", "UWP Loopback Tool"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.request("uwp", Cmd::OpenUwp);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    fn iface_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.marked("iface-asked") {
            self.set_mark("iface-asked", "1");
            self.send(Cmd::ListIfaces);
        }
        let v6 = self.iface_v6;
        let rows = self.ifaces.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(segmented_tabs(
                        "iface-family-tabs",
                        vec!["IPv4".into(), "IPv6".into()],
                        if v6 { 1 } else { 0 },
                        cx.listener(|this, idx: &usize, _, cx| {
                            this.iface_v6 = *idx == 1;
                            cx.notify();
                        }),
                    ))
                    .child(
                        Button::new("iface-refresh")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label(self.say("刷新", "Refresh"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send(Cmd::ListIfaces);
                                cx.notify();
                            })),
                    ),
            )
            .child(if rows.is_empty() {
                div()
                    .py(px(16.))
                    .text_center()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say("暂无网络接口", "No network interfaces found"))
                    .into_any_element()
            } else {
                let mut cards = Vec::new();
                let ip_label = self.say("IP 地址", "IP Address").to_string();
                let mac_label = self.say("MAC 地址", "MAC Address").to_string();
                for row in rows {
                    let addrs = if v6 { row.v6.clone() } else { row.v4.clone() };
                    let mut lines = Vec::new();
                    for ip in addrs {
                        let id = format!("{}-{}", row.name, ip);
                        lines.push(self.iface_line(cx, &id, &ip_label, &ip));
                    }
                    let id = format!("{}-mac", row.name);
                    let mac = row.mac.clone();
                    lines.push(self.iface_line(cx, &id, &mac_label, &mac));
                    cards.push(panel_group(cx, row.name.clone(), v_flex().gap_1().children(lines)));
                }
                v_flex().gap_2().children(cards).into_any_element()
            })
            .into_any_element()
    }

    fn iface_line(
        &self,
        cx: &Context<Self>,
        id: &str,
        label: &str,
        value: &str,
    ) -> AnyElement {
        let value_owned = value.to_string();
        let copy_value = value_owned.clone();
        let id = id.to_string();
        h_flex()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(6.))
            .justify_between()
            .items_center()
            .gap_2()
            .hover(|s| s.bg(hover_bg(cx)))
            .child(div().text_xs().text_color(muted(cx)).child(label.to_string()))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_xs().font_medium().text_color(ink(cx)).child(value_owned))
                    .child(
                        Button::new(SharedString::from(format!("copy-iface-{id}")))
                            .xsmall()
                            .ghost()
                            .icon(IconName::Copy)
                            .tooltip(self.say("复制", "Copy"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text(cx, &copy_value);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn copy_text(&mut self, cx: &mut Context<Self>, text: &str) {
        if text.trim().is_empty() {
            self.toast(false, self.say("没有可复制的内容", "Nothing to copy"));
        } else {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.to_string()));
            self.toast(true, self.say("已复制", "Copied"));
        }
        cx.notify();
    }

    fn clash_env_text(&self) -> String {
        let verge = &self.snap.verge;
        let ip = if verge.proxy_host.trim().is_empty() {
            "127.0.0.1"
        } else {
            verge.proxy_host.trim()
        };
        let http = format!("http://{ip}:{}", verge.mixed_port);
        let socks = format!("socks5://{ip}:{}", verge.mixed_port);
        match verge.env_type.as_str() {
            "cmd" => format!("set http_proxy={http}\r\nset https_proxy={http}"),
            "powershell" => format!("$env:HTTP_PROXY=\"{http}\"; $env:HTTPS_PROXY=\"{http}\""),
            "nushell" => format!("load-env {{ http_proxy: \"{http}\", https_proxy: \"{http}\" }}"),
            "fish" => format!("set -x http_proxy {http}; set -x https_proxy {http}"),
            _ => format!("export https_proxy={http} http_proxy={http} all_proxy={socks}"),
        }
    }

    fn tray_icon_button(
        &self,
        cx: &Context<Self>,
        kind: &str,
        zh: &str,
        en: &str,
        enabled: bool,
    ) -> AnyElement {
        let kind_owned = kind.to_string();
        let key = match kind {
            "sysproxy" => "sysproxy_tray_icon",
            "tun" => "tun_tray_icon",
            _ => "common_tray_icon",
        }
        .to_string();
        let label = if enabled {
            self.say("清除", "Clear")
        } else {
            self.say("浏览", "Browse")
        };
        setting_row(
            self.say(zh, en),
            Button::new(SharedString::from(format!("tray-icon-{kind_owned}")))
                .xsmall()
                .ghost()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if enabled {
                        this.send(Cmd::PatchVergeBool {
                            key: key.clone(),
                            on: false,
                        });
                    } else if let Some(path) = crate::bridge::pick_file(
                        this.say("选择托盘图标", "Choose a tray icon"),
                    ) {
                        match crate::tray::install_custom_icon(&kind_owned, &path) {
                            Ok(()) => this.send(Cmd::PatchVergeBool {
                                key: key.clone(),
                                on: true,
                            }),
                            Err(error) => this.toast(false, error),
                        }
                    }
                    cx.notify();
                })),
            cx,
        )
    }

    fn hotkey_label<'a>(&self, func: &'a str) -> &'a str {
        match crate::hotkey::canonical_hotkey(func).unwrap_or(func) {
            "clash_mode_rule" => self.say("规则模式", "Rule Mode"),
            "clash_mode_global" => self.say("全局模式", "Global Mode"),
            "clash_mode_direct" => self.say("直连模式", "Direct Mode"),
            "open_or_close_dashboard" => self.say("打开/关闭面板", "Toggle Dashboard"),
            "toggle_system_proxy" => self.say("系统代理", "System Proxy"),
            "toggle_tun_mode" => self.say("TUN 模式", "TUN Mode"),
            "entry_lightweight_mode" => self.say("轻量模式", "Lite Mode"),
            "reactivate_profiles" => self.say("重新激活订阅", "Reactivate Profiles"),
            other => other,
        }
    }
}

fn row_divider(cx: &App) -> AnyElement {
    div()
        .w_full()
        .px(px(12.))
        .py(px(4.))
        .child(div().w_full().h(px(1.)).bg(line(cx).opacity(0.65)))
        .into_any_element()
}

fn hint_chip(cx: &App, text: impl Into<SharedString>) -> AnyElement {
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(well_bg(cx))
        .border_1()
        .border_color(line(cx))
        .text_xs()
        .text_color(muted(cx))
        .child(text.into())
        .into_any_element()
}

fn field_label(cx: &App, label: &str) -> AnyElement {
    div()
        .px(px(10.))
        .pt(px(4.))
        .text_xs()
        .font_medium()
        .text_color(muted(cx))
        .child(label.to_string())
        .into_any_element()
}

fn panel_group(cx: &App, title: impl Into<SharedString>, body: impl IntoElement) -> AnyElement {
    v_flex()
        .w_full()
        .gap_2()
        .py(px(10.))
        .rounded(px(10.))
        .bg(well_bg(cx).opacity(0.65))
        .border_1()
        .border_color(line(cx))
        .child(
            div()
                .px(px(12.))
                .text_xs()
                .font_semibold()
                .text_color(muted(cx))
                .child(title.into()),
        )
        .child(body)
        .into_any_element()
}

fn kbd_pill(text: String, cx: &App) -> AnyElement {
    div()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(card_bg(cx))
        .border_1()
        .border_color(line_strong(cx))
        .shadow_xs()
        .text_xs()
        .font_semibold()
        .text_color(ink(cx))
        .child(text)
        .into_any_element()
}

fn is_strict_hex_color(text: &str) -> bool {
    let Some(hex) = text.trim().strip_prefix('#') else {
        return false;
    };
    hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_hex_color(text: &str) -> Option<Hsla> {
    if !is_strict_hex_color(text) {
        return None;
    }
    let hex = text.trim().strip_prefix('#')?;
    let raw = u32::from_str_radix(hex, 16).ok()?;
    Some(rgb(raw).into())
}

fn is_http_url(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
}

fn is_valid_host_port(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((host, port)) = rest.split_once("]:") else {
            return false;
        };
        return !host.is_empty() && read_port(port).is_some();
    }
    let Some((host, port)) = trimmed.rsplit_once(':') else {
        return false;
    };
    !host.is_empty() && !host.contains(':') && read_port(port).is_some()
}

fn listen_port(text: &str) -> Option<u16> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let addr = trimmed
        .strip_prefix("udp://")
        .or_else(|| trimmed.strip_prefix("tcp://"))
        .unwrap_or(trimmed);
    if let Some(rest) = addr.strip_prefix('[') {
        let (host, port) = rest.split_once("]:")?;
        return (!host.is_empty()).then(|| read_port(port)).flatten();
    }
    let (host, port) = addr.rsplit_once(':')?;
    if host.contains(':') {
        return None;
    }
    read_port(port)
}

fn is_valid_listen_addr(text: &str) -> bool {
    listen_port(text).is_some()
}

fn is_valid_ipv4_cidr(text: &str) -> bool {
    let Some((ip, prefix)) = text.trim().split_once('/') else {
        return false;
    };
    ip.trim().parse::<std::net::Ipv4Addr>().is_ok()
        && prefix.trim().parse::<u8>().is_ok_and(|bits| bits <= 32)
}

fn is_valid_ipv6_cidr(text: &str) -> bool {
    let Some((ip, prefix)) = text.trim().split_once('/') else {
        return false;
    };
    ip.trim().parse::<std::net::Ipv6Addr>().is_ok()
        && prefix.trim().parse::<u8>().is_ok_and(|bits| bits <= 128)
}

fn matches_platform(platform: Option<&'static str>) -> bool {
    match platform {
        None => true,
        Some("windows") => cfg!(windows),
        Some("unix") => cfg!(not(windows)),
        Some("linux") => cfg!(target_os = "linux"),
        _ => true,
    }
}

fn search_settings_catalog(query: &str) -> Vec<&'static SearchEntry> {
    let words: Vec<String> = query
        .trim()
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, usize, &'static SearchEntry)> = SETTINGS_CATALOG
        .iter()
        .enumerate()
        .filter(|(_, entry)| matches_platform(entry.platform))
        .filter_map(|(order, entry)| {
            let names = format!("{} {}", entry.zh, entry.en).to_lowercase();
            let extra = format!(
                "{} {} {} {} {}",
                entry.section_zh, entry.section_en, entry.path_zh, entry.path_en, entry.keywords
            )
            .to_lowercase();
            if !words.iter().all(|w| names.contains(w) || extra.contains(w)) {
                return None;
            }
            let score = words.iter().filter(|w| names.contains(w.as_str())).count();
            Some((score, order, entry))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, entry)| entry).collect()
}

fn random_port() -> u16 {
    let tick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|item| item.subsec_nanos())
        .unwrap_or(1);
    for step in 0..32u32 {
        let port = 1025 + ((tick.wrapping_add(step.wrapping_mul(97))) % (65535 - 1024));
        if std::net::TcpListener::bind(("127.0.0.1", port as u16)).is_ok() {
            return port as u16;
        }
    }
    7897
}

fn read_port(text: &str) -> Option<u16> {
    match text.trim().parse::<u16>() {
        Ok(port) if port > 0 => Some(port),
        _ => None,
    }
}

fn put_text(map: &mut serde_yaml_ng::Mapping, key: &str, value: &str) {
    let value = value.trim();
    let yaml_key = serde_yaml_ng::Value::String(key.into());
    if value.is_empty() {
        map.remove(&yaml_key);
    } else {
        map.insert(yaml_key, serde_yaml_ng::Value::String(value.into()));
    }
}

fn put_list(map: &mut serde_yaml_ng::Mapping, key: &str, value: &str) {
    let items: Vec<serde_yaml_ng::Value> = value
        .split([',', '\n'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| serde_yaml_ng::Value::String(item.into()))
        .collect();
    let yaml_key = serde_yaml_ng::Value::String(key.into());
    if items.is_empty() {
        map.remove(&yaml_key);
    } else {
        map.insert(yaml_key, serde_yaml_ng::Value::Sequence(items));
    }
}

fn parse_policy_mapping(value: &str, english: bool) -> Result<serde_yaml_ng::Mapping, String> {
    let mut policy = serde_yaml_ng::Mapping::new();
    for raw in value.split([';', '\n']) {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        let Some((domain, servers_raw)) = entry.split_once('=') else {
            return Err(if english {
                format!("Invalid nameserver-policy entry \"{entry}\" (expected domain=server1,server2)")
            } else {
                format!("域名服务器策略项“{entry}”无效（格式：域名=服务器1,服务器2）")
            });
        };
        let domain = domain.trim();
        let servers: Vec<serde_yaml_ng::Value> = servers_raw
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| serde_yaml_ng::Value::String(item.into()))
            .collect();
        if domain.is_empty() || servers.is_empty() {
            return Err(if english {
                format!("Invalid nameserver-policy entry \"{entry}\" (expected domain=server1,server2)")
            } else {
                format!("域名服务器策略项“{entry}”无效（格式：域名=服务器1,服务器2）")
            });
        }
        policy.insert(
            serde_yaml_ng::Value::String(domain.into()),
            serde_yaml_ng::Value::Sequence(servers),
        );
    }
    Ok(policy)
}

fn parse_hosts_mapping(value: &str, english: bool) -> Result<serde_yaml_ng::Mapping, String> {
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    for segment in value.split([';', '\n']) {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        let start = entries.len();
        for piece in segment.split(',') {
            let piece = piece.trim();
            if piece.is_empty() {
                continue;
            }
            if let Some((host, ip)) = piece.split_once('=') {
                let host = host.trim();
                let ip = ip.trim();
                if host.is_empty() || ip.is_empty() {
                    return Err(if english {
                        format!("Invalid hosts entry \"{piece}\" (expected host=ip)")
                    } else {
                        format!("Hosts 项“{piece}”无效（格式：主机=IP）")
                    });
                }
                entries.push((host.to_string(), vec![ip.to_string()]));
            } else if entries.len() > start {
                entries.last_mut().unwrap().1.push(piece.to_string());
            } else {
                return Err(if english {
                    format!("Invalid hosts entry \"{piece}\" (expected host=ip)")
                } else {
                    format!("Hosts 项“{piece}”无效（格式：主机=IP）")
                });
            }
        }
    }
    let mut map = serde_yaml_ng::Mapping::new();
    for (host, ips) in entries {
        let yaml_val = if ips.len() == 1 {
            serde_yaml_ng::Value::String(ips.into_iter().next().unwrap_or_default())
        } else {
            serde_yaml_ng::Value::Sequence(
                ips.into_iter().map(serde_yaml_ng::Value::String).collect(),
            )
        };
        map.insert(serde_yaml_ng::Value::String(host), yaml_val);
    }
    Ok(map)
}

fn dns_text(value: &serde_yaml_ng::Value, key: &str, default: &str) -> String {
    value
        .get(key)
        .and_then(|item| item.as_str())
        .filter(|item| !item.is_empty())
        .unwrap_or(default)
        .to_string()
}

fn dns_bool(value: &serde_yaml_ng::Value, key: &str, default: bool) -> bool {
    value
        .get(key)
        .and_then(|item| item.as_bool())
        .unwrap_or(default)
}

fn dns_list(value: &serde_yaml_ng::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|item| item.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn dns_policy(value: &serde_yaml_ng::Value) -> String {
    value
        .get("nameserver-policy")
        .and_then(|item| item.as_mapping())
        .map(|map| {
            map.iter()
                .map(|(domain, servers)| {
                    let domain = domain.as_str().unwrap_or("");
                    let servers = servers
                        .as_sequence()
                        .map(|seq| {
                            seq.iter()
                                .filter_map(|item| item.as_str())
                                .collect::<Vec<_>>()
                                .join(",")
                        })
                        .unwrap_or_else(|| servers.as_str().unwrap_or("").to_string());
                    format!("{domain}={servers}")
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default()
}

fn dns_hosts(value: &serde_yaml_ng::Value) -> String {
    value
        .as_mapping()
        .map(|map| {
            map.iter()
                .filter_map(|(host, target)| {
                    let host = host.as_str()?;
                    let value = if let Some(seq) = target.as_sequence() {
                        let ips: Vec<&str> = seq
                            .iter()
                            .filter_map(|item| item.as_str())
                            .map(str::trim)
                            .filter(|item| !item.is_empty())
                            .collect();
                        if ips.is_empty() {
                            return None;
                        }
                        ips.join(",")
                    } else {
                        let ip = target.as_str()?.trim();
                        if ip.is_empty() {
                            return None;
                        }
                        ip.to_string()
                    };
                    Some(format!("{host}={value}"))
                })
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default()
}

fn hotkey_combo(stroke: &Keystroke) -> Vec<String> {
    let mut keys = Vec::new();
    if stroke.modifiers.control {
        keys.push("Ctrl".into());
    }
    if stroke.modifiers.alt {
        keys.push("Alt".into());
    }
    if stroke.modifiers.shift {
        keys.push("Shift".into());
    }
    if stroke.modifiers.platform {
        keys.push(if cfg!(target_os = "macos") {
            "Cmd".into()
        } else {
            "Win".into()
        });
    }
    let raw = stroke.key.to_ascii_lowercase();
    let name = match raw.as_str() {
        "control" | "ctrl" | "alt" | "shift" | "meta" | "os" | "super" | "win" | "cmd" => {
            String::new()
        }
        " " | "space" => "Space".into(),
        "escape" | "esc" => "Esc".into(),
        "enter" | "return" => "Enter".into(),
        "tab" => "Tab".into(),
        "backspace" => "Backspace".into(),
        "arrowup" | "up" => "Up".into(),
        "arrowdown" | "down" => "Down".into(),
        "arrowleft" | "left" => "Left".into(),
        "arrowright" | "right" => "Right".into(),
        other if other.starts_with("digit") => other.trim_start_matches("digit").to_string(),
        other if other.starts_with("key") && other.len() == 4 => other[3..].to_uppercase(),
        other if other.len() == 1 => other.to_uppercase(),
        other => other.to_uppercase(),
    };
    if !name.is_empty() {
        keys.push(name);
    }
    keys
}

fn is_hotkey_modifier(key: &str) -> bool {
    matches!(key, "Ctrl" | "Alt" | "Shift" | "Win" | "Cmd")
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('F')
        .or_else(|| key.strip_prefix('f'))
        .and_then(|rest| rest.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
}

fn normalize_hotkey_combo(combo: &str) -> String {
    let mut mods: Vec<&'static str> = Vec::new();
    let mut main = String::new();
    for raw in combo.split('+') {
        let token = raw.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        match token.as_str() {
            "CTRL" | "CONTROL" => {
                if !mods.contains(&"CTRL") {
                    mods.push("CTRL");
                }
            }
            "ALT" | "OPTION" => {
                if !mods.contains(&"ALT") {
                    mods.push("ALT");
                }
            }
            "SHIFT" => {
                if !mods.contains(&"SHIFT") {
                    mods.push("SHIFT");
                }
            }
            "CMD" | "COMMAND" | "META" | "SUPER" | "WIN" => {
                if !mods.contains(&"META") {
                    mods.push("META");
                }
            }
            _ => main = token,
        }
    }
    mods.sort_unstable();
    if main.is_empty() {
        mods.join("+")
    } else if mods.is_empty() {
        main
    } else {
        format!("{}+{main}", mods.join("+"))
    }
}

fn is_valid_hotkey_combo(keys: &[String]) -> bool {
    let has_mod = keys.iter().any(|k| is_hotkey_modifier(k));
    let mut main_keys = keys.iter().filter(|k| !is_hotkey_modifier(k));
    let Some(main) = main_keys.next() else {
        return false;
    };
    if main_keys.next().is_some() {
        return false;
    }
    if main.eq_ignore_ascii_case("Esc") || main.eq_ignore_ascii_case("Escape") {
        return false;
    }
    has_mod || is_function_key(main)
}

fn default_web_uis() -> Vec<String> {
    vec![
        "https://metacubex.github.io/metacubexd/#/setup?http=true&hostname=%host&port=%port&secret=%secret".into(),
        "https://yacd.metacubex.one/?hostname=%host&port=%port&secret=%secret".into(),
        "https://board.zash.run.place/#/setup?http=true&hostname=%host&port=%port&secret=%secret".into(),
    ]
}

fn expand_web_ui(
    template: &str,
    controller: &str,
    secret: &str,
    english: bool,
) -> Result<String, String> {
    let mut url = template.trim().replace("%host", "127.0.0.1");
    if url.contains("%port") || url.contains("%secret") {
        let controller = controller.trim();
        if controller.is_empty() {
            return Err(if english {
                "Core controller info is unavailable".into()
            } else {
                "内核连接信息暂不可用".into()
            });
        }
        let Some((host, port)) = controller.rsplit_once(':') else {
            return Err(if english {
                format!("Invalid controller address \"{controller}\"")
            } else {
                format!("内核服务地址“{controller}”无效")
            });
        };
        let host = host.trim();
        let port = port.trim();
        let ipv6_unbracketed =
            host.contains(':') && !(host.starts_with('[') && host.ends_with(']'));
        if ipv6_unbracketed || read_port(port).is_none() {
            return Err(if english {
                format!("Invalid controller address \"{controller}\"")
            } else {
                format!("内核服务地址“{controller}”无效")
            });
        }
        url = url.replace("%port", port);
        url = url.replace("%secret", &encode_uri_component(secret));
    }
    Ok(url)
}

fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')');
        if keep {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

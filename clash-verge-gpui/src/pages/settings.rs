use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, MouseButton, ParentElement, SharedString, Window};

use crate::app::VergeApp;
use crate::bridge::open_url;
use crate::model::*;
use crate::widgets::{card_bg, line, muted, page_frame, section_card, setting_row};

impl VergeApp {
    pub(crate) fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = h_flex()
            .gap_2()
            .child(Button::new("doc").ghost().small().label(self.say("使用手册", "Manual")).on_click(|_, _, _| open_url("https://clash-verge-rev.github.io/index.html")))
            .child(Button::new("tg").ghost().small().label("Telegram").on_click(|_, _, _| open_url("https://t.me/clash_verge_re")))
            .child(Button::new("gh").ghost().small().label("GitHub").on_click(|_, _, _| open_url("https://github.com/clash-verge-rev/clash-verge-rev")));
        let panel = self.mark_text("settings-panel");
        let body = v_flex().w_full().gap_3().child(
            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .flex_wrap()
                .child(v_flex().w(px(460.)).flex_grow(1.).gap_3().child(self.system_settings(cx)).child(self.clash_settings(cx)))
                .child(v_flex().w(px(460.)).flex_grow(1.).gap_3().child(self.verge_settings(cx)).child(self.backup_settings(cx))),
        ).when(!panel.is_empty(), |this| this.child(self.settings_panel(window, &panel, cx)));
        page_frame(cx, self.say("设置", "Settings"), actions, body)
    }

    fn open_panel(&mut self, id: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let id_owned = id.to_string();
        let label = self.say("打开", "Open");
        Button::new(SharedString::from(format!("open-{id_owned}")))
            .xsmall()
            .ghost()
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_mark("settings-panel", id_owned.clone());
                cx.notify();
            })).into_any_element()
    }

    fn system_settings(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let service = if self.snap.service_running {
            self.say("服务模式", "Service")
        } else if self.snap.service_installed {
            self.say("服务已安装但未运行", "Service installed")
        } else {
            self.say("未安装服务", "Service not installed")
        };
        section_card(
            self.say("系统设置", "System"),
            v_flex()
                .gap_1()
                .pb(px(8.))
                .child(setting_row(
                    self.say("虚拟网卡模式", "TUN"),
                    Switch::new("set-tun").checked(verge.tun).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetTun(*on));
                        cx.notify();
                    })), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("接管系统所有流量。启用时通常不需要再打开系统代理。", "Takes over all system traffic.")))
                .child(setting_row(
                    self.say("系统代理", "System proxy"),
                    Switch::new("set-proxy").checked(verge.system_proxy).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetSystemProxy(*on));
                        cx.notify();
                    })), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("修改操作系统的代理设置。开启失败时，可以在系统设置里手动修改。", "Changes the operating system proxy.")))
                .child(setting_row(
                    self.say("开机自启", "Launch at login"),
                    Switch::new("set-launch").checked(verge.auto_launch).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetAutoLaunch(*on));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("静默启动", "Silent start"),
                    Switch::new("set-silent").checked(verge.silent_start).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetSilentStart(*on));
                        cx.notify();
                    })), cx))
                .child(setting_row(self.say("运行模式", "Running mode"), div().text_xs().text_color(muted(cx)).child(service), cx))
                .child(
                    h_flex()
                        .gap_2()
                        .px(px(8.))
                        .py(px(6.))
                        .child(Button::new("install-service").small().primary().label(self.say("安装服务", "Install service")).on_click(cx.listener(|this, _, _, cx| {
                            this.send(Cmd::InstallService);
                            cx.notify();
                        })))
                        .child(Button::new("uninstall-service").small().ghost().label(self.say("卸载服务", "Remove service")).on_click(cx.listener(|this, _, _, cx| {
                            this.send(Cmd::UninstallService);
                            cx.notify();
                        }))),
                ), cx).into_any_element()
    }

    fn clash_settings(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let level = verge.log_level.clone();
        section_card(
            self.say("Clash 设置", "Clash"),
            v_flex()
                .gap_1()
                .pb(px(8.))
                .child(setting_row(
                    self.say("允许局域网连接", "Allow LAN"),
                    Switch::new("allow-lan").checked(verge.allow_lan).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetAllowLan(*on));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("DNS 覆写", "DNS override"),
                    h_flex().gap_2().items_center().child(Switch::new("dns-override").checked(verge.enable_dns).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::PatchVergeBool { key: "enable_dns_settings".into(), on: *on });
                        cx.notify();
                    }))).child(self.open_panel("dns", cx)), cx))
                .child(setting_row(
                    "IPv6",
                    Switch::new("ipv6").checked(verge.ipv6).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::SetIpv6(*on));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("统一延迟", "Unified delay"),
                    Switch::new("unified-delay").checked(verge.unified_delay).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::PatchClashBool { key: "unified-delay".into(), on: *on });
                        cx.notify();
                    })), cx))
                .child(div().px(px(8.)).pt(px(6.)).text_xs().text_color(muted(cx)).child(self.say("日志等级", "Log level")))
                .child(h_flex().px(px(8.)).gap_1().flex_wrap().children(["debug", "info", "warning", "error", "silent"].into_iter().map(|item| {
                    let selected = level == item;
                    let item = item.to_string();
                    let mut button = Button::new(SharedString::from(format!("set-log-{item}"))).xsmall().label(item.clone());
                    button = if selected { button.primary() } else { button.ghost() };
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        this.send(Cmd::SetLogLevel(item.clone()));
                        cx.notify();
                    }))
                })))
                .child(setting_row(self.say("端口设置", "Ports"), self.open_panel("ports", cx), cx))
                .child(setting_row(self.say("外部控制器", "External controller"), self.open_panel("controller", cx), cx))
                .child(setting_row(self.say("网页界面", "Web UI"), self.open_panel("web", cx), cx))
                .child(setting_row(self.say("Clash 内核", "Clash core"), self.open_panel("core", cx), cx))
                .child(setting_row(self.say("地理数据", "Geo data"), self.open_panel("geo", cx), cx))
                .child(setting_row(self.say("流量隧道", "Tunnels"), self.open_panel("tunnels", cx), cx)), cx).into_any_element()
    }

    fn verge_settings(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        section_card(
            self.say("Verge 基础设置", "Verge"),
            v_flex()
                .gap_2()
                .pb(px(10.))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("语言", "Language")))
                .child(self.choice_row(cx, &[("lang-zh", "中文", "zh", "language", &verge.language), ("lang-en", "English", "en", "language", &verge.language)]))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("主题", "Theme")))
                .child(self.theme_row(&verge.theme_mode, cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("托盘点击", "Tray click")))
                .child(self.text_choices(cx, "tray_event", &verge.tray_event, &[
                    ("tray-menu", "显示菜单", "tray_menu"),
                    ("tray-proxy", "系统代理", "system_proxy"),
                    ("tray-tun", "虚拟网卡", "tun"),
                    ("tray-none", "停用", "none"),
                ]))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("复制环境变量", "Copy env")))
                .child(self.text_choices(cx, "env_type", &verge.env_type, &[
                    ("env-bash", "bash", "bash"),
                    ("env-cmd", "cmd", "cmd"),
                    ("env-ps", "powershell", "powershell"),
                ]))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("启动页", "Start page")))
                .child(self.text_choices(cx, "start_page", &verge.start_page, &[
                    ("page-home", "首页", "/"),
                    ("page-proxy", "代理", "/proxies"),
                    ("page-profile", "订阅", "/profile"),
                    ("page-conn", "连接", "/connections"),
                    ("page-rules", "规则", "/rules"),
                    ("page-logs", "日志", "/logs"),
                    ("page-test", "测试", "/unlock"),
                    ("page-set", "设置", "/settings"),
                ]))
                .child(setting_row(
                    self.say("启动脚本", "Startup script"),
                    h_flex().gap_2().items_center().child(div().text_xs().text_color(muted(cx)).child(if verge.startup_script.is_empty() {
                        self.say("未设置", "Not set").to_string()
                    } else {
                        verge.startup_script.clone()
                    })).child(Button::new("clear-script").xsmall().ghost().label(self.say("清除", "Clear")).on_click(cx.listener(|this, _, _, cx| {
                        this.send(Cmd::PatchVergeText { key: "startup_script".into(), value: String::new() });
                        cx.notify();
                    }))), cx))
                .child(setting_row(self.say("界面设置", "Layout"), self.open_panel("layout", cx), cx))
                .child(setting_row(self.say("杂项", "Misc"), self.open_panel("misc", cx), cx))
                .child(setting_row(self.say("热键设置", "Hotkeys"), self.open_panel("hotkey", cx), cx)), cx).into_any_element()
    }

    fn theme_row(&mut self, current: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let current = current.to_string();
        h_flex().px(px(8.)).gap_1().flex_wrap().children([("light", "浅色"), ("dark", "深色"), ("system", "跟随系统")].into_iter().map(|(value, label)| {
            let selected = current == value;
            let value = value.to_string();
            let mut button = Button::new(SharedString::from(format!("theme-{value}"))).xsmall().label(self.say(label, value.as_str()));
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.send(Cmd::SetTheme(value.clone()));
                cx.notify();
            }))
        })).into_any_element()
    }

    fn choice_row(&mut self, cx: &mut Context<Self>, items: &[(&str, &str, &str, &str, &str)]) -> gpui_kit::AnyElement {
        h_flex().px(px(8.)).gap_1().flex_wrap().children(items.iter().map(|(id, label, value, key, current)| {
            let selected = *current == *value;
            let value = (*value).to_string();
            let key = (*key).to_string();
            let mut button = Button::new(SharedString::from((*id).to_string())).xsmall().label(*label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                if key == "language" {
                    this.send(Cmd::SetLanguage(value.clone()));
                } else {
                    this.send(Cmd::PatchVergeText { key: key.clone(), value: value.clone() });
                }
                cx.notify();
            }))
        })).into_any_element()
    }

    fn text_choices(&mut self, cx: &mut Context<Self>, key: &str, current: &str, items: &[(&str, &str, &str)]) -> gpui_kit::AnyElement {
        let key = key.to_string();
        let current = current.to_string();
        h_flex().px(px(8.)).gap_1().flex_wrap().children(items.iter().map(|(id, label, value)| {
            let selected = current == *value;
            let value = (*value).to_string();
            let key = key.clone();
            let mut button = Button::new(SharedString::from((*id).to_string())).xsmall().label(*label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.send(Cmd::PatchVergeText { key: key.clone(), value: value.clone() });
                cx.notify();
            }))
        })).into_any_element()
    }

    fn backup_settings(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let version = if self.snap.verge.version.is_empty() { "—".into() } else { self.snap.verge.version.clone() };
        section_card(
            self.say("Verge 高级设置", "Advanced"),
            v_flex()
                .gap_1()
                .pb(px(8.))
                .child(setting_row(self.say("备份设置", "Backup"), self.open_panel("backup", cx), cx))
                .child(setting_row(
                    self.say("运行时配置", "Runtime"),
                    Button::new("view-runtime-set").xsmall().ghost().label(self.say("查看", "View")).on_click(cx.listener(|this, _, _, cx| {
                        this.send(Cmd::ViewRuntime);
                        cx.notify();
                    })), cx))
                .child(setting_row(self.say("打开配置目录", "App folder"), dir_button("open-app", DirKind::App, cx), cx))
                .child(setting_row(self.say("打开内核目录", "Core folder"), dir_button("open-core-dir", DirKind::Core, cx), cx))
                .child(setting_row(self.say("打开日志目录", "Logs"), dir_button("open-logs-set", DirKind::Logs, cx), cx))
                .child(setting_row(
                    self.say("检查更新", "Updates"),
                    Button::new("check-update").xsmall().ghost().label(self.say("检查", "Check")).on_click(cx.listener(|this, _, _, cx| {
                        this.toast(true, this.say("当前版本 2.5.9", "Version 2.5.9"));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("开发者工具", "Developer tools"),
                    Button::new("devtools").xsmall().ghost().label(self.say("打开", "Open")).on_click(cx.listener(|this, _, _, cx| {
                        this.toast(true, this.say("日志目录已打开", "Opened the log folder"));
                        this.send(Cmd::OpenDir(DirKind::Logs));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("轻量模式", "Lite mode"),
                    Button::new("lite-mode").xsmall().ghost().label(self.say("进入", "Enter")).on_click(|_, window, _| window.minimize_window()), cx))
                .child(setting_row(
                    self.say("退出", "Quit"),
                    Button::new("quit-app").xsmall().danger().label(self.say("退出", "Quit")).on_click(cx.listener(|_, _, _, cx| cx.quit())), cx))
                .child(setting_row(
                    self.say("导出诊断", "Diagnostics"),
                    Button::new("diag").xsmall().ghost().label(self.say("打开目录", "Folder")).on_click(cx.listener(|this, _, _, cx| {
                        this.toast(true, this.say("配置目录已打开", "Opened the config folder"));
                        this.send(Cmd::OpenDir(DirKind::App));
                        cx.notify();
                    })), cx))
                .child(setting_row(self.say("版本", "Version"), div().text_xs().child(format!("2.5.9 / {version}")), cx)), cx).into_any_element()
    }

    fn settings_panel(&mut self, window: &mut Window, id: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let title = match id {
            "ports" => self.say("端口设置", "Ports"),
            "dns" => self.say("DNS 配置", "DNS"),
            "controller" => self.say("外部控制器", "Controller"),
            "web" => self.say("网页界面", "Web UI"),
            "core" => self.say("Clash 内核", "Core"),
            "geo" => self.say("地理数据", "Geo data"),
            "tunnels" => self.say("流量隧道", "Tunnels"),
            "layout" => self.say("界面设置", "Layout"),
            "misc" => self.say("杂项", "Misc"),
            "hotkey" => self.say("热键设置", "Hotkeys"),
            "backup" => self.say("备份设置", "Backup"),
            _ => "",
        };
        let inner: gpui_kit::AnyElement = match id {
            "ports" => self.ports_panel(cx).into_any_element(),
            "controller" => v_flex()
                .gap_2()
                .child(div().text_sm().child(verge.controller.clone()))
                .child(div().text_xs().text_color(muted(cx)).child(if self.secret_visible || verge.secret.is_empty() { verge.secret.clone() } else { "••••••".into() }))
                .child(Button::new("toggle-secret").xsmall().ghost().label(if self.secret_visible { self.say("隐藏密钥", "Hide") } else { self.say("显示密钥", "Show") }).on_click(cx.listener(|this, _, _, cx| {
                    this.secret_visible = !this.secret_visible;
                    cx.notify();
                })))
                .child(setting_row(
                    self.say("允许外部控制", "Allow external control"),
                    Switch::new("ext-controller").checked(verge.enable_external_controller).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::PatchVergeBool { key: "enable_external_controller".into(), on: *on });
                        cx.notify();
                    })), cx))
                .into_any_element(),
            "web" => self.web_panel(cx).into_any_element(),
            "dns" => self.dns_panel(window, cx).into_any_element(),
            "core" => self.text_choices(cx, "clash_core", &verge.clash_core, &[("core-verge", "verge-mihomo", "verge-mihomo"), ("core-mihomo", "mihomo", "mihomo")]).into_any_element(),
            "geo" => v_flex().gap_2().child(div().text_sm().text_color(muted(cx)).child(self.say("地理数据随订阅和内核配置更新。", "Geo data follows the profile and the core."))).child(Button::new("reload-geo").small().primary().label(self.say("重载配置", "Reload")).on_click(cx.listener(|this, _, _, cx| {
                this.toast(true, this.say("正在重载配置", "Reloading"));
                this.send(Cmd::ReloadRuntime);
                cx.notify();
            }))).into_any_element(),
            "tunnels" => self.tunnels_panel(cx).into_any_element(),
            "layout" => self.layout_panel(cx).into_any_element(),
            "misc" => self.misc_panel(cx).into_any_element(),
            "hotkey" => self.hotkey_panel(cx).into_any_element(),
            "backup" => self.backup_panel(cx).into_any_element(),
            _ => div().into_any_element(),
        };
        v_flex()
            .w_full()
            .gap_2()
            .p(px(14.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(h_flex().justify_between().items_center().child(div().font_semibold().child(title)).child(Button::new("close-panel").ghost().small().label(self.say("完成", "Done")).on_click(cx.listener(|this, _, _, cx| {
                this.set_mark("settings-panel", "");
                cx.notify();
            }))))
            .child(inner).into_any_element()
    }

    fn layout_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_1()
            .child(setting_row(self.say("流量图", "Traffic graph"), Switch::new("traffic-graph").checked(verge.traffic_graph).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::SetTrafficGraph(*on));
                cx.notify();
            })), cx))
            .child(setting_row(self.say("内存占用", "Memory"), Switch::new("mem-usage").checked(verge.enable_memory).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_memory_usage".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("代理组图标", "Group icons"), Switch::new("group-icon").checked(verge.enable_group_icon).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_group_icon".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("失焦暂停流量动画", "Pause graph when blurred"), Switch::new("pause-graph").checked(verge.pause_traffic_on_blur).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "pause_render_traffic_stats_on_blur".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("悬停字母导航", "Letter navigator"), Switch::new("hover-nav").checked(verge.hover_navigator).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_hover_jump_navigator".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("菜单图标", "Menu icons")))
            .child(self.text_choices(cx, "menu_icon", &verge.menu_icon, &[("icon-mono", "单色", "monochrome"), ("icon-color", "彩色", "colorful"), ("icon-off", "关闭", "disable")]))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("通知位置", "Notice position")))
            .child(self.text_choices(cx, "notice_position", &verge.notice_position, &[
                ("notice-tr", "右上", "top-right"),
                ("notice-br", "右下", "bottom-right"),
                ("notice-tl", "左上", "top-left"),
                ("notice-bl", "左下", "bottom-left"),
            ]))
            .child(setting_row(self.say("托盘网速", "Tray speed"), Switch::new("tray-speed").checked(verge.enable_tray_speed).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_tray_speed".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("托盘图标", "Tray icon"), Switch::new("tray-icon").checked(verge.enable_tray_icon).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_tray_icon".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("悬浮跳转导航延迟", "Navigator delay")))
            .child(self.number_choices(cx, "hover_jump_navigator_delay", verge.hover_navigator_delay, &[("delay-150", "150", 150), ("delay-280", "280", 280), ("delay-500", "500", 500)]))
            .into_any_element()
    }

    fn misc_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_2()
            .child(setting_row(self.say("自动检查更新", "Check for updates"), Switch::new("auto-update").checked(verge.auto_check_update).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::SetAutoCheckUpdate(*on));
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("延迟测试链接", "Latency test URL")))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.latency_input).small())).child(Button::new("save-latency").small().ghost().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::SetLatencyUrl(this.latency_input.read(cx).value().to_string()));
                cx.notify();
            }))))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("系统代理绕过", "Proxy bypass")))
            .child(Input::new(&self.bypass_input).small())
            .child(Button::new("save-bypass").small().ghost().label(self.say("保存绕过规则", "Save bypass")).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::SetBypass(this.bypass_input.read(cx).value().to_string()));
                cx.notify();
            })))
            .child(setting_row(self.say("代理守卫", "Proxy guard"), Switch::new("proxy-guard").checked(verge.enable_proxy_guard).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_proxy_guard".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("守卫间隔", "Guard interval")))
            .child(self.number_choices(cx, "proxy_guard_duration", verge.proxy_guard_duration, &[("guard-30", "30 秒", 30), ("guard-60", "60 秒", 60), ("guard-300", "5 分钟", 300)]))
            .child(setting_row(self.say("始终使用默认绕过", "Default bypass"), Switch::new("default-bypass").checked(verge.use_default_bypass).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "use_default_bypass".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("绕过检查", "Bypass check"), Switch::new("bypass-check").checked(verge.enable_bypass_check).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_bypass_check".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("PAC 模式", "PAC"), Switch::new("pac-mode").checked(verge.proxy_auto_config).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "proxy_auto_config".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("代理主机", "Proxy host")))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.host_input).small())).child(Button::new("save-host").small().ghost().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::PatchVergeText { key: "proxy_host".into(), value: this.host_input.read(cx).value().to_string() });
                cx.notify();
            }))))
            .into_any_element()
    }

    fn backup_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_2()
            .child(setting_row(self.say("定时备份", "Scheduled backup"), Switch::new("auto-backup").checked(verge.auto_backup).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_auto_backup_schedule".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("变更时备份", "Backup on change"), Switch::new("backup-change").checked(verge.auto_backup_on_change).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "auto_backup_on_change".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("备份间隔", "Interval")))
            .child(self.number_choices(cx, "auto_backup_interval_hours", verge.auto_backup_hours, &[("bak-12", "12 小时", 12), ("bak-24", "24 小时", 24), ("bak-72", "72 小时", 72)]))
            .child(div().text_xs().text_color(muted(cx)).child("WebDAV"))
            .child(Input::new(&self.webdav_url).small())
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.webdav_user).small())).child(div().flex_1().child(Input::new(&self.webdav_pass).small())))
            .child(Button::new("save-webdav").small().ghost().label(self.say("保存 WebDAV", "Save WebDAV")).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::SaveWebdav {
                    url: this.webdav_url.read(cx).value().to_string(),
                    user: this.webdav_user.read(cx).value().to_string(),
                    pass: this.webdav_pass.read(cx).value().to_string(),
                });
                cx.notify();
            })))
            .child(Button::new("create-backup").primary().small().label(self.say("创建本地备份", "Create local backup")).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::CreateBackup);
                cx.notify();
            })))
            .child(if self.snap.backups.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有本地备份", "No local backups")).into_any_element()
            } else {
                v_flex().gap_1().children(self.snap.backups.clone().into_iter().map(|name| {
                    let restore = name.clone();
                    let delete = name.clone();
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(div().text_xs().child(name))
                        .child(
                            h_flex()
                                .gap_1()
                                .child(Button::new(SharedString::from(format!("restore-{restore}"))).xsmall().ghost().label(self.say("恢复", "Restore")).on_click(cx.listener(move |this, _, _, cx| {
                                    this.send(Cmd::RestoreBackup(restore.clone()));
                                    cx.notify();
                                })))
                                .child(Button::new(SharedString::from(format!("backup-del-{delete}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                                    this.send(Cmd::DeleteBackup(delete.clone()));
                                    cx.notify();
                                }))),
                        )
                })).into_any_element()
            }).into_any_element()
    }

    fn number_choices(&mut self, cx: &mut Context<Self>, key: &str, current: u64, items: &[(&str, &str, i64)]) -> gpui_kit::AnyElement {
        let key = key.to_string();
        h_flex().px(px(8.)).gap_1().flex_wrap().children(items.iter().map(|(id, label, value)| {
            let selected = current as i64 == *value;
            let value = *value;
            let key = key.clone();
            let mut button = Button::new(SharedString::from((*id).to_string())).xsmall().label(*label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                this.send(Cmd::PatchVergeNumber { key: key.clone(), value });
                cx.notify();
            }))
        })).into_any_element()
    }

    fn ports_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(format!("{} {}", self.say("混合代理端口", "Mixed port"), verge.mixed_port)))
            .child(Input::new(&self.port_input).small())
            .child(Button::new("save-port").small().primary().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                match read_port(&this.port_input.read(cx).value().to_string()) {
                    Some(port) => this.send(Cmd::SetMixedPort(port)),
                    None => this.toast(false, this.say("请输入有效端口", "Enter a valid port")),
                }
                cx.notify();
            })))
            .child(setting_row(self.say("SOCKS 端口", "SOCKS"), Switch::new("socks-on").checked(verge.socks_enabled).on_change(cx.listener(|this, on, _, cx| {
                let port = read_port(&this.socks_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.socks_port);
                this.send(Cmd::SetSocks { port, enabled: *on });
                cx.notify();
            })), cx))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.socks_input).small())).child(Button::new("save-socks").small().ghost().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                match read_port(&this.socks_input.read(cx).value().to_string()) {
                    Some(port) => this.send(Cmd::SetSocks { port, enabled: this.snap.verge.socks_enabled }),
                    None => this.toast(false, this.say("请输入有效端口", "Enter a valid port")),
                }
                cx.notify();
            }))))
            .child(setting_row(self.say("HTTP 端口", "HTTP"), Switch::new("http-on").checked(verge.http_enabled).on_change(cx.listener(|this, on, _, cx| {
                let port = read_port(&this.http_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.http_port);
                this.send(Cmd::SetHttp { port, enabled: *on });
                cx.notify();
            })), cx))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.http_input).small())).child(Button::new("save-http").small().ghost().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                match read_port(&this.http_input.read(cx).value().to_string()) {
                    Some(port) => this.send(Cmd::SetHttp { port, enabled: this.snap.verge.http_enabled }),
                    None => this.toast(false, this.say("请输入有效端口", "Enter a valid port")),
                }
                cx.notify();
            }))))
            .into_any_element()
    }

    fn web_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let list = self.snap.verge.web_ui_list.clone();
        let port = self.snap.verge.mixed_port;
        v_flex()
            .gap_2()
            .child(Button::new("open-dashboard").small().primary().label(self.say("打开网页界面", "Open dashboard")).on_click(cx.listener(move |_, _, _, _| {
                open_url(&format!("http://127.0.0.1:{port}/ui"));
            })))
            .child(if list.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有其他网页界面", "No extra dashboards")).into_any_element()
            } else {
                v_flex().gap_1().children(list.iter().enumerate().map(|(index, item)| {
                    let url = item.clone();
                    let remove = item.clone();
                    h_flex().justify_between().items_center().gap_2()
                        .child(div().flex_1().text_xs().text_ellipsis().child(item.clone()))
                        .child(Button::new(SharedString::from(format!("web-open-{index}"))).xsmall().ghost().label(self.say("打开", "Open")).on_click(cx.listener(move |_, _, _, _| open_url(&url))))
                        .child(Button::new(SharedString::from(format!("web-del-{index}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let lines: Vec<String> = this.snap.verge.web_ui_list.iter().filter(|item| *item != &remove).cloned().collect();
                            this.send(Cmd::PatchVergeLines { key: "web_ui_list".into(), lines });
                            cx.notify();
                        })))
                })).into_any_element()
            })
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.web_input).small())).child(Button::new("web-add").small().ghost().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, _, cx| {
                let url = this.web_input.read(cx).value().trim().to_string();
                if url.is_empty() {
                    this.toast(false, this.say("请输入网页界面地址", "Enter a dashboard address"));
                } else {
                    let mut lines = this.snap.verge.web_ui_list.clone();
                    if !lines.contains(&url) { lines.push(url); }
                    this.send(Cmd::PatchVergeLines { key: "web_ui_list".into(), lines });
                }
                cx.notify();
            }))))
            .into_any_element()
    }

    fn hotkey_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let funcs = [
            ("rule", "规则模式", "Rule"),
            ("global", "全局模式", "Global"),
            ("direct", "直连模式", "Direct"),
            ("openOrCloseDashboard", "打开/关闭面板", "Dashboard"),
            ("toggleSystemProxy", "系统代理", "System proxy"),
            ("toggleTunMode", "TUN 模式", "TUN"),
            ("entryLightweightMode", "轻量模式", "Lite mode"),
            ("reactivateProfiles", "重新激活订阅", "Reactivate"),
        ];
        let current = if self.mark_text("hotkey-func").is_empty() { "toggleSystemProxy".to_string() } else { self.mark_text("hotkey-func") };
        v_flex()
            .gap_2()
            .child(setting_row(self.say("启用全局热键", "Global hotkeys"), Switch::new("global-hotkey").checked(verge.enable_global_hotkey).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_global_hotkey".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("功能", "Action")))
            .child(h_flex().gap_1().flex_wrap().children(funcs.into_iter().map(|(id, zh, en)| {
                let selected = current == id;
                let id = id.to_string();
                let mut button = Button::new(SharedString::from(format!("hk-fn-{id}"))).xsmall().label(self.say(zh, en));
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_mark("hotkey-func", id.clone());
                    cx.notify();
                }))
            })))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.hotkey_input).small())).child(Button::new("hk-add").small().primary().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, _, cx| {
                let func = if this.mark_text("hotkey-func").is_empty() { "toggleSystemProxy".to_string() } else { this.mark_text("hotkey-func") };
                let key = this.hotkey_input.read(cx).value().trim().to_string();
                if key.is_empty() {
                    this.toast(false, this.say("请输入快捷键", "Enter a shortcut"));
                } else {
                    let mut lines: Vec<String> = this.snap.verge.hotkeys.iter().filter(|item| !item.starts_with(&format!("{func},"))).cloned().collect();
                    lines.push(format!("{func},{key}"));
                    this.send(Cmd::PatchVergeLines { key: "hotkeys".into(), lines });
                }
                cx.notify();
            }))))
            .child(if verge.hotkeys.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有热键", "No hotkeys")).into_any_element()
            } else {
                v_flex().gap_1().children(verge.hotkeys.iter().enumerate().map(|(index, item)| {
                    let raw = item.clone();
                    let (func, key) = raw.split_once(',').map(|(func, key)| (func.to_string(), key.to_string())).unwrap_or((raw.clone(), String::new()));
                    let label = hotkey_label(&func);
                    h_flex().justify_between().items_center().gap_2()
                        .child(div().flex_1().text_xs().child(format!("{label}  {key}")))
                        .child(Button::new(SharedString::from(format!("hk-del-{index}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let lines: Vec<String> = this.snap.verge.hotkeys.iter().filter(|item| *item != &raw).cloned().collect();
                            this.send(Cmd::PatchVergeLines { key: "hotkeys".into(), lines });
                            cx.notify();
                        })))
                })).into_any_element()
            })
            .into_any_element()
    }

    fn tunnels_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let rows = self.snap.verge.tunnels.clone();
        let current = { let net = self.mark_text("tunnel-net"); if net.is_empty() { "tcp".to_string() } else { net } };
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(self.say("协议", "Network")))
            .child(h_flex().gap_1().children(["tcp", "udp", "tcp+udp"].into_iter().map(|net| {
                let selected = current == net;
                let net = net.to_string();
                let mut button = Button::new(SharedString::from(format!("tn-{net}"))).xsmall().label(net.clone());
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_mark("tunnel-net", net.clone());
                    cx.notify();
                }))
            })))
            .child(Input::new(&self.tunnel_addr).small())
            .child(Input::new(&self.tunnel_target).small())
            .child(Input::new(&self.tunnel_proxy).small())
            .child(Button::new("tunnel-add").small().primary().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, _, cx| {
                let address = this.tunnel_addr.read(cx).value().trim().to_string();
                let target = this.tunnel_target.read(cx).value().trim().to_string();
                if address.is_empty() || target.is_empty() {
                    this.toast(false, this.say("请填写本地地址和目标地址", "Enter the local and target addresses"));
                } else {
                    let mut rows = this.snap.verge.tunnels.clone();
                    let network = { let net = this.mark_text("tunnel-net"); if net.is_empty() { "tcp".to_string() } else { net } };
                    rows.push(TunnelRow { network, address, target, proxy: this.tunnel_proxy.read(cx).value().trim().to_string() });
                    this.send(Cmd::SaveTunnels(rows));
                }
                cx.notify();
            })))
            .child(if rows.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有流量隧道", "No tunnels")).into_any_element()
            } else {
                v_flex().gap_1().children(rows.iter().enumerate().map(|(index, row)| {
                    let summary = format!("{}  {} → {}  {}", row.network, row.address, row.target, row.proxy);
                    h_flex().justify_between().items_center().gap_2()
                        .child(div().flex_1().text_xs().text_ellipsis().child(summary))
                        .child(Button::new(SharedString::from(format!("tunnel-del-{index}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let mut rows = this.snap.verge.tunnels.clone();
                            if index < rows.len() { rows.remove(index); }
                            this.send(Cmd::SaveTunnels(rows));
                            cx.notify();
                        })))
                })).into_any_element()
            })
            .into_any_element()
    }

    fn dns_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_dns_form(window, cx);
        let flags = [
            ("enable", "启用 DNS", "Enable DNS"),
            ("ipv6", "IPv6", "IPv6"),
            ("prefer-h3", "优先使用 HTTP/3", "Prefer HTTP/3"),
            ("respect-rules", "遵循路由规则", "Respect rules"),
            ("use-hosts", "使用 Hosts", "Use hosts"),
            ("use-system-hosts", "使用系统 Hosts", "Use system hosts"),
            ("direct-nameserver-follow-policy", "直连域名服务器遵循策略", "Direct nameserver follows policy"),
            ("geoip", "GeoIP 过滤", "GeoIP filter"),
        ];
        let texts = [
            ("listen", "DNS 监听地址", "Listen"),
            ("fake-ip-range", "Fake IP 范围", "Fake IP range"),
            ("fake-ip-range6", "Fake IP 范围 (IPv6)", "Fake IP range v6"),
            ("default-nameserver", "默认域名服务器", "Default nameserver"),
            ("nameserver", "域名服务器", "Nameserver"),
            ("fallback", "回退服务器", "Fallback"),
            ("proxy-server-nameserver", "代理节点 DNS", "Proxy nameserver"),
            ("direct-nameserver", "直连域名服务器", "Direct nameserver"),
            ("fake-ip-filter", "Fake IP 过滤", "Fake IP filter"),
            ("nameserver-policy", "域名服务器策略", "Nameserver policy"),
            ("geoip-code", "GeoIP 国家代码", "GeoIP code"),
            ("ipcidr", "回退 IP CIDR", "Fallback IP CIDR"),
            ("domain", "回退域名", "Fallback domains"),
            ("hosts", "Hosts", "Hosts"),
        ];
        v_flex()
            .gap_2()
            .children(flags.into_iter().map(|(key, zh, en)| self.dns_switch(cx, key, zh, en)))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("增强模式", "Enhanced mode")))
            .child(self.dns_choice(cx, "enhanced", &self.dns_enhanced.clone(), &[("fake-ip", "Fake IP"), ("redir-host", "Redir Host")]))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("Fake IP 过滤模式", "Fake IP filter mode")))
            .child(self.dns_choice(cx, "filter", &self.dns_filter_mode.clone(), &[("blacklist", "黑名单"), ("whitelist", "白名单")]))
            .children(texts.into_iter().map(|(key, zh, en)| self.dns_text_row(cx, key, zh, en)))
            .child(Button::new("save-dns").small().primary().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                match this.dns_document(cx) {
                    Ok(body) => {
                        this.send(Cmd::SaveDns(body));
                        this.marks.remove("dns-ready");
                        this.dns_inputs.clear();
                    }
                    Err(text) => this.toast(false, text),
                }
                cx.notify();
            })))
            .into_any_element()
    }

    fn ensure_dns_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("dns-ready") {
            return;
        }
        let parsed = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&self.snap.verge.dns_text).unwrap_or(serde_yaml_ng::Value::Null);
        let hosts_doc = parsed.get("hosts").cloned().unwrap_or(serde_yaml_ng::Value::Null);
        let dns = parsed.get("dns").cloned().unwrap_or(parsed);
        self.dns_enhanced = dns_text(&dns, "enhanced-mode", "fake-ip");
        self.dns_filter_mode = dns_text(&dns, "fake-ip-filter-mode", "blacklist");
        for key in ["enable", "ipv6", "prefer-h3", "respect-rules", "use-hosts", "use-system-hosts", "direct-nameserver-follow-policy"] {
            self.dns_flags.insert(key.to_string(), dns_bool(&dns, key, key == "enable"));
        }
        let filter = dns.get("fallback-filter").cloned().unwrap_or(serde_yaml_ng::Value::Null);
        self.dns_flags.insert("geoip".into(), dns_bool(&filter, "geoip", true));
        let hosts = hosts_doc;
        let values = [
            ("listen", dns_text(&dns, "listen", "0.0.0.0:53")),
            ("fake-ip-range", dns_text(&dns, "fake-ip-range", "198.18.0.1/16")),
            ("fake-ip-range6", dns_text(&dns, "fake-ip-range6", "fc00::/18")),
            ("default-nameserver", dns_list(&dns, "default-nameserver")),
            ("nameserver", dns_list(&dns, "nameserver")),
            ("fallback", dns_list(&dns, "fallback")),
            ("proxy-server-nameserver", dns_list(&dns, "proxy-server-nameserver")),
            ("direct-nameserver", dns_list(&dns, "direct-nameserver")),
            ("fake-ip-filter", dns_list(&dns, "fake-ip-filter")),
            ("nameserver-policy", dns_policy(&dns)),
            ("geoip-code", dns_text(&filter, "geoip-code", "CN")),
            ("ipcidr", dns_list(&filter, "ipcidr")),
            ("domain", dns_list(&filter, "domain")),
            ("hosts", dns_hosts(&hosts)),
        ];
        for (key, value) in values {
            let input = cx.new(|cx| {
                let mut state = gpui_kit::component::input::InputState::new(window, cx);
                state.set_value(value, window, cx);
                state
            });
            self.dns_inputs.insert(key.to_string(), input);
        }
        self.set_mark("dns-ready", "1");
    }

    fn dns_switch(&mut self, cx: &mut Context<Self>, key: &str, zh: &str, en: &str) -> gpui_kit::AnyElement {
        let on = self.dns_flags.get(key).copied().unwrap_or(false);
        let key_owned = key.to_string();
        setting_row(self.say(zh, en), Switch::new(SharedString::from(format!("dns-{key}"))).checked(on).on_change(cx.listener(move |this, checked, _, cx| {
            this.dns_flags.insert(key_owned.clone(), *checked);
            cx.notify();
        })), cx)
    }

    fn dns_choice(&mut self, cx: &mut Context<Self>, which: &str, current: &str, items: &[(&str, &str)]) -> gpui_kit::AnyElement {
        let which = which.to_string();
        h_flex().gap_1().flex_wrap().children(items.iter().map(|(value, label)| {
            let selected = current == *value;
            let value = (*value).to_string();
            let which = which.clone();
            let mut button = Button::new(SharedString::from(format!("dns-{which}-{value}"))).xsmall().label(*label);
            button = if selected { button.primary() } else { button.ghost() };
            button.on_click(cx.listener(move |this, _, _, cx| {
                if which == "enhanced" { this.dns_enhanced = value.clone(); } else { this.dns_filter_mode = value.clone(); }
                cx.notify();
            }))
        })).into_any_element()
    }

    fn dns_text_row(&mut self, cx: &mut Context<Self>, key: &str, zh: &str, en: &str) -> gpui_kit::AnyElement {
        let label = self.say(zh, en).to_string();
        match self.dns_inputs.get(key).cloned() {
            Some(input) => v_flex().gap(px(2.)).child(div().text_xs().text_color(muted(cx)).child(label)).child(Input::new(&input).small()).into_any_element(),
            None => div().into_any_element(),
        }
    }

    fn dns_document(&self, cx: &gpui_kit::App) -> Result<String, String> {
        let mut dns = serde_yaml_ng::Mapping::new();
        let flag = |key: &str| self.dns_flags.get(key).copied().unwrap_or(false);
        dns.insert(serde_yaml_ng::Value::String("enable".into()), serde_yaml_ng::Value::Bool(flag("enable")));
        dns.insert(serde_yaml_ng::Value::String("enhanced-mode".into()), serde_yaml_ng::Value::String(self.dns_enhanced.clone()));
        dns.insert(serde_yaml_ng::Value::String("fake-ip-filter-mode".into()), serde_yaml_ng::Value::String(self.dns_filter_mode.clone()));
        for key in ["ipv6", "prefer-h3", "respect-rules", "use-hosts", "use-system-hosts", "direct-nameserver-follow-policy"] {
            dns.insert(serde_yaml_ng::Value::String(key.into()), serde_yaml_ng::Value::Bool(flag(key)));
        }
        let read = |key: &str| self.dns_inputs.get(key).map(|input| input.read(cx).value().to_string()).unwrap_or_default();
        put_text(&mut dns, "listen", &read("listen"));
        put_text(&mut dns, "fake-ip-range", &read("fake-ip-range"));
        put_text(&mut dns, "fake-ip-range6", &read("fake-ip-range6"));
        for key in ["default-nameserver", "nameserver", "fallback", "proxy-server-nameserver", "direct-nameserver", "fake-ip-filter"] {
            put_list(&mut dns, key, &read(key));
        }
        put_policy(&mut dns, &read("nameserver-policy"));
        let mut filter = serde_yaml_ng::Mapping::new();
        filter.insert(serde_yaml_ng::Value::String("geoip".into()), serde_yaml_ng::Value::Bool(flag("geoip")));
        put_text(&mut filter, "geoip-code", &read("geoip-code"));
        put_list(&mut filter, "ipcidr", &read("ipcidr"));
        put_list(&mut filter, "domain", &read("domain"));
        dns.insert(serde_yaml_ng::Value::String("fallback-filter".into()), serde_yaml_ng::Value::Mapping(filter));
        let mut root = serde_yaml_ng::Mapping::new();
        root.insert(serde_yaml_ng::Value::String("dns".into()), serde_yaml_ng::Value::Mapping(dns));
        let hosts = read("hosts");
        if !hosts.trim().is_empty() {
            root.insert(serde_yaml_ng::Value::String("hosts".into()), hosts_value(&hosts));
        }
        serde_yaml_ng::to_string(&serde_yaml_ng::Value::Mapping(root)).map_err(|_| self.say("DNS 配置无法保存", "Could not save DNS").to_string())
    }

    fn hotkey_capture(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let recording = self.marked("hotkey-rec");
        let shown = if self.hotkey_keys.is_empty() {
            self.say("点击这里，然后按下快捷键", "Click here, then press the shortcut").to_string()
        } else {
            self.hotkey_keys.join("+")
        };
        div()
            .min_h(px(36.))
            .w_full()
            .px(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(if recording { rgb(0x0A84FF).into() } else { line(cx) })
            .items_center()
            .track_focus(&self.hotkey_focus)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.hotkey_keys.clear();
                this.set_mark("hotkey-rec", "1");
                this.hotkey_focus.focus(window, cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if !this.marked("hotkey-rec") { return; }
                this.hotkey_keys = hotkey_combo(&event.keystroke);
                if this.hotkey_keys.iter().any(|key| !is_hotkey_modifier(key)) {
                    this.set_mark("hotkey-rec", "0");
                }
                cx.notify();
            }))
            .child(div().text_sm().child(shown))
            .into_any_element()
    }


}

fn dir_button(id: &str, kind: DirKind, cx: &mut Context<VergeApp>) -> gpui_kit::AnyElement {
    Button::new(SharedString::from(id.to_string())).xsmall().ghost().label("打开").on_click(cx.listener(move |this, _, _, cx| {
        this.send(Cmd::OpenDir(kind));
        cx.notify();
    })).into_any_element()
}
fn read_port(text: &str) -> Option<u16> {
    match text.trim().parse::<u16>() {
        Ok(port) if port > 0 => Some(port),
        _ => None,
    }
}

fn hotkey_label(func: &str) -> &str {
    match func {
        "rule" => "规则模式",
        "global" => "全局模式",
        "direct" => "直连模式",
        "openOrCloseDashboard" => "打开/关闭面板",
        "toggleSystemProxy" => "系统代理",
        "toggleTunMode" => "TUN 模式",
        "entryLightweightMode" => "轻量模式",
        "reactivateProfiles" => "重新激活订阅",
        other => other,
    }
}

fn put_text(map: &mut serde_yaml_ng::Mapping, key: &str, value: &str) {
    let value = value.trim();
    if !value.is_empty() {
        map.insert(serde_yaml_ng::Value::String(key.into()), serde_yaml_ng::Value::String(value.into()));
    }
}

fn put_list(map: &mut serde_yaml_ng::Mapping, key: &str, value: &str) {
    let items: Vec<serde_yaml_ng::Value> = value.split([',', '\n']).map(str::trim).filter(|item| !item.is_empty()).map(|item| serde_yaml_ng::Value::String(item.into())).collect();
    if !items.is_empty() {
        map.insert(serde_yaml_ng::Value::String(key.into()), serde_yaml_ng::Value::Sequence(items));
    }
}

fn put_policy(map: &mut serde_yaml_ng::Mapping, value: &str) {
    let mut policy = serde_yaml_ng::Mapping::new();
    for item in value.split([';', '\n']) {
        let Some((domain, servers)) = item.split_once('=') else { continue; };
        let servers: Vec<serde_yaml_ng::Value> = servers.split(',').map(str::trim).filter(|item| !item.is_empty()).map(|item| serde_yaml_ng::Value::String(item.into())).collect();
        if !domain.trim().is_empty() && !servers.is_empty() {
            policy.insert(serde_yaml_ng::Value::String(domain.trim().into()), serde_yaml_ng::Value::Sequence(servers));
        }
    }
    if !policy.is_empty() {
        map.insert(serde_yaml_ng::Value::String("nameserver-policy".into()), serde_yaml_ng::Value::Mapping(policy));
    }
}

fn hosts_value(value: &str) -> serde_yaml_ng::Value {
    let mut map = serde_yaml_ng::Mapping::new();
    for item in value.split([',', '\n']) {
        let Some((host, ip)) = item.split_once('=') else { continue; };
        if !host.trim().is_empty() && !ip.trim().is_empty() {
            map.insert(serde_yaml_ng::Value::String(host.trim().into()), serde_yaml_ng::Value::String(ip.trim().into()));
        }
    }
    serde_yaml_ng::Value::Mapping(map)
}

fn dns_text(value: &serde_yaml_ng::Value, key: &str, default: &str) -> String {
    value.get(key).and_then(|item| item.as_str()).filter(|item| !item.is_empty()).unwrap_or(default).to_string()
}

fn dns_bool(value: &serde_yaml_ng::Value, key: &str, default: bool) -> bool {
    value.get(key).and_then(|item| item.as_bool()).unwrap_or(default)
}

fn dns_list(value: &serde_yaml_ng::Value, key: &str) -> String {
    value.get(key).and_then(|item| item.as_sequence()).map(|seq| seq.iter().filter_map(|item| item.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

fn dns_policy(value: &serde_yaml_ng::Value) -> String {
    value.get("nameserver-policy").and_then(|item| item.as_mapping()).map(|map| {
        map.iter().map(|(domain, servers)| {
            let domain = domain.as_str().unwrap_or("");
            let servers = servers.as_sequence().map(|seq| seq.iter().filter_map(|item| item.as_str()).collect::<Vec<_>>().join(",")).unwrap_or_else(|| servers.as_str().unwrap_or("").to_string());
            format!("{domain}={servers}")
        }).collect::<Vec<_>>().join("; ")
    }).unwrap_or_default()
}

fn dns_hosts(value: &serde_yaml_ng::Value) -> String {
    value.as_mapping().map(|map| map.iter().filter_map(|(host, ip)| Some(format!("{}={}", host.as_str()?, ip.as_str()?))).collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

fn hotkey_combo(stroke: &Keystroke) -> Vec<String> {
    let mut keys = Vec::new();
    if stroke.modifiers.control { keys.push("Ctrl".into()); }
    if stroke.modifiers.alt { keys.push("Alt".into()); }
    if stroke.modifiers.shift { keys.push("Shift".into()); }
    if stroke.modifiers.platform { keys.push("Win".into()); }
    let raw = stroke.key.to_ascii_lowercase();
    let name = match raw.as_str() {
        "control" | "ctrl" | "alt" | "shift" | "meta" | "os" | "super" | "win" | "cmd" => String::new(),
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
    if !name.is_empty() { keys.push(name); }
    keys
}

fn is_hotkey_modifier(key: &str) -> bool {
    matches!(key, "Ctrl" | "Alt" | "Shift" | "Win")
}

use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, rgb, Context, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, MouseButton, ParentElement, SharedString, Window};

use crate::app::{VergeApp, set_input};
use crate::bridge::open_url;
use crate::model::*;
use crate::widgets::{card_bg, ink, line, muted, page_frame, section_card, setting_row};

impl VergeApp {
    pub(crate) fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = h_flex()
            .gap_2()
            .child(Button::new("doc").ghost().small().label(self.say("使用手册", "Manual")).on_click(|_, _, _| open_url("https://clash-verge-rev.github.io/index.html")))
            .child(Button::new("tg").ghost().small().label("Telegram").on_click(|_, _, _| open_url("https://t.me/clash_verge_re")))
            .child(Button::new("gh").ghost().small().label("GitHub").on_click(|_, _, _| open_url("https://github.com/clash-verge-rev/clash-verge-rev")));
        let panel = self.mark_text("settings-panel");
        let dns_confirm = self.mark_text("dns-confirm");
        let body = v_flex().w_full().gap_3().child(
            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .flex_wrap()
                .child(v_flex().w(px(460.)).flex_grow(1.).gap_3().child(self.system_settings(cx)).child(self.clash_settings(cx)))
                .child(v_flex().w(px(460.)).flex_grow(1.).gap_3().child(self.verge_settings(cx)).child(self.backup_settings(cx))),
        ).when(!panel.is_empty(), |this| this.child(self.settings_panel(window, &panel, cx)))
            .when(!dns_confirm.is_empty(), |this| this.child(self.dns_confirm_dialog(&dns_confirm, cx)));
        page_frame(cx, self.say("设置", "Settings"), actions, body)
    }


    fn dns_confirm_dialog(&mut self, source: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let confirm = source.to_string();
        v_flex()
            .w_full()
            .gap_2()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(rgb(0xFF9F0A))
            .child(div().font_semibold().text_color(ink(cx)).child(self.say("是否开启 DNS 覆写？", "Turn on DNS override?")))
            .child(div().text_sm().text_color(muted(cx)).whitespace_normal().child(self.say(
                "当前订阅包含自定义 DNS 配置。开启 DNS 覆写可能覆盖这些配置，导致节点无法连接或部分网站无法访问。是否仍要开启？",
                "This profile includes its own DNS settings. Turning override on can replace them and break connections. Turn it on anyway?",
            )))
            .child(
                h_flex()
                    .gap_2()
                    .child(Button::new("dns-keep").small().ghost().label(self.say("保持关闭", "Keep off")).on_click(cx.listener(|this, _, _, cx| {
                        this.marks.remove("dns-confirm");
                        cx.notify();
                    })))
                    .child(Button::new("dns-anyway").small().primary().loading(self.busy("dns-override")).label(self.say("仍然开启", "Turn on anyway")).on_click(cx.listener(move |this, _, _, cx| {
                        this.request("dns-override", Cmd::SetDnsOverride { enabled: true, confirmation: confirm.clone() });
                        cx.notify();
                    }))),
            )
            .into_any_element()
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
                    self.hold("tun", Switch::new("set-tun").checked(verge.tun).disabled(self.busy("tun")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("tun", Cmd::SetTun(*on));
                        cx.notify();
                    }))), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("接管系统所有流量。启用时通常不需要再打开系统代理。", "Takes over all system traffic.")))
                .child(setting_row(
                    self.say("系统代理", "System proxy"),
                    self.hold("sysproxy", Switch::new("set-proxy").checked(verge.system_proxy).disabled(self.busy("sysproxy")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("sysproxy", Cmd::SetSystemProxy(*on));
                        cx.notify();
                    }))), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("修改操作系统的代理设置。开启失败时，可以在系统设置里手动修改。", "Changes the operating system proxy.")))
                .child(setting_row(
                    self.say("开机自启", "Launch at login"),
                    self.hold("autolaunch", Switch::new("set-launch").checked(verge.auto_launch).disabled(self.busy("autolaunch")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("autolaunch", Cmd::SetAutoLaunch(*on));
                        cx.notify();
                    }))), cx))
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
                        .child(Button::new("install-service").loading(self.busy("service")).small().primary().label(self.say("安装服务", "Install service")).on_click(cx.listener(|this, _, _, cx| {
                            this.request("service", Cmd::InstallService);
                            cx.notify();
                        })))
                        .child(Button::new("uninstall-service").loading(self.busy("service")).small().ghost().label(self.say("卸载服务", "Remove service")).on_click(cx.listener(|this, _, _, cx| {
                            this.request("service", Cmd::UninstallService);
                            cx.notify();
                        })))
                        .child(Button::new("reinstall-service").loading(self.busy("service")).small().ghost().label(self.say("重新安装服务", "Reinstall service")).on_click(cx.listener(|this, _, _, cx| {
                            this.request("service", Cmd::ReinstallService);
                            cx.notify();
                        })))
                        .child(Button::new("repair-service").loading(self.busy("service")).small().ghost().label(self.say("修复服务", "Repair service")).on_click(cx.listener(|this, _, _, cx| {
                            this.request("service", Cmd::RepairService);
                            cx.notify();
                        })))
                        .child(Button::new("sidecar-service").loading(self.busy("service")).small().ghost().label(self.say("继续使用 Sidecar", "Continue with Sidecar")).on_click(cx.listener(|this, _, _, cx| {
                            this.request("service", Cmd::ContinueSidecar);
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
                    self.hold("allow-lan", Switch::new("allow-lan").checked(verge.allow_lan).disabled(self.busy("allow-lan")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("allow-lan", Cmd::SetAllowLan(*on));
                        cx.notify();
                    }))), cx))
                .child(setting_row(
                    self.say("DNS 覆写", "DNS override"),
                    h_flex().gap_2().items_center().child({
                        let dns_on = self.snap.profiles.iter().find(|item| item.current).map(|item| verge.dns_request(&item.uid).0).unwrap_or(false);
                        let locked = self.snap.profiles.iter().all(|item| !item.current) || !self.mark_text("dns-confirm").is_empty();
                        Switch::new("dns-override").checked(dns_on).disabled(locked).on_change(cx.listener(|this, on, _, cx| {
                            if *on {
                                this.request("dns-override", Cmd::SetDnsOverride { enabled: true, confirmation: String::new() });
                            } else {
                                this.marks.remove("dns-confirm");
                                this.request("dns-override", Cmd::SetDnsOverride { enabled: false, confirmation: String::new() });
                            }
                            cx.notify();
                        }))
                    }).child(self.open_panel("dns", cx)), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("DNS 覆写开关按订阅独立保存，仅对对应订阅生效。", "DNS override is saved separately for each profile.")))
                .child(setting_row(
                    "IPv6",
                    self.hold("ipv6", Switch::new("ipv6").checked(verge.ipv6).disabled(self.busy("ipv6")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("ipv6", Cmd::SetIpv6(*on));
                        cx.notify();
                    }))), cx))
                .child(setting_row(
                    self.say("统一延迟", "Unified delay"),
                    self.hold("unified-delay", Switch::new("unified-delay").checked(verge.unified_delay).disabled(self.busy("unified-delay")).on_change(cx.listener(|this, on, _, cx| {
                        this.request("unified-delay", Cmd::PatchClashBool { key: "unified-delay".into(), on: *on });
                        cx.notify();
                    }))), cx))
                .child(div().px(px(8.)).pt(px(6.)).text_xs().text_color(muted(cx)).child(self.say("日志等级", "Log level")))
                .child(h_flex().px(px(8.)).gap_1().flex_wrap().children(["debug", "info", "warning", "error", "silent"].into_iter().map(|item| {
                    let selected = level == item;
                    let item = item.to_string();
                    let mut button = Button::new(SharedString::from(format!("set-log-{item}"))).xsmall().loading(self.busy(&format!("log:{item}"))).label(item.clone());
                    button = if selected { button.primary() } else { button.ghost() };
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        this.request(format!("log:{item}"), Cmd::SetLogLevel(item.clone()));
                        cx.notify();
                    }))
                })))
                .child(setting_row(self.say("端口设置", "Ports"), self.open_panel("ports", cx), cx))
                .child(setting_row(self.say("外部控制器", "External controller"), self.open_panel("controller", cx), cx))
                .child(setting_row(self.say("网页界面", "Web UI"), self.open_panel("web", cx), cx))
                .child(setting_row(self.say("Clash 内核", "Clash core"), self.open_panel("core", cx), cx))
                .child(setting_row(self.say("网络接口", "Network interfaces"), self.open_panel("iface", cx), cx))
                .child(setting_row(self.say("更新地理数据", "Update Geo Data"), Button::new("update-geo").loading(self.busy("geo")).xsmall().ghost().label(self.say("更新", "Update")).on_click(cx.listener(|this, _, _, cx| {
                    this.request("geo", Cmd::UpdateGeo);
                    cx.notify();
                })), cx))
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
                .child(setting_row(self.say("主题设置", "Theme"), self.open_panel("theme", cx), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("托盘点击事件", "Tray click")))
                .child(self.text_choices(cx, "tray_event", &verge.tray_event, &[
                    ("tray-main", "显示主窗口", "main_window"),
                    ("tray-menu", "显示托盘菜单", "tray_menu"),
                    ("tray-proxy", "系统代理", "system_proxy"),
                    ("tray-tun", "虚拟网卡", "tun_mode"),
                    ("tray-none", "停用", "disable"),
                ]))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("复制环境变量", "Copy env")))
                .child(self.text_choices(cx, "env_type", &verge.env_type, &[
                    ("env-bash", "bash", "bash"),
                    ("env-cmd", "cmd", "cmd"),
                    ("env-ps", "powershell", "powershell"),
                    ("env-nu", "nushell", "nushell"),
                    ("env-fish", "fish", "fish"),
                ]))
                .child(h_flex().px(px(8.)).child(Button::new("copy-env").xsmall().ghost().label(self.say("复制", "Copy")).on_click(cx.listener(|this, _, _, cx| {
                    let text = this.clash_env_text();
                    this.copy_text(cx, &text);
                }))))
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
                    })).child(Button::new("browse-script").xsmall().ghost().label(self.say("浏览", "Browse")).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(path) = crate::bridge::pick_file(this.say("选择启动脚本", "Choose startup script")) {
                            this.send(Cmd::PatchVergeText { key: "startup_script".into(), value: path });
                        }
                        cx.notify();
                    }))).child(Button::new("clear-script").xsmall().ghost().label(self.say("清除", "Clear")).on_click(cx.listener(|this, _, _, cx| {
                        this.send(Cmd::PatchVergeText { key: "startup_script".into(), value: String::new() });
                        cx.notify();
                    }))), cx))
                .child(setting_row(self.say("轻量模式设置", "Lite mode settings"), self.open_panel("lite", cx), cx))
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
                    h_flex().gap_1().child(Button::new("check-update").loading(self.busy("check-update")).xsmall().ghost().label(self.say("检查", "Check")).on_click(cx.listener(|this, _, _, cx| {
                        this.request("check-update", Cmd::CheckUpdate);
                        cx.notify();
                    }))).when(!self.update_url.is_empty(), |row| {
                        let url = self.update_url.clone();
                        row.child(Button::new("open-release").xsmall().ghost().label(self.say("前往发布页", "Open release")).on_click(move |_, _, _| open_url(&url)))
                    }).when(!self.update_asset.is_empty(), |row| {
                        row.child(Button::new("download-update").xsmall().primary().loading(self.update_busy).label(self.say("下载并安装", "Download and install")).on_click(cx.listener(|this, _, _, cx| {
                            this.send(Cmd::DownloadUpdate);
                            cx.notify();
                        })))
                    }).when(self.update_busy, |row| {
                        row.child(Button::new("cancel-update").xsmall().ghost().label(self.say("取消下载", "Cancel download")).on_click(cx.listener(|this, _, _, cx| {
                            this.send(Cmd::CancelUpdate);
                            cx.notify();
                        })))
                    }), cx))
                .child(setting_row(
                    self.say("开发者工具", "Developer tools"),
                    Button::new("devtools").xsmall().ghost().label(self.say("打开", "Open")).on_click(cx.listener(|this, _, _, cx| {
                        this.toast(true, this.say("日志目录已打开", "Opened the log folder"));
                        this.send(Cmd::OpenDir(DirKind::Logs));
                        cx.notify();
                    })), cx))
                .child(setting_row(
                    self.say("自动进入轻量模式", "Auto lightweight mode"),
                    h_flex().gap_1().child(Switch::new("lite-auto").checked(self.snap.verge.auto_lightweight).on_change(cx.listener(|this, on, _, cx| {
                        this.send(Cmd::PatchVergeBool { key: "enable_auto_light_weight_mode".into(), on: *on });
                        cx.notify();
                    }))).child(Button::new("lite-mode").xsmall().ghost().label(self.say("立即进入", "Enter now")).on_click(|_, _, _| crate::tray::enter_lightweight())), cx))
                .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("关闭窗口后进入", "Enter after the window closes")))
                .child(self.number_choices(cx, "auto_light_weight_minutes", self.snap.verge.lightweight_minutes, &[("lite-5", "5 分钟", 5), ("lite-10", "10 分钟", 10), ("lite-30", "30 分钟", 30)]))
                .child(setting_row(
                    self.say("退出", "Quit"),
                    Button::new("quit-app").xsmall().danger().label(self.say("退出", "Quit")).on_click(cx.listener(|this, _, _, cx| { this.send(Cmd::Quit); cx.notify(); })), cx))
                .child(setting_row(
                    self.say("导出诊断", "Diagnostics"),
                    Button::new("diag").xsmall().ghost().label(self.say("导出", "Export")).on_click(cx.listener(|this, _, _, cx| {
                        let text = crate::bridge::diagnostic_text(this.snap.service_running, this.snap.core_ok, &this.snap.core_message);
                        this.copy_text(cx, &text);
                    })), cx))
                .child(setting_row(self.say("版本", "Version"), h_flex().gap_1().items_center().child(div().text_xs().child(format!("2.5.9 / {version}"))).child(Button::new("copy-version").xsmall().ghost().label(self.say("复制", "Copy")).on_click(cx.listener(|this, _, _, cx| this.copy_text(cx, "2.5.9")))), cx)), cx).into_any_element()
    }

    fn settings_panel(&mut self, window: &mut Window, id: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let title = match id {
            "ports" => self.say("端口设置", "Ports"),
            "dns" => self.say("DNS 配置", "DNS"),
            "controller" => self.say("外部控制器", "Controller"),
            "web" => self.say("网页界面", "Web UI"),
            "core" => self.say("Clash 内核", "Core"),
            "iface" => self.say("网络接口", "Network interfaces"),
            "geo" => self.say("地理数据", "Geo data"),
            "tunnels" => self.say("流量隧道", "Tunnels"),
            "theme" => self.say("主题设置", "Theme"),
            "layout" => self.say("界面设置", "Layout"),
            "misc" => self.say("杂项", "Misc"),
            "hotkey" => self.say("热键设置", "Hotkeys"),
            "backup" => self.say("备份设置", "Backup"),
            "lite" => self.say("轻量模式设置", "Lite Mode Settings"),
            _ => "",
        };
        let inner: gpui_kit::AnyElement = match id {
            "ports" => self.ports_panel(cx).into_any_element(),
            "controller" => self.controller_panel(cx).into_any_element(),
            "iface" => self.iface_panel(cx).into_any_element(),
            "web" => self.web_panel(cx).into_any_element(),
            "dns" => self.dns_panel(window, cx).into_any_element(),
            "core" => self.core_panel(cx).into_any_element(),
            "geo" => v_flex().gap_2().child(div().text_sm().text_color(muted(cx)).child(self.say("向内核请求更新地理数据。", "Ask the core to update geo data."))).child(Button::new("reload-geo").loading(self.busy("geo")).small().primary().label(self.say("更新地理数据", "Update geo data")).on_click(cx.listener(|this, _, _, cx| {
                this.request("geo", Cmd::UpdateGeo);
                cx.notify();
            }))).into_any_element(),
            "tunnels" => self.tunnels_panel(cx).into_any_element(),
            "theme" => self.theme_panel(window, cx).into_any_element(),
            "layout" => self.layout_panel(cx).into_any_element(),
            "misc" => self.misc_panel(cx).into_any_element(),
            "hotkey" => self.hotkey_panel(cx).into_any_element(),
            "backup" => self.backup_panel(cx).into_any_element(),
            "lite" => self.lite_panel(cx).into_any_element(),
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
            .child(setting_row(self.say("收起侧边导航栏", "Collapse navigation bar"), Switch::new("collapse-nav").checked(verge.collapse_navbar).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::SetCollapse(*on));
                cx.notify();
            })), cx))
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
            .child(div().px(px(8.)).pt(px(8.)).text_xs().text_color(muted(cx)).child(self.say("托盘代理组显示", "Tray proxy groups")))
            .child(self.text_choices(cx, "tray_proxy_groups_display_mode", &verge.tray_groups_mode, &[("tray-g-default", "子菜单", "default"), ("tray-g-inline", "一级菜单", "inline"), ("tray-g-off", "关闭", "disable")]))
            .child(setting_row(self.say("出站模式显示在一级菜单", "Outbound modes on the top menu"), Switch::new("tray-inline-mode").checked(verge.tray_inline_outbound).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "tray_inline_outbound_modes".into(), on: *on });
                cx.notify();
            })), cx))
            .child(self.tray_icon_button(cx, "common", "常规托盘图标", "Normal tray icon", verge.common_tray_icon))
            .child(self.tray_icon_button(cx, "sysproxy", "系统代理托盘图标", "System proxy tray icon", verge.sysproxy_tray_icon))
            .child(self.tray_icon_button(cx, "tun", "TUN 模式托盘图标", "TUN tray icon", verge.tun_tray_icon))
            .child(div().px(px(8.)).pt(px(8.)).text_xs().text_color(muted(cx)).child(self.say("代理组工具位置", "Proxy group tools")))
            .child(self.text_choices(cx, "proxy_group_tools_position", if verge.proxy_tools_left { "left" } else { "right" }, &[("tools-right", "右侧", "right"), ("tools-left", "左侧", "left")]))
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
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("应用日志等级", "App log level")))
            .child(self.text_choices(cx, "app_log_level", &verge.app_log_level, &[("log-silent", "silent", "silent"), ("log-error", "error", "error"), ("log-warn", "warn", "warn"), ("log-info", "info", "info"), ("log-debug", "debug", "debug"), ("log-trace", "trace", "trace")]))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("日志大小上限", "Log size limit")))
            .child(self.number_choices(cx, "app_log_max_size", verge.app_log_max_size, &[("log-64", "64 KiB", 64), ("log-128", "128 KiB", 128), ("log-256", "256 KiB", 256), ("log-512", "512 KiB", 512)]))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("日志文件数量", "Log file count")))
            .child(self.number_choices(cx, "app_log_max_count", verge.app_log_max_count, &[("logn-4", "4", 4), ("logn-8", "8", 8), ("logn-16", "16", 16)]))
            .child(setting_row(self.say("切换节点时关闭连接", "Close connections on change"), Switch::new("auto-close").checked(verge.auto_close_connection).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "auto_close_connection".into(), on: *on });
                cx.notify();
            })), cx))
            .child(setting_row(self.say("内置扩展脚本", "Builtin enhancement"), Switch::new("builtin-enhanced").checked(verge.enable_builtin_enhanced).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_builtin_enhanced".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("代理列数", "Proxy columns")))
            .child(self.number_choices(cx, "proxy_layout_column", if verge.proxy_layout_column == 0 { 6 } else { verge.proxy_layout_column as u64 }, &[("col-auto", "自动", 6), ("col-1", "1", 1), ("col-2", "2", 2), ("col-3", "3", 3), ("col-4", "4", 4), ("col-5", "5", 5)]))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("自动清理日志", "Auto log cleanup")))
            .child(self.number_choices(cx, "auto_log_clean", verge.auto_log_clean as u64, &[("clean-0", "不清理", 0), ("clean-1", "1 天", 1), ("clean-7", "7 天", 2), ("clean-30", "30 天", 3), ("clean-90", "90 天", 4)]))
            .child(setting_row(self.say("自动检测当前节点延迟", "Auto delay check"), Switch::new("auto-delay").checked(verge.enable_auto_delay).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_auto_delay_detection".into(), on: *on });
                cx.notify();
            })), cx))
            .child(self.number_choices(cx, "auto_delay_detection_interval_minutes", verge.auto_delay_minutes, &[("delay-m-5", "5 分钟", 5), ("delay-m-10", "10 分钟", 10), ("delay-m-30", "30 分钟", 30)]))
            .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("延迟测试超时", "Latency timeout")))
            .child(self.number_choices(cx, "default_latency_timeout", verge.latency_timeout, &[("lat-3", "3 秒", 3000), ("lat-5", "5 秒", 5000), ("lat-10", "10 秒", 10000)]))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("延迟测试链接", "Latency test URL")))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.latency_input).small())).child(Button::new("save-latency").loading(self.busy("latency-url")).small().ghost().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                this.request("latency-url", Cmd::SetLatencyUrl(this.latency_input.read(cx).value().to_string()));
                cx.notify();
            }))))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("系统代理绕过", "Proxy bypass")))
            .child(Input::new(&self.bypass_input).small())
            .child(Button::new("save-bypass").loading(self.busy("bypass")).small().ghost().label(self.say("保存绕过规则", "Save bypass")).on_click(cx.listener(|this, _, _, cx| {
                this.request("bypass", Cmd::SetBypass(this.bypass_input.read(cx).value().to_string()));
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
            .child(Button::new("save-webdav").loading(self.busy("webdav")).small().ghost().label(self.say("保存 WebDAV", "Save WebDAV")).on_click(cx.listener(|this, _, _, cx| {
                this.request("webdav", Cmd::SaveWebdav {
                    url: this.webdav_url.read(cx).value().to_string(),
                    user: this.webdav_user.read(cx).value().to_string(),
                    pass: this.webdav_pass.read(cx).value().to_string(),
                });
                cx.notify();
            })))
            .child(h_flex().gap_2().child(Button::new("create-backup").loading(self.busy("backup")).primary().small().label(self.say("创建本地备份", "Create local backup")).on_click(cx.listener(|this, _, _, cx| {
                this.request("backup", Cmd::CreateBackup);
                cx.notify();
            }))).child(Button::new("import-backup").loading(self.busy("backup-import")).small().ghost().label(self.say("导入备份", "Import backup")).on_click(cx.listener(|this, _, _, cx| {
                if let Some(path) = crate::bridge::pick_file(this.say("导入备份", "Import backup")) {
                    this.request("backup-import", Cmd::ImportBackup(path));
                }
                cx.notify();
            }))).child(Button::new("webdav-upload").loading(self.busy("webdav-upload")).small().ghost().label(self.say("上传 WebDAV", "Upload WebDAV")).on_click(cx.listener(|this, _, _, cx| {
                this.request("webdav-upload", Cmd::UploadWebdav);
                cx.notify();
            }))).child(Button::new("webdav-list").loading(self.busy("webdav-list")).small().ghost().label(self.say("刷新 WebDAV", "Refresh WebDAV")).on_click(cx.listener(|this, _, _, cx| {
                this.request("webdav-list", Cmd::ListWebdav);
                cx.notify();
            }))))
            .child(if self.webdav_files.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有 WebDAV 备份", "No WebDAV backups")).into_any_element()
            } else {
                v_flex().gap_1().children(self.webdav_files.clone().into_iter().map(|name| {
                    let restore = name.clone();
                    let delete = name.clone();
                    h_flex().justify_between().items_center().child(div().text_xs().child(name)).child(h_flex().gap_1()
                        .child(Button::new(SharedString::from(format!("webdav-restore-{restore}"))).loading(self.busy(&format!("webdav:{restore}"))).xsmall().ghost().label(self.say("恢复", "Restore")).on_click(cx.listener(move |this, _, _, cx| {
                            this.request(format!("webdav:{restore}"), Cmd::RestoreWebdav(restore.clone()));
                            cx.notify();
                        })))
                        .child(Button::new(SharedString::from(format!("webdav-del-{delete}"))).loading(self.busy(&format!("webdav-del:{delete}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            this.request(format!("webdav-del:{delete}"), Cmd::DeleteWebdav(delete.clone()));
                            cx.notify();
                        }))))
                })).into_any_element()
            })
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
                                .when(restore.to_ascii_lowercase().ends_with(".zip"), |row| {
                                    let export_name = restore.clone();
                                    let job = format!("backup-export:{export_name}");
                                    row.child(Button::new(SharedString::from(job.clone())).loading(self.busy(&job)).xsmall().ghost().label(self.say("导出", "Export")).on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(dest) = crate::bridge::pick_save(this.say("导出备份", "Export backup"), &export_name) {
                                            this.request(format!("backup-export:{export_name}"), Cmd::ExportBackup { name: export_name.clone(), dest });
                                        }
                                        cx.notify();
                                    })))
                                })
                                .child(Button::new(SharedString::from(format!("restore-{restore}"))).loading(self.busy(&format!("backup:{restore}"))).xsmall().ghost().label(self.say("恢复", "Restore")).on_click(cx.listener(move |this, _, _, cx| {
                                    this.request(format!("backup:{restore}"), Cmd::RestoreBackup(restore.clone()));
                                    cx.notify();
                                })))
                                .child(Button::new(SharedString::from(format!("backup-del-{delete}"))).loading(self.busy(&format!("backup-del:{delete}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                                    this.request(format!("backup-del:{delete}"), Cmd::DeleteBackup(delete.clone()));
                                    cx.notify();
                                }))),
                        )
                })).into_any_element()
            }).into_any_element()
    }

    fn lite_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_2()
            .child(setting_row(
                self.say("立即进入轻量模式", "Enter lightweight mode now"),
                Button::new("lite-enter-now").xsmall().primary().label(self.say("启用", "Enable")).on_click(|_, _, _| crate::tray::enter_lightweight()),
                cx,
            ))
            .child(setting_row(
                self.say("自动进入轻量模式", "Auto lightweight mode"),
                Switch::new("lite-auto-switch").checked(verge.auto_lightweight).on_change(cx.listener(|this, on, _, cx| {
                    this.send(Cmd::PatchVergeBool { key: "enable_auto_light_weight_mode".into(), on: *on });
                    cx.notify();
                })),
                cx,
            ))
            .when(verge.auto_lightweight, |this| {
                this.child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(self.say("自动进入轻量模式延迟", "Auto enter delay")))
                    .child(self.number_choices(cx, "auto_light_weight_minutes", verge.lightweight_minutes, &[
                        ("lite-5", "5 分钟", 5),
                        ("lite-10", "10 分钟", 10),
                        ("lite-30", "30 分钟", 30),
                        ("lite-60", "60 分钟", 60),
                    ]))
                    .child(div().px(px(8.)).text_xs().text_color(muted(cx)).child(if self.en() {
                        format!("Lite mode will activate {} minutes after the window closes.", verge.lightweight_minutes)
                    } else {
                        format!("关闭窗口后，轻量模式将在 {} 分钟后自动激活。", verge.lightweight_minutes)
                    }))
            })
            .into_any_element()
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
            .child(self.port_row("mixed", &self.port_input.clone(), cx))
            .child(setting_row(self.say("SOCKS 代理端口", "SOCKS"), self.hold("socks", Switch::new("socks-on").checked(verge.socks_enabled).disabled(self.busy("socks")).on_change(cx.listener(|this, on, _, cx| {
                let port = read_port(&this.socks_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.socks_port);
                this.request("socks", Cmd::SetSocks { port, enabled: *on });
                cx.notify();
            }))), cx))
            .child(self.port_row("socks", &self.socks_input.clone(), cx))
            .child(setting_row(self.say("HTTP(S) 代理端口", "HTTP"), self.hold("http", Switch::new("http-on").checked(verge.http_enabled).disabled(self.busy("http")).on_change(cx.listener(|this, on, _, cx| {
                let port = read_port(&this.http_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.http_port);
                this.request("http", Cmd::SetHttp { port, enabled: *on });
                cx.notify();
            }))), cx))
            .child(self.port_row("http", &self.http_input.clone(), cx))
            .when(cfg!(not(windows)), |this| {
                this.child(setting_row(self.say("Redir 透明代理端口", "Redir"), self.hold("redir", Switch::new("redir-on").checked(verge.redir_enabled).disabled(self.busy("redir")).on_change(cx.listener(|this, on, _, cx| {
                    let port = read_port(&this.redir_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.redir_port);
                    this.request("redir", Cmd::SetRedir { port, enabled: *on });
                    cx.notify();
                }))), cx)).child(self.port_row("redir", &self.redir_input.clone(), cx))
            })
            .when(cfg!(target_os = "linux"), |this| {
                this.child(setting_row(self.say("Tproxy 透明代理端口", "Tproxy"), self.hold("tproxy", Switch::new("tproxy-on").checked(verge.tproxy_enabled).disabled(self.busy("tproxy")).on_change(cx.listener(|this, on, _, cx| {
                    let port = read_port(&this.tproxy_input.read(cx).value().to_string()).unwrap_or(this.snap.verge.tproxy_port);
                    this.request("tproxy", Cmd::SetTproxy { port, enabled: *on });
                    cx.notify();
                }))), cx)).child(self.port_row("tproxy", &self.tproxy_input.clone(), cx))
            })
            .into_any_element()
    }

    fn web_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let saved = self.snap.verge.web_ui_set;
        let list = if saved { self.snap.verge.web_ui_list.clone() } else { default_web_uis() };
        let editing = self.mark_text("web-edit");
        let controller = self.snap.verge.controller.clone();
        let secret = self.snap.verge.secret.clone();
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(self.say("支持 %host、%port、%secret", "Supports %host, %port, %secret")))
            .child(if list.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有网页界面", "No dashboards")).into_any_element()
            } else {
                v_flex().gap_1().children(list.iter().enumerate().map(|(index, item)| {
                    let url = item.clone();
                    let controller = controller.clone();
                    let secret = secret.clone();
                    let index_edit = index.to_string();
                    h_flex().justify_between().items_center().gap_2()
                        .child(div().flex_1().text_xs().text_ellipsis().child(item.clone()))
                        .child(Button::new(SharedString::from(format!("web-open-{index}"))).xsmall().ghost().label(self.say("打开", "Open")).on_click(cx.listener(move |this, _, _, cx| {
                            match expand_web_ui(&url, &controller, &secret) {
                                Ok(opened) => open_url(&opened),
                                Err(error) => this.toast(false, error),
                            }
                            cx.notify();
                        })))
                        .child(Button::new(SharedString::from(format!("web-edit-{index}"))).xsmall().ghost().label(self.say("编辑", "Edit")).on_click(cx.listener(move |this, _, window, cx| {
                            let current = this.web_list(cx);
                            if let Some(value) = current.get(index) {
                                crate::app::set_input(&this.web_input, value, window, cx);
                                this.set_mark("web-edit", index_edit.clone());
                            }
                            cx.notify();
                        })))
                        .child(Button::new(SharedString::from(format!("web-del-{index}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let mut lines = this.web_list(cx);
                            if index < lines.len() { lines.remove(index); }
                            this.set_mark("web-edit", "");
                            this.send(Cmd::PatchVergeLines { key: "web_ui_list".into(), lines });
                            cx.notify();
                        })))
                })).into_any_element()
            })
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.web_input).small())).child(Button::new("web-add").small().ghost().label(if editing.is_empty() { self.say("添加", "Add") } else { self.say("保存", "Save") }).on_click(cx.listener(|this, _, window, cx| {
                let url = this.web_input.read(cx).value().trim().to_string();
                if url.is_empty() {
                    this.toast(false, this.say("请输入网页界面地址", "Enter a dashboard address"));
                } else {
                    let mut lines = this.web_list(cx);
                    let edit = this.mark_text("web-edit");
                    if let Ok(index) = edit.parse::<usize>() {
                        if index < lines.len() { lines[index] = url; } else { lines.push(url); }
                    } else if !lines.contains(&url) {
                        lines.push(url);
                    }
                    this.set_mark("web-edit", "");
                    crate::app::set_input(&this.web_input, "", window, cx);
                    this.send(Cmd::PatchVergeLines { key: "web_ui_list".into(), lines });
                }
                cx.notify();
            }))))
            .into_any_element()
    }

    fn web_list(&self, _cx: &gpui_kit::App) -> Vec<String> {
        if self.snap.verge.web_ui_set { self.snap.verge.web_ui_list.clone() } else { default_web_uis() }
    }

    fn hotkey_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let funcs = [
            ("clash_mode_rule", "规则模式", "Rule"),
            ("clash_mode_global", "全局模式", "Global"),
            ("clash_mode_direct", "直连模式", "Direct"),
            ("open_or_close_dashboard", "打开/关闭面板", "Dashboard"),
            ("toggle_system_proxy", "系统代理", "System proxy"),
            ("toggle_tun_mode", "TUN 模式", "TUN"),
            ("entry_lightweight_mode", "轻量模式", "Lite mode"),
            ("reactivate_profiles", "重新激活订阅", "Reactivate"),
        ];
        let current = if self.mark_text("hotkey-func").is_empty() { "toggle_system_proxy".to_string() } else { self.mark_text("hotkey-func") };
        v_flex()
            .gap_2()
            .child(setting_row(self.say("启用全局热键", "Global hotkeys"), Switch::new("global-hotkey").checked(verge.enable_global_hotkey).on_change(cx.listener(|this, on, _, cx| {
                this.send(Cmd::PatchVergeBool { key: "enable_global_hotkey".into(), on: *on });
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("功能", "Action")))
            .child(h_flex().gap_1().flex_wrap().children(funcs.into_iter().map(|(id, zh, en)| {
                let selected = crate::hotkey::canonical_hotkey(&current) == crate::hotkey::canonical_hotkey(id);
                let id = id.to_string();
                let mut button = Button::new(SharedString::from(format!("hk-fn-{id}"))).xsmall().label(self.say(zh, en));
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_mark("hotkey-func", id.clone());
                    cx.notify();
                }))
            })))
            .child(h_flex().gap_2().child(div().flex_1().child(self.hotkey_capture(cx))).child(Button::new("hk-add").small().primary().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, _, cx| {
                let marked = this.mark_text("hotkey-func");
                let func = crate::hotkey::canonical_hotkey(if marked.is_empty() { "toggle_system_proxy" } else { &marked }).unwrap_or("toggle_system_proxy").to_string();
                let key = if this.hotkey_keys.is_empty() { String::new() } else { this.hotkey_keys.join("+") };
                if key.is_empty() {
                    this.toast(false, this.say("请按下快捷键", "Press a shortcut"));
                } else {
                    let mut lines: Vec<String> = this.snap.verge.hotkeys.iter().filter(|item| crate::hotkey::canonical_hotkey(item.split(',').next().unwrap_or("")).unwrap_or("") != func).cloned().collect();
                    lines.push(format!("{func},{key}"));
                    this.hotkey_keys.clear();
                    this.set_mark("hotkey-rec", "0");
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
            .child(Button::new("tunnel-add").loading(self.busy("tunnels")).small().primary().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, _, cx| {
                let address = this.tunnel_addr.read(cx).value().trim().to_string();
                let target = this.tunnel_target.read(cx).value().trim().to_string();
                if address.is_empty() || target.is_empty() {
                    this.toast(false, this.say("请填写本地地址和目标地址", "Enter the local and target addresses"));
                } else {
                    let mut rows = this.snap.verge.tunnels.clone();
                    let network = { let net = this.mark_text("tunnel-net"); if net.is_empty() { "tcp".to_string() } else { net } };
                    rows.push(TunnelRow { network, address, target, proxy: this.tunnel_proxy.read(cx).value().trim().to_string() });
                    this.request("tunnels", Cmd::SaveTunnels(rows));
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
                        .child(Button::new(SharedString::from(format!("tunnel-del-{index}"))).loading(self.busy("tunnels")).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let mut rows = this.snap.verge.tunnels.clone();
                            if index < rows.len() { rows.remove(index); }
                            this.request("tunnels", Cmd::SaveTunnels(rows));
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
            .child(div().text_xs().text_color(muted(cx)).child(self.say("如果你不清楚这里的设置请不要修改，并保持 DNS 覆写关闭", "Leave DNS override off unless you know these settings.")))
            .child(h_flex().gap_2().child(Button::new("reset-dns").small().ghost().label(self.say("重置为默认值", "Reset to default")).on_click(cx.listener(|this, _, window, cx| {
                this.marks.remove("dns-ready");
                this.dns_inputs.clear();
                this.dns_flags.clear();
                this.snap.verge.dns_text = crate::store::default_dns_document();
                this.ensure_dns_form(window, cx);
                this.toast(true, this.say("已填入默认 DNS，请保存后生效", "Default DNS filled in. Save to apply it."));
                cx.notify();
            }))).child(Button::new("save-dns").loading(self.busy("dns")).small().primary().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                match this.dns_document(cx) {
                    Ok(body) => {
                        this.request("dns", Cmd::SaveDns(body));
                        this.marks.remove("dns-ready");
                        this.dns_inputs.clear();
                    }
                    Err(text) => this.toast(false, text),
                }
                cx.notify();
            }))))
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
            ("listen", dns_text(&dns, "listen", ":53")),
            ("fake-ip-range", dns_text(&dns, "fake-ip-range", "198.18.0.1/16")),
            ("fake-ip-range6", dns_text(&dns, "fake-ip-range6", "fdfe:dcba:9876::1/64")),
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
                    let fn_name = this.mark_text("hotkey-fn");
                    if !fn_name.is_empty() {
                        let combo = this.hotkey_keys.join("+");
                        let canonical = crate::hotkey::canonical_hotkey(&fn_name).unwrap_or(&fn_name).to_string();
                        let mut lines: Vec<String> = this.snap.verge.hotkeys.iter().filter(|item| {
                            item.split(',').next().and_then(|f| crate::hotkey::canonical_hotkey(f.trim())) != Some(&canonical)
                        }).cloned().collect();
                        lines.push(format!("{canonical},{combo}"));
                        this.send(Cmd::PatchVergeLines { key: "hotkeys".into(), lines });
                    }
                }
                cx.notify();
            }))
            .child(div().text_sm().child(shown))
            .into_any_element()
    }


    fn port_row(&mut self, kind: &str, input: &gpui_kit::Entity<gpui_kit::component::input::InputState>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let shown = input.clone();
        let random_input = input.clone();
        let save_input = input.clone();
        let kind_owned = kind.to_string();
        h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&shown).small()))
            .child(Button::new(SharedString::from(format!("rand-{kind}"))).small().ghost().label(self.say("随机", "Random")).on_click(cx.listener(move |_, _, window, cx| {
                set_input(&random_input, &random_port().to_string(), window, cx);
                cx.notify();
            })))
            .child(Button::new(SharedString::from(format!("save-{kind}"))).loading(self.busy(&format!("port-{kind}"))).small().primary().label(self.say("保存", "Save")).on_click(cx.listener(move |this, _, _, cx| {
                let text = save_input.read(cx).value().to_string();
                match read_port(&text) {
                    Some(port) => match kind_owned.as_str() {
                        "socks" => this.request(format!("port-{kind_owned}"), Cmd::SetSocks { port, enabled: this.snap.verge.socks_enabled }),
                        "http" => this.request(format!("port-{kind_owned}"), Cmd::SetHttp { port, enabled: this.snap.verge.http_enabled }),
                        "redir" => this.request(format!("port-{kind_owned}"), Cmd::SetRedir { port, enabled: this.snap.verge.redir_enabled }),
                        "tproxy" => this.request(format!("port-{kind_owned}"), Cmd::SetTproxy { port, enabled: this.snap.verge.tproxy_enabled }),
                        _ => this.request(format!("port-{kind_owned}"), Cmd::SetMixedPort(port)),
                    },
                    None => this.toast(false, this.say("请输入有效端口", "Enter a valid port")),
                }
                cx.notify();
            })))
            .into_any_element()
    }

    fn controller_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        let origins = verge.cors_origins.clone();
        v_flex()
            .gap_2()
            .child(setting_row(
                self.say("启用外部控制器", "Enable external controller"),
                Switch::new("ext-controller").checked(self.controller_enabled()).on_change(cx.listener(|this, on, _, cx| {
                    this.set_mark("controller-ready", "1");
                    this.set_mark("controller-on", if *on { "1" } else { "0" });
                    cx.notify();
                })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("外部控制器监听地址", "Controller address")))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.controller_input).small())).child(Button::new("copy-controller").xsmall().ghost().label(self.say("复制", "Copy")).on_click(cx.listener(|this, _, _, cx| {
                let text = this.controller_input.read(cx).value().to_string();
                this.copy_text(cx, &text);
            }))))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("API 访问密钥", "API secret")))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.secret_input).small())).child(Button::new("copy-secret").xsmall().ghost().label(self.say("复制", "Copy")).on_click(cx.listener(|this, _, _, cx| {
                let text = this.secret_input.read(cx).value().to_string();
                this.copy_text(cx, &text);
            }))))
            .child(Button::new("save-controller").loading(self.busy("controller")).small().primary().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
                let address = this.controller_input.read(cx).value().trim().to_string();
                let secret = this.secret_input.read(cx).value().trim().to_string();
                this.request("controller", Cmd::SetController { address, secret, enabled: this.controller_enabled() });
                cx.notify();
            })))
            .child(div().pt(px(8.)).text_sm().font_semibold().child(self.say("外部控制跨域设置", "External controller CORS")))
            .child(setting_row(self.say("允许专用网络访问", "Allow private network"), Switch::new("cors-private").checked(self.marked("cors-private") || (!self.marked("cors-ready") && verge.cors_private)).on_change(cx.listener(|this, on, _, cx| {
                this.set_mark("cors-ready", "1");
                this.set_mark("cors-private", if *on { "1" } else { "0" });
                cx.notify();
            })), cx))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("允许的来源", "Allowed origins")))
            .child(if origins.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("还没有来源", "No origins")).into_any_element()
            } else {
                v_flex().gap_1().children(origins.iter().enumerate().map(|(index, origin)| {
                    let origin = origin.clone();
                    h_flex().justify_between().items_center().gap_2()
                        .child(div().flex_1().text_xs().child(origin.clone()))
                        .child(Button::new(SharedString::from(format!("cors-del-{index}"))).xsmall().danger().label(self.say("删除", "Delete")).on_click(cx.listener(move |this, _, _, cx| {
                            let origins: Vec<String> = this.snap.verge.cors_origins.iter().filter(|item| *item != &origin).cloned().collect();
                            this.request("cors", Cmd::SaveCors { private_network: this.cors_private(), origins });
                            cx.notify();
                        })))
                })).into_any_element()
            })
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&self.cors_input).small())).child(Button::new("cors-add").small().ghost().label(self.say("添加", "Add")).on_click(cx.listener(|this, _, window, cx| {
                let origin = this.cors_input.read(cx).value().trim().to_string();
                if origin.is_empty() || !(origin.starts_with("http://") || origin.starts_with("https://") || origin == "*") {
                    this.toast(false, this.say("请输入有效的网址", "Enter a valid URL"));
                } else {
                    let mut origins = this.snap.verge.cors_origins.clone();
                    if !origins.iter().any(|item| item == &origin) { origins.push(origin); }
                    set_input(&this.cors_input, "", window, cx);
                    this.request("cors", Cmd::SaveCors { private_network: this.cors_private(), origins });
                }
                cx.notify();
            }))))
            .into_any_element()
    }

    fn controller_enabled(&self) -> bool {
        if self.marked("controller-ready") { self.marked("controller-on") } else { self.snap.verge.enable_external_controller }
    }

    fn cors_private(&self) -> bool {
        if self.marked("cors-ready") { self.marked("cors-private") } else { self.snap.verge.cors_private }
    }

    fn theme_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_theme_form(window, cx);
        let fields = [
            ("primary_color", "主要颜色", "Primary"),
            ("secondary_color", "次要颜色", "Secondary"),
            ("primary_text", "文本主要颜色", "Primary text"),
            ("secondary_text", "文本次要颜色", "Secondary text"),
            ("info_color", "信息颜色", "Info"),
            ("warning_color", "警告颜色", "Warning"),
            ("error_color", "错误颜色", "Error"),
            ("success_color", "成功颜色", "Success"),
            ("font_family", "字体系列", "Font"),
        ];
        let mut column = v_flex().gap_2();
        for (key, zh, en) in fields {
            let Some(input) = self.theme_inputs.get(key).cloned() else { continue };
            column = column.child(div().text_xs().text_color(muted(cx)).child(self.say(zh, en))).child(Input::new(&input).small());
        }
        if let Some(css) = self.theme_css.clone() {
            column = column
                .child(div().text_xs().text_color(muted(cx)).child(self.say("CSS 注入", "CSS")))
                .child(Textarea::new(&css).h(px(120.)));
        }
        column.child(Button::new("save-theme").loading(self.busy("theme")).small().primary().label(self.say("保存", "Save")).on_click(cx.listener(|this, _, _, cx| {
            let read = |key: &str| this.theme_inputs.get(key).map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default();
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
                css_injection: this.theme_css.as_ref().map(|input| input.read(cx).value().to_string()).unwrap_or_default(),
            };
            this.request("theme", Cmd::SaveTheme(theme));
            cx.notify();
        }))).into_any_element()
    }

    fn ensure_theme_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("theme-ready") { return; }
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
                let mut state = gpui_kit::component::input::InputState::new(window, cx);
                state.set_value(value, window, cx);
                state
            });
            self.theme_inputs.insert(key.to_string(), input);
        }
        let css = theme.css_injection;
        self.theme_css = Some(cx.new(|cx| {
            let mut state = gpui_kit::component::input::TextareaState::new(window, cx);
            state.set_value(css, window, cx);
            state
        }));
        self.set_mark("theme-ready", "1");
    }

    fn core_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let verge = self.snap.verge.clone();
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(format!("{} {}", self.say("当前内核：", "Current core:"), verge.clash_core)))
            .child(self.text_choices(cx, "clash_core", &verge.clash_core, &[
                ("core-release", "Mihomo (正式版)", "verge-mihomo"),
                ("core-alpha", "Mihomo Alpha (预览版)", "verge-mihomo-alpha"),
            ]))
            .child(h_flex().gap_2()
                .child(Button::new("upgrade-core").loading(self.busy("upgrade")).small().primary().label(self.say("升级内核", "Upgrade core")).on_click(cx.listener(|this, _, _, cx| {
                    this.request("upgrade", Cmd::UpgradeCore);
                    cx.notify();
                })))
                .child(Button::new("restart-core").loading(self.busy("core-restart")).small().ghost().label(self.say("重启内核", "Restart core")).on_click(cx.listener(|this, _, _, cx| {
                    this.request("core-restart", Cmd::RestartCore);
                    cx.notify();
                })))
                .when(cfg!(windows), |this| this.child(Button::new("open-uwp").loading(self.busy("uwp")).small().ghost().label(self.say("UWP 工具", "UWP tool")).on_click(cx.listener(|this, _, _, cx| {
                    this.request("uwp", Cmd::OpenUwp);
                    cx.notify();
                })))))
            .into_any_element()
    }

    fn iface_panel(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if !self.marked("iface-asked") {
            self.set_mark("iface-asked", "1");
            self.send(Cmd::ListIfaces);
        }
        let v6 = self.iface_v6;
        let rows = self.ifaces.clone();
        v_flex()
            .gap_2()
            .child(h_flex().justify_between().items_center()
                .child(Button::new("iface-family").xsmall().ghost().label(if v6 { "IPv4" } else { "IPv6" }).on_click(cx.listener(|this, _, _, cx| {
                    this.iface_v6 = !this.iface_v6;
                    cx.notify();
                })))
                .child(Button::new("iface-refresh").xsmall().ghost().label(self.say("刷新", "Refresh")).on_click(cx.listener(|this, _, _, cx| {
                    this.send(Cmd::ListIfaces);
                    cx.notify();
                }))))
            .child(if rows.is_empty() {
                div().text_xs().text_color(muted(cx)).child(self.say("暂无网络接口", "No network interfaces")).into_any_element()
            } else {
                let mut cards = Vec::new();
                let ip_label = self.say("IP 地址", "IP address").to_string();
                let mac_label = self.say("MAC 地址", "MAC address").to_string();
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
                    cards.push(v_flex().gap_1().child(div().text_sm().font_semibold().child(row.name.clone())).children(lines).into_any_element());
                }
                v_flex().gap_2().children(cards).into_any_element()
            })
            .into_any_element()
    }

    fn iface_line(&mut self, cx: &mut Context<Self>, id: &str, label: &str, value: &str) -> gpui_kit::AnyElement {
        let value_owned = value.to_string();
        let copy_value = value_owned.clone();
        let id = id.to_string();
        h_flex().justify_between().items_center().gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(label.to_string()))
            .child(h_flex().gap_1().items_center()
                .child(div().text_xs().child(value_owned))
                .child(Button::new(SharedString::from(format!("copy-iface-{id}"))).xsmall().ghost().label(self.say("复制", "Copy")).on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_text(cx, &copy_value);
                }))))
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
        let ip = if verge.proxy_host.trim().is_empty() { "127.0.0.1" } else { verge.proxy_host.trim() };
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


    fn tray_icon_button(&mut self, cx: &mut Context<Self>, kind: &str, zh: &str, en: &str, enabled: bool) -> gpui_kit::AnyElement {
        let kind_owned = kind.to_string();
        let key = match kind {
            "sysproxy" => "sysproxy_tray_icon",
            "tun" => "tun_tray_icon",
            _ => "common_tray_icon",
        }.to_string();
        let label = if enabled { self.say("清除", "Clear") } else { self.say("浏览", "Browse") };
        setting_row(self.say(zh, en), Button::new(SharedString::from(format!("tray-icon-{kind_owned}"))).xsmall().ghost().label(label).on_click(cx.listener(move |this, _, _, cx| {
            if enabled {
                this.send(Cmd::PatchVergeBool { key: key.clone(), on: false });
            } else if let Some(path) = crate::bridge::pick_file(this.say("选择托盘图标", "Choose a tray icon")) {
                match crate::tray::install_custom_icon(&kind_owned, &path) {
                    Ok(()) => this.send(Cmd::PatchVergeBool { key: key.clone(), on: true }),
                    Err(error) => this.toast(false, error),
                }
            }
            cx.notify();
        })), cx)
    }
}

fn dir_button(id: &str, kind: DirKind, cx: &mut Context<VergeApp>) -> gpui_kit::AnyElement {
    Button::new(SharedString::from(id.to_string())).xsmall().ghost().label("打开").on_click(cx.listener(move |this, _, _, cx| {
        this.send(Cmd::OpenDir(kind));
        cx.notify();
    })).into_any_element()
}
fn random_port() -> u16 {
    let tick = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|item| item.subsec_nanos()).unwrap_or(1);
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

fn hotkey_label(func: &str) -> &str {
    match crate::hotkey::canonical_hotkey(func).unwrap_or(func) {
        "clash_mode_rule" => "规则模式",
        "clash_mode_global" => "全局模式",
        "clash_mode_direct" => "直连模式",
        "open_or_close_dashboard" => "打开/关闭面板",
        "toggle_system_proxy" => "系统代理",
        "toggle_tun_mode" => "TUN 模式",
        "entry_lightweight_mode" => "轻量模式",
        "reactivate_profiles" => "重新激活订阅",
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


fn default_web_uis() -> Vec<String> {
    vec![
        "https://metacubex.github.io/metacubexd/#/setup?http=true&hostname=%host&port=%port&secret=%secret".into(),
        "https://yacd.metacubex.one/?hostname=%host&port=%port&secret=%secret".into(),
        "https://board.zash.run.place/#/setup?http=true&hostname=%host&port=%port&secret=%secret".into(),
    ]
}

fn expand_web_ui(template: &str, controller: &str, secret: &str) -> Result<String, String> {
    let mut url = template.trim().replace("%host", "127.0.0.1");
    if url.contains("%port") || url.contains("%secret") {
        let controller = controller.trim();
        if controller.is_empty() {
            return Err("内核连接信息暂不可用".into());
        }
        let Some((_, port)) = controller.split_once(':') else {
            return Err(format!("内核服务地址“{controller}”无效"));
        };
        let port = port.trim();
        if port.is_empty() {
            return Err(format!("内核服务地址“{controller}”无效"));
        }
        url = url.replace("%port", port);
        url = url.replace("%secret", &encode_uri_component(secret));
    }
    Ok(url)
}

fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')');
        if keep { out.push(*byte as char); } else { out.push_str(&format!("%{byte:02X}")); }
    }
    out
}

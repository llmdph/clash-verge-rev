use std::time::{SystemTime, UNIX_EPOCH};

use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement as _, Window, div, px, relative, rgb,
};

use crate::app::{VergeApp, set_input};
use crate::bridge::open_url;
use crate::model::*;
use qrcode::QrCode;
use crate::widgets::{accent, bytes, card_bg, ink, line, muted, page_frame, stamp};

const DEFAULT_SCRIPT: &str =
    "// Define main function (script entry)\n\nfunction main(config, profileName) {\n  return config;\n}\n";

impl VergeApp {
    pub(crate) fn profiles_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let batch = self.marked("profile-batch");
        let actions = self.profile_actions(batch, cx);
        let mut body = v_flex().w_full().gap_3().child(self.import_bar(cx));
        if self.marked("profile-new") {
            body = body.child(self.create_form(cx));
        }
        let remote = self.profile_section("remote", false, cx);
        let local = self.profile_section("local", false, cx);
        if remote.is_none() && local.is_none() {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted(cx))
                    .child(self.say("点击导入订阅", "Click to import subscription")),
            );
        }
        body = body.children(remote).children(local);
        body = body
            .child(div().w_full().h(px(1.)).bg(line(cx)))
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .items_start()
                    .child(self.global_card("Merge", cx))
                    .child(self.global_card("Script", cx)),
            );
        div().relative().w_full().h_full().child(page_frame(cx, self.say("订阅", "Profiles"), actions, body)).when(self.marked("script-console"), |this| this.child(self.script_console(cx))).when(!self.mark_text("profile-dialog").is_empty(), |this| this.child(self.profile_dialog(cx)))
    }

    fn script_console(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let logs = self.snap.script_logs.get("Script").cloned().unwrap_or_default();
        let rows = if logs.is_empty() {
            div().text_sm().text_color(muted(cx)).child(self.say("还没有输出", "No output")).into_any_element()
        } else {
            v_flex().gap_1().children(logs.into_iter().enumerate().map(|(index, (level, text))| {
                let bad = level == "error" || level == "exception";
                h_flex().gap_2().items_start().child(
                    div().px(px(6.)).rounded(px(4.)).text_xs().text_color(if bad { rgb(0xFF453A).into() } else { muted(cx) }).child(level),
                ).child(div().flex_1().text_xs().text_color(ink(cx)).child(text).id(SharedString::from(format!("console-{index}"))))
            })).into_any_element()
        };
        div().absolute().inset_0().bg(rgb(0x000000).opacity(0.45)).items_center().justify_center().child(
            v_flex().w(px(560.)).max_h(px(460.)).bg(card_bg(cx)).rounded(px(12.)).p(px(14.)).gap_2()
                .child(h_flex().justify_between().items_center()
                    .child(div().font_semibold().child(self.say("脚本控制台输出", "Script output")))
                    .child(Button::new("close-console").ghost().small().label(self.say("关闭", "Close")).on_click(cx.listener(|this, _, _, cx| {
                        this.set_mark("script-console", "0");
                        cx.notify();
                    }))))
                .child(div().w_full().max_h(px(360.)).overflow_y_scrollbar().id("script-console").child(rows)),
        ).into_any_element()
    }

    fn profile_actions(&mut self, batch: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selectable = self.selectable_profiles();
        let selected = selectable
            .iter()
            .filter(|item| self.marked(&format!("sel-{}", item.uid)))
            .count();
        let all = !selectable.is_empty() && selected == selectable.len();
        let mut actions = h_flex().gap_2().items_center().flex_wrap();
        if !batch {
            actions = actions
                .child(
                    Button::new("profile-batch")
                        .ghost()
                        .small()
                        .label(self.say("批量操作", "Batch Operations"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_selection();
                            this.set_mark("profile-batch", "1");
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("update-all")
                        .ghost()
                        .small()
                        .loading(self.busy("profile-update-all"))
                        .label(self.say("更新所有订阅", "Update All Profiles"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let extra = this.snap.profiles.iter().filter(|item| item.kind == "remote" && !item.url.is_empty()).map(|item| format!("profile:{}", item.uid)).collect::<Vec<_>>();
                            this.request_with("profile-update-all".to_string(), extra, Cmd::UpdateAllProfiles);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("view-runtime")
                        .ghost()
                        .small()
                        .loading(self.busy("viewer"))
                        .label(self.say("查看运行时订阅", "View Runtime Config"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_mark("profile-editor", "");
                            this.marks.remove("editor-ready");
                            this.marks.remove("editor-source");
                            this.request("viewer", Cmd::ViewRuntime);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("reactivate")
                        .ghost()
                        .small()
                        .loading(self.busy("reload"))
                        .label(self.say("重新激活订阅", "Reactivate Profiles"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.request("reload", Cmd::ReloadRuntime);
                            cx.notify();
                        })),
                );
            return actions;
        }
        let select_label = if all {
            self.say("取消全选", "Deselect All")
        } else {
            self.say("全选", "Select All")
        };
        actions
            .child(
                Button::new("select-all")
                    .xsmall()
                    .ghost()
                    .label(select_label)
                    .disabled(selectable.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        let ids: Vec<_> = this.selectable_profiles().into_iter().map(|item| item.uid).collect();
                        let clear = !ids.is_empty() && ids.iter().all(|uid| this.marked(&format!("sel-{uid}")));
                        if clear {
                            this.clear_selection();
                        } else {
                            for uid in ids {
                                this.set_mark(format!("sel-{uid}"), "1");
                            }
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("delete-selected")
                    .xsmall()
                    .danger()
                    .disabled(selected == 0)
                    .label(self.say("删除选中订阅", "Delete Selected Profiles"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let picked = this
                            .selectable_profiles()
                            .into_iter()
                            .filter(|item| this.marked(&format!("sel-{}", item.uid)))
                            .map(|item| (item.uid, item.current))
                            .collect::<Vec<_>>();
                        let reload = picked.iter().any(|(_, on)| *on);
                        for (uid, _) in picked {
                            this.request(format!("profile:{uid}"), Cmd::DeleteProfile(uid));
                        }
                        if reload {
                            this.request("reload", Cmd::ReloadRuntime);
                        }
                        this.clear_selection();
                        this.set_mark("profile-batch", "0");
                        this.toast(
                            true,
                            this.say("选中的订阅已成功删除", "Selected profiles deleted successfully"),
                        );
                        cx.notify();
                    })),
            )
            .child(
                Button::new("batch-done")
                    .xsmall()
                    .ghost()
                    .label(self.say("完成", "Done"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clear_selection();
                        this.set_mark("profile-batch", "0");
                        cx.notify();
                    })),
            )
            .child(div().text_xs().text_color(muted(cx)).child(format!(
                "{} {selected} {}",
                self.say("已选中", "Selected"),
                self.say("项目", "items")
            )))
    }

    fn import_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let value = self.import_input.read(cx).value().to_string();
        let empty = value.trim().is_empty();
        let side = if empty {
            Button::new("paste-url")
                .xsmall()
                .ghost()
                .label(self.say("粘贴", "Paste"))
                .on_click(cx.listener(|this, _, window, cx| {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let text = text.trim().to_string();
                        if !text.is_empty() {
                            set_input(&this.import_input, &text, window, cx);
                        }
                    }
                    cx.notify();
                }))
                .into_any_element()
        } else {
            Button::new("clear-url")
                .xsmall()
                .ghost()
                .label(self.say("清除", "Clear"))
                .on_click(cx.listener(|this, _, window, cx| {
                    set_input(&this.import_input, "", window, cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        let open = self.marked("profile-new");
        let mut create = Button::new("profile-new").small().label(self.say("新建", "New"));
        create = if open { create.primary() } else { create.ghost() };
        h_flex()
            .gap_2()
            .items_center()
            .child(div().flex_1().child(Input::new(&self.import_input).small()))
            .child(side)
            .child(
                Button::new("import-profile")
                    .primary()
                    .small()
                    .disabled(empty)
                    .loading(self.busy("profile-import"))
                    .label(self.say("导入", "Import"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let text = this.import_input.read(cx).value().to_string();
                        this.import_source(text);
                        cx.notify();
                    })),
            )
            .child(create.on_click(cx.listener(|this, _, window, cx| {
                let open = this.marked("profile-new");
                this.set_mark("profile-new", if open { "0" } else { "1" });
                this.set_mark("profile-dialog", "");
                this.set_mark("rename-uid", "");
                if !open && this.mark_text("profile-kind").is_empty() {
                    this.set_mark("profile-kind", "remote");
                }
                if !open {
                    set_input(&this.name_input, "", window, cx);
                    this.name_draft.clear();
                }
                cx.notify();
            })))
    }

    fn create_form(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let kind = {
            let value = self.mark_text("profile-kind");
            if value.is_empty() { "remote".to_string() } else { value }
        };
        let url = self.import_input.read(cx).value().trim().to_string();
        let kinds = [
            ("remote", self.say("远程", "Remote")),
            ("local", self.say("本地", "Local")),
            ("merge", self.say("扩展覆写配置", "Extend Config")),
            ("script", self.say("扩展脚本", "Extend Script")),
        ];
        v_flex()
            .w_full()
            .gap_2()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(ink(cx))
                    .child(self.say("新建配置", "Create Profile")),
            )
            .child(div().text_xs().text_color(muted(cx)).child(self.say("类型", "Type")))
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .children(kinds.into_iter().map(|(id, label)| {
                        let selected = kind == id;
                        let id = id.to_string();
                        let mut button = Button::new(SharedString::from(format!("kind-{id}")))
                            .xsmall()
                            .label(label);
                        button = if selected { button.primary() } else { button.ghost() };
                        button.on_click(cx.listener(move |this, _, _, cx| {
                            this.set_mark("profile-kind", id.clone());
                            cx.notify();
                        }))
                    })),
            )
            .when(kind == "remote", |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(muted(cx))
                        .child(self.say("订阅链接", "Subscription URL")),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(ink(cx))
                        .text_ellipsis()
                        .child(if url.is_empty() { "—".to_string() } else { url }),
                )
            })
            .when(kind != "remote", |this| {
                this.child(div().text_xs().text_color(muted(cx)).child(self.say("名称", "Name")))
                    .child(Input::new(&self.name_input).small())
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("create-save")
                            .loading(self.busy("profile-create") || self.busy("profile-import"))
                            .small()
                            .primary()
                            .label(if kind == "remote" {
                                self.say("导入", "Import")
                            } else {
                                self.say("保存", "Save")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                let kind = {
                                    let value = this.mark_text("profile-kind");
                                    if value.is_empty() { "remote".to_string() } else { value }
                                };
                                if kind == "remote" {
                                    this.import_source(this.import_input.read(cx).value().to_string());
                                } else {
                                    let typed = this.name_input.read(cx).value().trim().to_string();
                                    let name = if typed.is_empty() {
                                        this.kind_heading(&kind).to_string()
                                    } else {
                                        typed
                                    };
                                    this.request("profile-create", Cmd::CreateProfile { kind, name });
                                    this.set_mark("profile-new", "0");
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("create-cancel")
                            .small()
                            .ghost()
                            .label(self.say("取消", "Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_mark("profile-new", "0");
                                cx.notify();
                            })),
                    ),
            )
    }

    fn profile_section(&mut self, kind: &str, always: bool, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let items = self.profiles_of_kind(kind);
        if items.is_empty() && !always {
            return None;
        }
        let heading = self.kind_heading(kind).to_string();
        let title = if items.is_empty() {
            heading
        } else {
            format!("{heading}  {}", items.len())
        };
        let cards: Vec<_> = if items.is_empty() {
            vec![self.extension_placeholder(kind, cx).into_any_element()]
        } else {
            items
                .into_iter()
                .map(|item| self.profile_row(item, cx).into_any_element())
                .collect()
        };
        Some(
            v_flex()
                .w_full()
                .gap_2()
                .child(div().text_sm().font_semibold().text_color(ink(cx)).child(title))
                .child(h_flex().w_full().flex_wrap().gap_3().items_start().children(cards))
                .into_any_element(),
        )
    }

    fn other_sections(&mut self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let known = ["remote", "local", "merge", "script", "groups", "rules", "proxies"];
        let mut kinds = Vec::new();
        for item in &self.snap.profiles {
            if !known.contains(&item.kind.as_str()) && !kinds.contains(&item.kind) {
                kinds.push(item.kind.clone());
            }
        }
        kinds
            .into_iter()
            .filter_map(|kind| self.profile_section(&kind, false, cx))
            .collect()
    }

    fn extension_placeholder(&mut self, kind: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let script = kind == "script";
        let title = if script {
            self.say("全局扩展脚本", "Global Extend Script")
        } else {
            self.say("全局扩展覆写配置", "Global Extend Config")
        };
        let hint = if script {
            self.say(
                "对所有订阅生效，接收全局扩展配置合并后的结果；后续的订阅扩展配置和订阅脚本仍可修改结果。",
                "Applies to all profiles, using the result of the global config merge. The profile config and profile script can still change the result.",
            )
        } else {
            self.say(
                "对所有订阅生效，在应用设置之后合并；后续的全局脚本、订阅扩展配置和订阅脚本仍可修改结果。",
                "Applies to all profiles, after app settings. The global script, profile config and profile script can still change the result.",
            )
        };
        let kind_owned = kind.to_string();
        let name = title.to_string();
        let chip = if script { "Script" } else { "Merge" };
        v_flex()
            .w(px(320.))
            .flex_grow(1.)
            .gap_2()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .child(self.card_heading(&name, chip, cx))
            .child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .whitespace_normal()
                    .child(hint.to_string()),
            )
            .child(
                Button::new(SharedString::from(format!("create-global-{kind_owned}")))
                    .loading(self.busy("profile-create"))
                    .xsmall()
                    .primary()
                    .label(self.say("新建", "New"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.request("profile-create", Cmd::CreateProfile {
                            kind: kind_owned.clone(),
                            name: name.clone(),
                        });
                        cx.notify();
                    })),
            )
    }


    fn open_text(&mut self, uid: &str, label: &str, hint: &str) {
        self.set_mark("profile-editor", "");
        self.marks.remove("editor-ready");
        self.marks.remove("editor-source");
        self.set_mark("viewer-label", label);
        self.set_mark("viewer-hint", hint);
        self.set_mark("profile-dialog", "");
        self.request("viewer", Cmd::ViewProfile(uid.to_string()));
    }

    fn open_chain(&mut self, parent: &str, kind: &str, label: &str, hint: &str) {
        let editor = match kind {
            "proxies" => "nodes",
            "groups" => "groups",
            "rules" => "rules",
            _ => "",
        };
        self.set_mark("profile-editor", editor);
        self.marks.remove("editor-ready");
        self.marks.remove("editor-source");
        self.set_mark("editor-bucket", "primary");
        self.set_mark("editor-index", "");
        self.set_mark("viewer-label", label);
        self.set_mark("viewer-hint", hint);
        self.set_mark("profile-dialog", "");
        self.request("viewer", Cmd::OpenLinked { parent: parent.to_string(), kind: kind.to_string() });
    }

    fn begin_info(&mut self, profile: &ProfileCard, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mark("profile-new", "0");
        self.set_mark("profile-dialog", "info");
        self.set_mark("dialog-uid", profile.uid.clone());
        set_input(&self.name_input, &profile.name, window, cx);
        set_input(&self.desc_input, &profile.desc, window, cx);
        set_input(&self.url_input, &profile.url, window, cx);
        set_input(&self.ua_input, &profile.option.user_agent, window, cx);
        let interval = if profile.option.update_interval == 0 { String::new() } else { profile.option.update_interval.to_string() };
        let timeout = if profile.option.timeout_seconds == 0 { String::new() } else { profile.option.timeout_seconds.to_string() };
        set_input(&self.interval_input, &interval, window, cx);
        set_input(&self.timeout_input, &timeout, window, cx);
        self.set_mark("form-with", if profile.option.with_proxy { "1" } else { "0" });
        self.set_mark("form-self", if profile.option.self_proxy { "1" } else { "0" });
        self.set_mark("form-cert", if profile.option.invalid_certs { "1" } else { "0" });
        self.set_mark("form-auto", if profile.option.allow_auto { "1" } else { "0" });
    }

    pub(crate) fn reset_script_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(body) = self.viewer_body.clone() else { return };
        body.update(cx, |state, cx| state.set_value(DEFAULT_SCRIPT.to_string(), window, cx));
    }

    fn profile_row(&mut self, profile: ProfileCard, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let uid = profile.uid.clone();
        let remote = profile.kind == "remote" || !profile.url.is_empty();
        let batch = self.marked("profile-batch");
        let picked = self.marked(&format!("sel-{uid}"));
        let selectable = profile.kind == "remote" || profile.kind == "local";
        let current = profile.current;
        let click_uid = uid.clone();
        let dbl_uid = uid.clone();
        let app = cx.entity();
        let menu_profile = profile.clone();
        let labels = menu_labels(self);
        let show_absolute = self.marked(&format!("ago-{uid}"));
        let border = if profile.current {
            rgb(0x0A84FF).into()
        } else {
            line(cx)
        };
        let host = host_of(&profile.url);
        let from_line = if host.is_empty() {
            String::new()
        } else {
            format!("{} {host}", self.say("来自", "From"))
        };
        let updated = if show_absolute {
            stamp(profile.updated)
        } else {
            ago(profile.updated, self.en())
        };
        let has_extra = profile.upload > 0 || profile.download > 0 || profile.total > 0 || profile.expire > 0;
        let traffic = format!(
            "{} / {}",
            bytes(profile.upload.saturating_add(profile.download)),
            bytes(profile.total)
        );
        let expire = if profile.expire > 0 {
            stamp(Some(profile.expire as i64))
        } else {
            "—".to_string()
        };
        let ratio = if profile.total == 0 {
            0.0
        } else {
            (profile.upload.saturating_add(profile.download) as f32 / profile.total as f32).clamp(0.0, 1.0)
        };
        let chip = match profile.kind.as_str() {
            "merge" => "Merge",
            "script" => "Script",
            _ => "",
        };
        let name = if profile.uid == "Merge" {
            self.say("全局扩展覆写配置", "Global Extend Config").to_string()
        } else if profile.uid == "Script" {
            self.say("全局扩展脚本", "Global Extend Script").to_string()
        } else {
            profile.name.clone()
        };
        let hint_text = self
            .extension_hint(&profile)
            .map(|(zh, en)| self.say(zh, en).to_string())
            .unwrap_or_default();
        let show_hint = !hint_text.is_empty() && profile.uid != "Merge" && profile.uid != "Script";

        v_flex()
            .id(SharedString::from(format!("profile-card-{uid}")))
            .on_click(cx.listener(move |this, _, _, cx| {
                if selectable && !current {
                    this.request(format!("profile:{click_uid}"), Cmd::ActivateProfile(click_uid.clone()));
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                if event.click_count == 2 && !selectable {
                    let hint = if dbl_uid == "Script" { "global-script" } else if dbl_uid == "Merge" { "global-merge" } else { "" };
                    let label = if this.en() { "Edit File" } else { "\u{7f16}\u{8f91}\u{6587}\u{4ef6}" };
                    this.open_text(&dbl_uid, label, hint);
                    cx.notify();
                }
            }))
            .w(px(320.))
            .flex_grow(1.)
            .gap_1()
            .p(px(12.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(border)
            .child(self.card_top(&profile, &name, chip, batch, picked, remote, cx))
            .when(remote, |this| {
                let uid = uid.clone();
                let updated = updated.clone();
                this.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(muted(cx))
                                .text_ellipsis()
                                .child(from_line.clone()),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("ago-{uid}")))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_mark(&format!("ago-{uid}"));
                                    cx.notify();
                                }))
                                .text_xs()
                                .text_color(muted(cx))
                                .child(updated),
                        ),
                )
            })
            .when(remote, |this| {
                let schedule = schedule_text(self, &profile);
                this.child(div().text_xs().text_color(muted(cx)).child(schedule))
            })
            .when(has_extra, |this| {
                this.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(muted(cx)).child(traffic.clone()))
                        .child(div().text_xs().text_color(muted(cx)).child(expire.clone())),
                )
            })
            .when(!has_extra && !remote, |this| {
                this.child(
                    div()
                        .w_full()
                        .text_xs()
                        .text_right()
                        .text_color(muted(cx))
                        .child(updated.clone()),
                )
            })
            .when(profile.total > 0, |this| {
                this.child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded(px(2.))
                        .overflow_hidden()
                        .bg(line(cx))
                        .child(div().h(px(4.)).w(relative(ratio)).bg(accent(cx))),
                )
            })
            .when(show_hint, |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(muted(cx))
                        .whitespace_normal()
                        .child(hint_text.clone()),
                )
            })
            .context_menu(move |menu, _, _| profile_context_menu(menu, app.clone(), menu_profile.clone(), batch, labels.clone()))
    }

    fn card_top(
        &mut self,
        profile: &ProfileCard,
        name: &str,
        chip: &str,
        batch: bool,
        picked: bool,
        remote: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let uid = profile.uid.clone();
        let selectable = profile.kind == "remote" || profile.kind == "local";
        h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .when(batch && selectable, |this| {
                let uid = uid.clone();
                this.child(
                    Switch::new(SharedString::from(format!("sel-{uid}")))
                        .checked(picked)
                        .on_change(cx.listener(move |this, checked, _, cx| {
                            cx.stop_propagation();
                            this.set_mark(format!("sel-{uid}"), if *checked { "1" } else { "0" });
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(18.))
                    .font_semibold()
                    .text_color(ink(cx))
                    .text_ellipsis()
                    .child(name.to_string()),
            )
            .when(self.busy(&format!("profile:{uid}")), |this| this.child(crate::widgets::spin()))
            .when(!chip.is_empty(), |this| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(accent(cx))
                        .text_color(accent(cx))
                        .child(chip.to_string()),
                )
            })
            .when(remote, |this| {
                let uid = uid.clone();
                this.child(
                    Button::new(SharedString::from(format!("upd-{uid}")))
                        .xsmall()
                        .ghost()
                        .loading(self.busy(&format!("profile:{uid}")))
                        .label(self.say("刷新", "Refresh"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.request(format!("profile:{uid}"), Cmd::UpdateProfile { uid: uid.clone(), via: "saved".into() });
                            cx.notify();
                        })),
                )
            })

            .when(profile.uid == "Script", |this| {
                let failed = self
                    .snap
                    .script_logs
                    .get("Script")
                    .is_some_and(|rows| rows.iter().any(|(level, _)| level == "error" || level == "exception"));
                let mut button = Button::new("open-script-console")
                    .xsmall()
                    .label(self.say("\u{811a}\u{672c}\u{63a7}\u{5236}\u{53f0}", "Script console"));
                button = if failed { button.danger() } else { button.ghost() };
                this.child(button.on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.set_mark("script-console", "1");
                    cx.notify();
                })))
            })
    }

    fn card_heading(&mut self, name: &str, chip: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .font_semibold()
                    .text_color(ink(cx))
                    .text_ellipsis()
                    .child(name.to_string()),
            )
            .child(
                div()
                    .text_xs()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(accent(cx))
                    .text_color(accent(cx))
                    .child(chip.to_string()),
            )
    }


    fn global_card(&mut self, uid: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if let Some(profile) = self.snap.profiles.iter().find(|item| item.uid == uid).cloned() {
            self.profile_row(profile, cx).into_any_element()
        } else {
            let kind = if uid == "Script" { "script" } else { "merge" };
            self.extension_placeholder(kind, cx).into_any_element()
        }
    }

    fn profile_dialog(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let kind = self.mark_text("profile-dialog");
        let uid = self.mark_text("dialog-uid");
        let profile = self.snap.profiles.iter().find(|item| item.uid == uid).cloned();
        let title = match kind.as_str() {
            "info" => self.say("\u{7f16}\u{8f91}\u{914d}\u{7f6e}", "Edit Profile"),
            "qr" => self.say("\u{8ba2}\u{9605}\u{4e8c}\u{7ef4}\u{7801}", "Subscription QR Code"),
            _ => self.say("\u{786e}\u{8ba4}\u{5220}\u{9664}", "Confirm deletion"),
        };
        let body: gpui_kit::AnyElement = if kind == "info" {
            if let Some(profile) = profile.as_ref() {
                self.edit_form(profile, cx).into_any_element()
            } else {
                div().into_any_element()
            }
        } else if kind == "qr" {
            let url = profile.as_ref().map(|item| share_link(&item.url, &item.name)).unwrap_or_default();
            qr_block(&url, cx)
        } else if let Some(profile) = profile.as_ref() {
            self.confirm_delete(&profile.uid, cx).into_any_element()
        } else {
            div().into_any_element()
        };
        div()
            .id("profile-dialog-mask")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.))
            .bg(rgb(0x000000).opacity(0.45))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.set_mark("profile-dialog", "");
                cx.notify();
            }))
            .child(
                v_flex()
                    .id("profile-dialog")
                    .w(px(420.))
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
                                Button::new("close-profile-dialog")
                                    .ghost()
                                    .small()
                                    .label(self.say("\u{5173}\u{95ed}", "Close"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_mark("profile-dialog", "");
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(div().w_full().max_h(px(520.)).overflow_y_scrollbar().id("profile-dialog-body").child(body)),
            )
    }

    fn confirm_delete(&mut self, uid: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let uid_yes = uid.to_string();
        let uid_no = uid.to_string();
        v_flex()
            .gap_1()
            .pt(px(4.))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(ink(cx))
                    .child(self.say("确认删除", "Confirm deletion")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .whitespace_normal()
                    .child(self.say("此操作不可逆", "This operation is not reversible")),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("yes-del-{uid_yes}")))
                            .xsmall()
                            .danger()
                            .label(self.say("确认", "Confirm"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.set_mark("profile-dialog", "");
                                this.request(format!("profile:{uid_yes}"), Cmd::DeleteProfile(uid_yes.clone()));
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("no-del-{uid_no}")))
                            .xsmall()
                            .ghost()
                            .label(self.say("取消", "Cancel"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.set_mark("profile-dialog", "");
                                cx.notify();
                            })),
                    ),
            )
    }


    fn edit_form(&mut self, profile: &ProfileCard, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let remote = profile.kind == "remote" || !profile.url.is_empty();
        let uid = profile.uid.clone();
        let save_uid = uid.clone();
        let kind_label = if profile.kind == "local" {
            self.say("\u{672c}\u{5730}", "Local")
        } else {
            self.say("\u{8fdc}\u{7a0b}", "Remote")
        };
        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted(cx)).child(format!("{}  {kind_label}", self.say("\u{7c7b}\u{578b}", "Type"))))
            .child(div().text_xs().text_color(muted(cx)).child(self.say("\u{540d}\u{79f0}", "Name")))
            .child(Input::new(&self.name_input).small())
            .child(div().text_xs().text_color(muted(cx)).child(self.say("\u{63cf}\u{8ff0}", "Description")))
            .child(Input::new(&self.desc_input).small())
            .when(remote, |this| {
                this.child(div().text_xs().text_color(muted(cx)).child(self.say("\u{8ba2}\u{9605}\u{94fe}\u{63a5}", "Subscription URL")))
                    .child(Input::new(&self.url_input).small())
                    .child(div().text_xs().text_color(muted(cx)).child(self.say("\u{7528}\u{6237}\u{4ee3}\u{7406}", "User Agent")))
                    .child(Input::new(&self.ua_input).small())
                    .child(div().text_xs().text_color(muted(cx)).child(self.say("HTTP \u{8bf7}\u{6c42}\u{8d85}\u{65f6}\u{ff08}\u{79d2}\u{ff09}", "HTTP Request Timeout (seconds)")))
                    .child(Input::new(&self.timeout_input).small())
                    .child(div().text_xs().text_color(muted(cx)).child(self.say("\u{66f4}\u{65b0}\u{95f4}\u{9694}\u{ff08}\u{5206}\u{949f}\u{ff09}", "Update Interval (minutes)")))
                    .child(Input::new(&self.interval_input).small())
                    .child(form_switch(self, "form-with", "", self.say("\u{4f7f}\u{7528}\u{7cfb}\u{7edf}\u{4ee3}\u{7406}\u{66f4}\u{65b0}", "Use System Proxy"), cx))
                    .child(form_switch(self, "form-self", "", self.say("\u{4f7f}\u{7528}\u{5185}\u{6838}\u{4ee3}\u{7406}\u{66f4}\u{65b0}", "Use Clash Proxy"), cx))
                    .child(form_switch(self, "form-cert", "", self.say("\u{5141}\u{8bb8}\u{65e0}\u{6548}\u{8bc1}\u{4e66}\u{ff08}\u{5371}\u{9669}\u{ff09}", "Allows Invalid Certificates (Danger)"), cx))
                    .child(form_switch(self, "form-auto", "", self.say("\u{5141}\u{8bb8}\u{81ea}\u{52a8}\u{66f4}\u{65b0}", "Allow Auto Update"), cx))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("save-info-{uid}")))
                            .small()
                            .primary()
                            .label(self.say("\u{4fdd}\u{5b58}", "Save"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let name = this.name_input.read(cx).value().trim().to_string();
                                let url = this.url_input.read(cx).value().trim().to_string();
                                if name.is_empty() {
                                    this.toast(false, this.say("\u{8bf7}\u{586b}\u{5199}\u{540d}\u{79f0}", "Enter a name"));
                                } else if remote && url.is_empty() {
                                    this.toast(false, this.say("\u{8bf7}\u{8f93}\u{5165}\u{8ba2}\u{9605}\u{94fe}\u{63a5}", "Enter a subscription URL"));
                                } else {
                                    this.send(Cmd::SaveProfileForm(ProfileForm {
                                        uid: save_uid.clone(),
                                        name,
                                        desc: this.desc_input.read(cx).value().trim().to_string(),
                                        url,
                                        user_agent: this.ua_input.read(cx).value().trim().to_string(),
                                        update_interval: this.interval_input.read(cx).value().trim().parse().unwrap_or(0),
                                        timeout_seconds: this.timeout_input.read(cx).value().trim().parse().unwrap_or(0),
                                        with_proxy: this.marked("form-with"),
                                        self_proxy: this.marked("form-self"),
                                        invalid_certs: this.marked("form-cert"),
                                        allow_auto: this.marked("form-auto"),
                                    }));
                                    this.set_mark("profile-dialog", "");
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("cancel-info-{uid}")))
                            .small()
                            .ghost()
                            .label(self.say("\u{53d6}\u{6d88}", "Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.set_mark("profile-dialog", "");
                                cx.notify();
                            })),
                    ),
            )
    }

    fn extension_hint(&self, profile: &ProfileCard) -> Option<(&'static str, &'static str)> {
        Self::hint_lines(profile.kind.as_str(), profile.uid.as_str())
    }

    pub(crate) fn viewer_hint_text(&self) -> String {
        let key = self.mark_text("viewer-hint");
        let (kind, uid) = match key.as_str() {
            "global-merge" => ("merge", "Merge"),
            "global-script" => ("script", "Script"),
            "profile-merge" => ("merge", ""),
            "profile-script" => ("script", ""),
            _ => return String::new(),
        };
        Self::hint_lines(kind, uid).map(|(zh, en)| self.say(zh, en).to_string()).unwrap_or_default()
    }


    fn hint_lines(kind: &str, uid: &str) -> Option<(&'static str, &'static str)> {
        match kind {
            "merge" if uid == "Merge" => Some((
                "对所有订阅生效，在应用设置之后合并；后续的全局脚本、订阅扩展配置和订阅脚本仍可修改结果。",
                "Applies to all profiles, after app settings. The global script, profile config and profile script can still change the result.",
            )),
            "script" if uid == "Script" => Some((
                "对所有订阅生效，接收全局扩展配置合并后的结果；后续的订阅扩展配置和订阅脚本仍可修改结果。",
                "Applies to all profiles, using the result of the global config merge. The profile config and profile script can still change the result.",
            )),
            "merge" => Some((
                "仅对当前订阅生效，在全局扩展配置和全局脚本之后合并；后续的订阅脚本仍可修改结果。",
                "Applies only to this profile, after the global config and global script. The profile script can still change the result.",
            )),
            "script" => Some((
                "仅对当前订阅生效，接收订阅扩展配置合并后的结果，是应用设置回写前的最后一个扩展步骤。",
                "Applies only to this profile, using the result of the profile config merge. This is the last extension step before app settings are reapplied.",
            )),
            _ => None,
        }
    }

    fn kind_heading(&self, kind: &str) -> &'static str {
        match (self.en(), kind) {
            (false, "remote") => "远程",
            (true, "remote") => "Remote",
            (false, "local") => "本地",
            (true, "local") => "Local",
            (false, "merge") => "扩展覆写配置",
            (true, "merge") => "Extend Config",
            (false, "script") => "扩展脚本",
            (true, "script") => "Extend Script",
            (false, "groups") => "代理组",
            (true, "groups") => "Proxy Groups",
            (false, "rules") => "规则",
            (true, "rules") => "Rules",
            (false, "proxies") => "节点",
            (true, "proxies") => "Proxies",
            (false, _) => "订阅",
            (true, _) => "Profiles",
        }
    }

    fn profiles_of_kind(&self, kind: &str) -> Vec<ProfileCard> {
        self.snap
            .profiles
            .iter()
            .filter(|item| item.kind == kind)
            .cloned()
            .collect()
    }

    fn selectable_profiles(&self) -> Vec<ProfileCard> {
        self.snap
            .profiles
            .iter()
            .filter(|item| item.kind == "remote" || item.kind == "local")
            .cloned()
            .collect()
    }

    fn clear_selection(&mut self) {
        let keys: Vec<_> = self
            .marks
            .keys()
            .filter(|key| key.starts_with("sel-"))
            .cloned()
            .collect();
        for key in keys {
            self.marks.remove(&key);
        }
    }

    fn import_source(&mut self, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let lower = text.to_ascii_lowercase();
        let url = lower.starts_with("http://") || lower.starts_with("https://");
        let yaml = lower.ends_with(".yml") || lower.ends_with(".yaml");
        if url || yaml {
            self.request("profile-import", Cmd::ImportProfile(text));
            return;
        }
        if text.contains("://") || !text.contains('.') {
            self.toast(
                false,
                self.say(
                    "无效的订阅链接，请输入以 http:// 或 https:// 开头的地址",
                    "Invalid profile URL. Please enter a URL starting with http:// or https://",
                ),
            );
        } else {
            self.toast(false, self.say("仅支持 YAML 文件", "Only YAML Files Supported"));
        }
    }
}


#[derive(Clone)]
struct ProfileMenuLabels {
    home: String,
    select: String,
    qr: String,
    info: String,
    file: String,
    rules: String,
    proxies: String,
    groups: String,
    merge: String,
    script: String,
    open: String,
    update: String,
    update_proxy: String,
    delete: String,
}

fn menu_labels(app: &VergeApp) -> ProfileMenuLabels {
    ProfileMenuLabels {
        home: app.say("\u{9996} \u{9875}", "Home").to_string(),
        select: app.say("\u{4f7f}\u{7528}", "Select").to_string(),
        qr: app.say("\u{5206}\u{4eab}\u{4e8c}\u{7ef4}\u{7801}", "Share QR Code").to_string(),
        info: app.say("\u{7f16}\u{8f91}\u{4fe1}\u{606f}", "Edit Info").to_string(),
        file: app.say("\u{7f16}\u{8f91}\u{6587}\u{4ef6}", "Edit File").to_string(),
        rules: app.say("\u{7f16}\u{8f91}\u{89c4}\u{5219}", "Edit Rules").to_string(),
        proxies: app.say("\u{7f16}\u{8f91}\u{8282}\u{70b9}", "Edit Proxies").to_string(),
        groups: app.say("\u{7f16}\u{8f91}\u{4ee3}\u{7406}\u{7ec4}", "Edit Proxy Groups").to_string(),
        merge: app.say("\u{6269}\u{5c55}\u{8986}\u{5199}\u{914d}\u{7f6e}", "Extend Config").to_string(),
        script: app.say("\u{6269}\u{5c55}\u{811a}\u{672c}", "Extend Script").to_string(),
        open: app.say("\u{6253}\u{5f00}\u{6587}\u{4ef6}", "Open File").to_string(),
        update: app.say("\u{66f4}\u{65b0}", "Update").to_string(),
        update_proxy: app.say("\u{66f4}\u{65b0}\u{ff08}\u{4ee3}\u{7406}\u{ff09}", "Update via proxy").to_string(),
        delete: app.say("\u{5220}\u{9664}", "Delete").to_string(),
    }
}

fn menu_act(
    app: &Entity<VergeApp>,
    label: impl Into<SharedString>,
    action: impl Fn(&mut VergeApp, &mut Window, &mut Context<VergeApp>) + 'static,
) -> PopupMenuItem {
    let app = app.clone();
    PopupMenuItem::new(label).on_click(move |_, window, cx| {
        app.update(cx, |this, cx| {
            action(this, window, cx);
            cx.notify();
        });
    })
}

fn danger_act(
    app: &Entity<VergeApp>,
    label: String,
    action: impl Fn(&mut VergeApp, &mut Window, &mut Context<VergeApp>) + 'static,
) -> PopupMenuItem {
    let app = app.clone();
    let shown = label.clone();
    PopupMenuItem::element(move |_, _| div().text_color(rgb(0xEE443A)).child(shown.clone())).on_click(move |_, window, cx| {
        app.update(cx, |this, cx| {
            action(this, window, cx);
            cx.notify();
        });
    })
}

fn profile_context_menu(menu: PopupMenu, app: Entity<VergeApp>, profile: ProfileCard, batch: bool, labels: ProfileMenuLabels) -> PopupMenu {
    let mut menu = menu.min_w(px(168.)).scrollable(true).max_h(px(480.));
    let selectable = profile.kind == "remote" || profile.kind == "local";
    if !selectable {
        let uid = profile.uid.clone();
        let hint = match profile.uid.as_str() {
            "Script" => "global-script",
            "Merge" => "global-merge",
            _ if profile.kind == "script" => "profile-script",
            _ if profile.kind == "merge" => "profile-merge",
            _ => "",
        };
        let label = labels.file.clone();
        menu = menu.item(menu_act(&app, labels.file.clone(), move |this, _, _| this.open_text(&uid, &label, hint)));
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, labels.open.clone(), move |this, _, _| {
            this.request(format!("profile-open:{uid}"), Cmd::OpenProfileFile(uid.clone()));
        }));
        return menu;
    }
    if !profile.home.is_empty() {
        let home = profile.home.clone();
        menu = menu.item(menu_act(&app, labels.home.clone(), move |_, _, _| open_url(&home)));
    }
    let uid = profile.uid.clone();
    menu = menu.item(menu_act(&app, labels.select.clone(), move |this, _, _| {
        this.request(format!("profile:{uid}"), Cmd::ActivateProfile(uid.clone()));
    }));
    if !profile.url.is_empty() {
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, labels.qr.clone(), move |this, _, _| {
            this.set_mark("profile-new", "0");
            this.set_mark("profile-dialog", "qr");
            this.set_mark("dialog-uid", uid.clone());
        }));
    }
    let info = profile.clone();
    menu = menu.item(menu_act(&app, labels.info.clone(), move |this, window, cx| this.begin_info(&info, window, cx)));
    let uid = profile.uid.clone();
    let label = labels.file.clone();
    menu = menu.item(menu_act(&app, labels.file.clone(), move |this, _, _| this.open_text(&uid, &label, "")));
    let uid = profile.uid.clone();
    let label = labels.rules.clone();
    menu = menu.item(menu_act(&app, labels.rules.clone(), move |this, _, _| this.open_chain(&uid, "rules", &label, "")));
    let uid = profile.uid.clone();
    let label = labels.proxies.clone();
    menu = menu.item(menu_act(&app, labels.proxies.clone(), move |this, _, _| this.open_chain(&uid, "proxies", &label, "")));
    let uid = profile.uid.clone();
    let label = labels.groups.clone();
    menu = menu.item(menu_act(&app, labels.groups.clone(), move |this, _, _| this.open_chain(&uid, "groups", &label, "")));
    let uid = profile.uid.clone();
    let label = labels.merge.clone();
    menu = menu.item(menu_act(&app, labels.merge.clone(), move |this, _, _| this.open_chain(&uid, "merge", &label, "profile-merge")));
    let uid = profile.uid.clone();
    let label = labels.script.clone();
    menu = menu.item(menu_act(&app, labels.script.clone(), move |this, _, _| this.open_chain(&uid, "script", &label, "profile-script")));
    let uid = profile.uid.clone();
    menu = menu.item(menu_act(&app, labels.open.clone(), move |this, _, _| {
        this.request(format!("profile-open:{uid}"), Cmd::OpenProfileFile(uid.clone()));
    }));
    if !profile.url.is_empty() {
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, labels.update.clone(), move |this, _, _| {
            this.request(format!("profile:{uid}"), Cmd::UpdateProfile { uid: uid.clone(), via: "direct".into() });
        }));
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, labels.update_proxy.clone(), move |this, _, _| {
            this.request(format!("profile:{uid}"), Cmd::UpdateProfile { uid: uid.clone(), via: "proxy".into() });
        }));
    }
    let uid = profile.uid.clone();
    let kind = profile.kind.clone();
    menu.item(danger_act(&app, labels.delete.clone(), move |this, _, _| {
        if batch && (kind == "remote" || kind == "local") {
            this.toggle_mark(&format!("sel-{uid}"));
        } else {
            this.set_mark("profile-new", "0");
            this.set_mark("profile-dialog", "delete");
            this.set_mark("dialog-uid", uid.clone());
        }
    }))
}

fn share_link(url: &str, name: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}name={}", encode_component(name))
}

fn encode_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn schedule_text(app: &VergeApp, profile: &ProfileCard) -> String {
    if profile.kind != "remote" {
        return String::new();
    }
    if !profile.option.allow_auto {
        return app.say("自动更新已禁用", "Auto update disabled").to_string();
    }
    if profile.option.update_interval == 0 {
        return app.say("没有计划", "No schedule").to_string();
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs() as i64).unwrap_or(0);
    let updated = profile.updated.unwrap_or(0);
    if updated <= 0 {
        return format!("{} <1m", app.say("下次更新", "Next up"));
    }
    let next = updated + profile.option.update_interval as i64 * 60;
    if next <= now {
        return app.say("上次更新失败", "Last update failed").to_string();
    }
    let mins = ((next - now) / 60).max(1);
    if mins < 60 {
        format!("{} {mins}m", app.say("下次更新", "Next up"))
    } else {
        format!("{} {}h {}m", app.say("下次更新", "Next up"), mins / 60, mins % 60)
    }
}

fn host_of(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.split('@').next_back().unwrap_or(host).to_string()
}

fn ago(updated: Option<i64>, english: bool) -> String {
    let Some(updated) = updated.filter(|value| *value > 0) else {
        return "—".into();
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs() as i64)
        .unwrap_or(updated);
    let seconds = now.saturating_sub(updated);
    if seconds < 45 {
        return if english { "just now".into() } else { "刚刚".into() };
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return if english {
            format!("{minutes}m ago")
        } else {
            format!("{minutes} 分钟前")
        };
    }
    let hours = minutes / 60;
    if hours < 24 {
        return if english {
            format!("{hours}h ago")
        } else {
            format!("{hours} 小时前")
        };
    }
    let days = hours / 24;
    if english {
        format!("{days}d ago")
    } else {
        format!("{days} 天前")
    }
}

fn form_switch(app: &mut VergeApp, key: &str, other: &str, label: &str, cx: &mut Context<VergeApp>) -> gpui_kit::AnyElement {
    let key_owned = key.to_string();
    let other_owned = other.to_string();
    h_flex()
        .justify_between()
        .items_center()
        .child(div().text_xs().child(label.to_string()))
        .child(Switch::new(SharedString::from(format!("switch-{key_owned}"))).checked(app.marked(key)).on_change(cx.listener(move |this, on, _, cx| {
            cx.stop_propagation();
            this.set_mark(key_owned.clone(), if *on { "1" } else { "0" });
            if *on && !other_owned.is_empty() {
                this.set_mark(other_owned.clone(), "0");
            }
            cx.notify();
        })))
        .into_any_element()
}

fn qr_block(url: &str, cx: &mut Context<VergeApp>) -> gpui_kit::AnyElement {
    let Ok(code) = QrCode::new(url.as_bytes()) else {
        return div().text_xs().text_color(muted(cx)).child(url.to_string()).into_any_element();
    };
    let width = code.width();
    let mut rows = Vec::new();
    for y in 0..width {
        let mut row = h_flex();
        for x in 0..width {
            let dark = matches!(code[(x, y)], qrcode::Color::Dark);
            row = row.child(div().w(px(3.)).h(px(3.)).bg(if dark { rgb(0x111111) } else { rgb(0xFFFFFF) }));
        }
        rows.push(row);
    }
    v_flex()
        .gap_0()
        .p(px(8.))
        .bg(rgb(0xFFFFFF))
        .rounded(px(8.))
        .children(rows)
        .into_any_element()
}

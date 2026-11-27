use std::time::{SystemTime, UNIX_EPOCH};

use crate::app::{VergeApp, set_input};
use crate::bridge::open_url;
use crate::model::*;
use crate::motion;
use crate::style::*;
use crate::widgets::{
    self, accent, bytes, card_bg, danger_color, dark, hover_bg, icon_badge, info_color, ink, line,
    line_strong, modal_shell, muted, page_frame, proto_badge, stamp, status_pill, subtle,
    success_color, warning_color, well_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, ClipboardItem, Context, Entity, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, SharedString, StatefulInteractiveElement as _, Window, div, px,
    rgb,
};
use qrcode::QrCode;

const DEFAULT_SCRIPT: &str =
    "// Define main function (script entry)\n\nfunction main(config, profileName) {\n  return config;\n}\n";

impl VergeApp {
    pub(crate) fn profiles_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let batch = self.marked("profile-batch");
        let actions = self.profile_actions(batch, cx);
        let remote = self.profile_section("remote", cx);
        let local = self.profile_section("local", cx);
        let empty = remote.is_none() && local.is_none();

        let mut body = v_flex()
            .w_full()
            .min_w(px(0.))
            .gap(px(16.))
            .child(self.import_bar(cx));

        if batch {
            body = body.child(self.batch_action_bar(cx));
        }

        if empty {
            let new_btn = Button::new("empty-new-profile")
                .primary()
                .small()
                .icon(IconName::Plus)
                .label(self.say("新建配置", "New Profile"))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_create_dialog(window, cx);
                    cx.notify();
                }))
                .into_any_element();
            body = body.child(
                div()
                    .w_full()
                    .rounded(px(14.))
                    .bg(card_bg(cx))
                    .border_1()
                    .border_color(line(cx))
                    .child(widgets::empty_state(
                        cx,
                        IconName::FolderOpen,
                        self.say("暂无订阅配置", "No Profiles Yet"),
                        self.say(
                            "在上方粘贴订阅链接、浏览本地 YAML 文件，或新建空白配置开始使用。",
                            "Paste a subscription URL above, browse a local YAML file, or create a blank profile to get started.",
                        ),
                        Some(new_btn),
                    )),
            );
        } else {
            body = body.children(remote).children(local);
        }

        body = body.child(self.global_extensions_section(cx));

        let dialog_kind = self.active_profile_dialog();
        let show_console = self.marked("script-console");

        div()
            .relative()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(page_frame(cx, self.say("订阅", "Profiles"), actions, body))
            .when(show_console, |this| this.child(self.script_console(cx)))
            .when_some(dialog_kind, |this, kind| {
                this.child(self.profile_dialog(&kind, cx))
            })
    }

    fn active_profile_dialog(&self) -> Option<String> {
        let kind = self.mark_text("profile-dialog");
        if !kind.is_empty() && kind != "0" {
            return Some(kind);
        }
        if self.marked("profile-new") {
            return Some("new".to_string());
        }
        None
    }

    fn close_profile_dialog(&mut self) {
        self.set_mark("profile-dialog", "");
        self.set_mark("profile-new", "0");
    }

    fn open_create_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mark("profile-new", "0");
        self.set_mark("profile-dialog", "new");
        self.set_mark("rename-uid", "");
        if self.mark_text("profile-kind").is_empty() {
            self.set_mark("profile-kind", "remote");
        }
        set_input(&self.name_input, "", window, cx);
        set_input(&self.url_input, "", window, cx);
        self.name_draft.clear();
    }

    fn script_console(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let logs = self
            .snap
            .script_logs
            .get("Script")
            .cloned()
            .unwrap_or_default();
        let body: AnyElement = if logs.is_empty() {
            widgets::empty_state(
                cx,
                IconName::Terminal,
                self.say("暂无脚本输出", "No Script Output"),
                self.say(
                    "全局扩展脚本执行时的日志与错误信息将显示在这里。",
                    "Console logs and errors from Global Extend Script will appear here.",
                ),
                None,
            )
        } else {
            v_flex()
                .w_full()
                .gap(px(6.))
                .children(logs.into_iter().enumerate().map(|(index, (level, text))| {
                    let lower = level.to_ascii_lowercase();
                    let badge_color = if lower == "error" || lower == "exception" {
                        danger_color()
                    } else if lower == "warn" || lower == "warning" {
                        warning_color()
                    } else {
                        info_color()
                    };
                    h_flex()
                        .id(SharedString::from(format!("console-row-{index}")))
                        .w_full()
                        .gap_2()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(8.))
                        .bg(well_bg(cx).opacity(0.65))
                        .border_1()
                        .border_color(if lower == "error" || lower == "exception" {
                            danger_color().opacity(0.32)
                        } else {
                            line(cx)
                        })
                        .items_start()
                        .child(status_pill(level, badge_color))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_xs()
                                .whitespace_normal()
                                .text_color(ink(cx))
                                .child(text),
                        )
                }))
                .into_any_element()
        };

        let footer = Button::new("close-console")
            .ghost()
            .small()
            .label(self.say("关闭", "Close"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_mark("script-console", "");
                cx.notify();
            }))
            .into_any_element();

        modal_shell(
            "script-console",
            600.,
            420.,
            self.say("脚本控制台输出", "Script Console Output"),
            Some((IconName::Terminal, warning_color())),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.set_mark("script-console", "");
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn profile_actions(&mut self, batch: bool, cx: &mut Context<Self>) -> AnyElement {
        if batch {
            return Button::new("header-batch-done")
                .primary()
                .small()
                .icon(IconName::Check)
                .label(self.say("完成批量操作", "Done"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.clear_selection();
                    this.set_mark("profile-batch", "0");
                    cx.notify();
                }))
                .into_any_element();
        }
        h_flex()
            .gap(px(6.))
            .items_center()
            .flex_wrap()
            .child(
                Button::new("profile-batch")
                    .ghost()
                    .small()
                    .icon(IconName::ListChecks)
                    .label(self.say("批量操作", "Batch"))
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
                    .icon(IconName::RefreshCw)
                    .loading(self.busy("profile-update-all"))
                    .label(self.say("更新全部", "Update All"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let extra = this
                            .snap
                            .profiles
                            .iter()
                            .filter(|item| item.kind == "remote" && !item.url.is_empty())
                            .map(|item| format!("profile:{}", item.uid))
                            .collect::<Vec<_>>();
                        this.request_with(
                            "profile-update-all".to_string(),
                            extra,
                            Cmd::UpdateAllProfiles,
                        );
                        cx.notify();
                    })),
            )
            .child(
                Button::new("view-runtime")
                    .ghost()
                    .small()
                    .icon(IconName::FileCode)
                    .loading(self.busy("viewer"))
                    .label(self.say("运行配置", "Runtime"))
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
                    .icon(IconName::RotateCw)
                    .loading(self.busy("reload"))
                    .label(self.say("重新激活", "Reactivate"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request("reload", Cmd::ReloadRuntime);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn batch_action_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selectable = self.selectable_profiles();
        let selected = selectable
            .iter()
            .filter(|item| self.marked(&format!("sel-{}", item.uid)))
            .count();
        let total = selectable.len();
        let all = total > 0 && selected == total;
        let select_label = if all {
            self.say("取消全选", "Deselect All")
        } else {
            self.say("全选", "Select All")
        };

        let bar = h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px(px(14.))
            .py(px(10.))
            .rounded(px(12.))
            .bg(accent(cx).opacity(0.08))
            .border_1()
            .border_color(accent(cx).opacity(0.3))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("select-all")
                            .small()
                            .ghost()
                            .icon(IconName::CheckCheck)
                            .label(select_label)
                            .disabled(selectable.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let ids: Vec<_> = this
                                    .selectable_profiles()
                                    .into_iter()
                                    .map(|item| item.uid)
                                    .collect();
                                let clear = !ids.is_empty()
                                    && ids.iter().all(|uid| this.marked(&format!("sel-{uid}")));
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
                    .child(status_pill(
                        format!("{} {selected} / {total}", self.say("已选", "Selected")),
                        accent(cx),
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("delete-selected")
                            .small()
                            .danger()
                            .icon(IconName::Trash)
                            .disabled(selected == 0)
                            .label(self.say("删除选中", "Delete Selected"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_mark("profile-new", "0");
                                this.set_mark("profile-dialog", "batch-delete");
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("batch-done")
                            .small()
                            .ghost()
                            .icon(IconName::X)
                            .label(self.say("退出", "Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_selection();
                                this.set_mark("profile-batch", "0");
                                cx.notify();
                            })),
                    ),
            );

        motion::popover_enter(bar, "profile-batch-bar")
    }

    fn import_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let value = self.import_input.read(cx).value().to_string();
        let empty = value.trim().is_empty();
        let side: AnyElement = if empty {
            Button::new("paste-url")
                .small()
                .ghost()
                .icon(IconName::ClipboardPaste)
                .tooltip(self.say("从剪贴板粘贴", "Paste from clipboard"))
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
                .small()
                .ghost()
                .icon(IconName::X)
                .tooltip(self.say("清除输入", "Clear"))
                .on_click(cx.listener(|this, _, window, cx| {
                    set_input(&this.import_input, "", window, cx);
                    cx.notify();
                }))
                .into_any_element()
        };

        h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .items_center()
            .p(px(10.))
            .rounded(px(12.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(line(cx))
            .when(!dark(cx), |s| s.shadow_xs())
            .child(
                div()
                    .pl(px(4.))
                    .flex_shrink_0()
                    .text_color(muted(cx))
                    .child(Icon::new(IconName::Link).small()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .child(Input::new(&self.import_input).small()),
            )
            .child(side)
            .child(
                Button::new("browse-yaml")
                    .small()
                    .ghost()
                    .icon(IconName::FolderUp)
                    .label(self.say("本地文件", "Local YAML"))
                    .tooltip(self.say("浏览并导入本地 YAML 配置文件", "Browse and import local YAML file"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let title = this.say("选择 YAML 配置文件", "Select YAML Profile").to_string();
                        if let Some(path) = crate::bridge::pick_file(&title) {
                            this.import_source(path);
                            cx.notify();
                        }
                    })),
            )
            .child(
                Button::new("import-profile")
                    .primary()
                    .small()
                    .icon(IconName::Download)
                    .disabled(empty)
                    .loading(self.busy("profile-import"))
                    .label(self.say("导入", "Import"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let text = this.import_input.read(cx).value().to_string();
                        this.import_source(text);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("profile-new")
                    .small()
                    .outline()
                    .icon(IconName::Plus)
                    .label(self.say("新建", "New"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_create_dialog(window, cx);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn profile_section(&mut self, kind: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let items = self.profiles_of_kind(kind);
        if items.is_empty() {
            return None;
        }
        let total = items.len();
        let heading = self.kind_heading(kind);
        let section_icon = if kind == "remote" {
            IconName::Cloud
        } else {
            IconName::HardDrive
        };
        let cards: Vec<AnyElement> = items
            .into_iter()
            .enumerate()
            .map(|(idx, item)| self.profile_item_card(item, idx, total, cx))
            .collect();

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut iter = cards.into_iter();
        while let Some(first) = iter.next() {
            let mut row = h_flex()
                .w_full()
                .gap_3()
                .items_stretch()
                .child(first);
            if let Some(second) = iter.next() {
                row = row.child(second);
            } else {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            rows.push(row.into_any_element());
        }

        Some(
            v_flex()
                .w_full()
                .gap(px(10.))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_color(muted(cx))
                                .child(Icon::new(section_icon).small()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(ink(cx))
                                .child(heading),
                        )
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(1.))
                                .rounded(px(999.))
                                .bg(well_bg(cx))
                                .border_1()
                                .border_color(line(cx))
                                .text_size(px(11.))
                                .font_medium()
                                .text_color(muted(cx))
                                .child(total.to_string()),
                        ),
                )
                .child(v_flex().w_full().gap_3().children(rows))
                .into_any_element(),
        )
    }

    fn global_extensions_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .w_full()
            .gap(px(10.))
            .pt(px(6.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_color(muted(cx))
                            .child(Icon::new(IconName::Blocks).small()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(ink(cx))
                            .child(self.say("全局扩展", "Global Extensions")),
                    )
                    .child(div().flex_1().h(px(1.)).bg(line(cx))),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .items_stretch()
                    .child(self.global_ext_card("Merge", cx))
                    .child(self.global_ext_card("Script", cx)),
            )
            .into_any_element()
    }

    fn global_ext_card(&mut self, uid: &str, cx: &mut Context<Self>) -> AnyElement {
        let is_script = uid == "Script";
        let existing = self
            .snap
            .profiles
            .iter()
            .find(|item| item.uid == uid)
            .cloned();
        let title = if is_script {
            self.say("全局扩展脚本", "Global Extend Script")
        } else {
            self.say("全局扩展覆写配置", "Global Extend Config")
        };
        let chip = if is_script { "Script" } else { "Merge" };
        let badge_icon = if is_script {
            IconName::CodeXml
        } else {
            IconName::GitMerge
        };
        let badge_color = if is_script {
            warning_color()
        } else {
            info_color()
        };
        let hint = Self::hint_lines(if is_script { "script" } else { "merge" }, uid)
            .map(|(zh, en)| self.say(zh, en).to_string())
            .unwrap_or_default();

        let has_script_error = is_script
            && self.snap.script_logs.get("Script").is_some_and(|rows| {
                rows.iter().any(|(level, _)| {
                    let l = level.to_ascii_lowercase();
                    l == "error" || l == "exception"
                })
            });

        let uid_owned = uid.to_string();
        let edit_label = self.say("编辑文件", "Edit File").to_string();
        let hint_key = if is_script {
            "global-script"
        } else {
            "global-merge"
        };

        let footer_actions: AnyElement = if let Some(ref profile) = existing {
            let p_uid = profile.uid.clone();
            let edit_uid = p_uid.clone();
            let open_uid = p_uid.clone();
            let edit_label_btn = edit_label.clone();
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .pt(px(4.))
                .child(
                    Button::new(SharedString::from(format!("ext-edit-{p_uid}")))
                        .small()
                        .ghost()
                        .icon(IconName::FileCode)
                        .label(self.say("编辑文件", "Edit File"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_text(&edit_uid, &edit_label_btn, hint_key);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("ext-open-{p_uid}")))
                        .small()
                        .ghost()
                        .icon(IconName::ExternalLink)
                        .loading(self.busy(&format!("profile-open:{p_uid}")))
                        .label(self.say("外部打开", "Open External"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.request(
                                format!("profile-open:{open_uid}"),
                                Cmd::OpenProfileFile(open_uid.clone()),
                            );
                            cx.notify();
                        })),
                )
                .when(is_script, |row| {
                    let mut console_btn = Button::new("open-script-console")
                        .small()
                        .icon(IconName::Terminal)
                        .label(self.say("脚本控制台", "Script Console"));
                    console_btn = if has_script_error {
                        console_btn.outline().child(motion::pulsing_dot(
                            "script-err-dot",
                            danger_color(),
                            true,
                        ))
                    } else {
                        console_btn.ghost()
                    };
                    row.child(console_btn.on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.set_mark("script-console", "1");
                        cx.notify();
                    })))
                })
                .into_any_element()
        } else {
            let kind_owned = if is_script { "script" } else { "merge" }.to_string();
            let name_owned = title.to_string();
            h_flex()
                .w_full()
                .items_center()
                .pt(px(4.))
                .child(
                    Button::new(SharedString::from(format!("create-global-{kind_owned}")))
                        .loading(self.busy("profile-create"))
                        .small()
                        .primary()
                        .icon(IconName::Plus)
                        .label(self.say("创建", "Create"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.request(
                                "profile-create",
                                Cmd::CreateProfile {
                                    kind: kind_owned.clone(),
                                    name: name_owned.clone(),
                                },
                            );
                            cx.notify();
                        })),
                )
                .into_any_element()
        };

        let updated_line = existing
            .as_ref()
            .and_then(|p| p.updated)
            .map(|ts| ago(Some(ts), self.en()));

        let app = cx.entity();
        let labels = menu_labels(self);
        let batch = self.marked("profile-batch");

        let card = v_flex()
            .id(SharedString::from(format!("global-ext-{uid}")))
            .w(px(336.))
            .flex_grow(1.)
            .min_w(px(280.))
            .gap(px(10.))
            .p(px(14.))
            .rounded(px(14.))
            .bg(card_bg(cx))
            .border_1()
            .border_color(if has_script_error {
                danger_color().opacity(0.45)
            } else {
                line(cx)
            })
            .when(!dark(cx), |s| s.shadow_xs())
            .hover(|s| s.bg(hover_bg(cx).opacity(0.45)).border_color(line_strong(cx)))
            .when(existing.is_some(), |s| {
                let dbl_uid = uid_owned.clone();
                let dbl_label = edit_label.clone();
                s.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                        if event.click_count == 2 {
                            this.open_text(&dbl_uid, &dbl_label, hint_key);
                            cx.notify();
                        }
                    }),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .items_center()
                            .gap(px(10.))
                            .child(icon_badge(badge_icon, badge_color))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_ellipsis()
                                            .text_color(ink(cx))
                                            .child(title),
                                    )
                                    .when_some(updated_line, |col, ts| {
                                        col.child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(subtle(cx))
                                                .child(ts),
                                        )
                                    }),
                            ),
                    )
                    .child(status_pill(chip, badge_color)),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(muted(cx))
                    .child(hint),
            )
            .child(footer_actions);

        if let Some(profile) = existing {
            card.context_menu(move |menu, _, _| {
                profile_context_menu(menu, app.clone(), profile.clone(), batch, labels.clone())
            })
            .into_any_element()
        } else {
            card.into_any_element()
        }
    }

    fn open_text(&mut self, uid: &str, label: &str, hint: &str) {
        self.set_mark("profile-editor", "");
        self.marks.remove("editor-ready");
        self.marks.remove("editor-source");
        self.set_mark("viewer-label", label);
        self.set_mark("viewer-hint", hint);
        self.close_profile_dialog();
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
        self.close_profile_dialog();
        self.request(
            "viewer",
            Cmd::OpenLinked {
                parent: parent.to_string(),
                kind: kind.to_string(),
            },
        );
    }

    fn begin_info(&mut self, profile: &ProfileCard, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mark("profile-new", "0");
        self.set_mark("profile-dialog", "info");
        self.set_mark("dialog-uid", profile.uid.clone());
        set_input(&self.name_input, &profile.name, window, cx);
        set_input(&self.desc_input, &profile.desc, window, cx);
        set_input(&self.url_input, &profile.url, window, cx);
        set_input(&self.ua_input, &profile.option.user_agent, window, cx);
        let interval = if profile.option.update_interval == 0 {
            String::new()
        } else {
            profile.option.update_interval.to_string()
        };
        let timeout = if profile.option.timeout_seconds == 0 {
            String::new()
        } else {
            profile.option.timeout_seconds.to_string()
        };
        set_input(&self.interval_input, &interval, window, cx);
        set_input(&self.timeout_input, &timeout, window, cx);
        self.set_mark("form-with", if profile.option.with_proxy { "1" } else { "0" });
        self.set_mark("form-self", if profile.option.self_proxy { "1" } else { "0" });
        self.set_mark(
            "form-cert",
            if profile.option.invalid_certs {
                "1"
            } else {
                "0"
            },
        );
        self.set_mark("form-auto", if profile.option.allow_auto { "1" } else { "0" });
    }

    pub(crate) fn reset_script_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(body) = self.viewer_body.clone() else {
            return;
        };
        body.update(cx, |state, cx| {
            state.set_value(DEFAULT_SCRIPT.to_string(), window, cx)
        });
    }

    fn profile_item_card(
        &mut self,
        profile: ProfileCard,
        index: usize,
        total_in_section: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let uid = profile.uid.clone();
        let remote = profile.kind == "remote" || !profile.url.is_empty();
        let batch = self.marked("profile-batch");
        let picked = self.marked(&format!("sel-{uid}"));
        let current = profile.current;
        let click_uid = uid.clone();
        let app = cx.entity();
        let menu_profile = profile.clone();
        let labels = menu_labels(self);
        let show_absolute = self.marked(&format!("ago-{uid}"));
        let busy = self.busy(&format!("profile:{uid}"));

        let host = host_of(&profile.url);
        let home_url = profile.home.clone();
        let updated = if show_absolute {
            stamp(profile.updated)
        } else {
            ago(profile.updated, self.en())
        };
        let used = profile.upload.saturating_add(profile.download);
        let has_extra = used > 0 || profile.total > 0 || profile.expire > 0;
        let traffic = if profile.total > 0 {
            format!("{} / {}", bytes(used), bytes(profile.total))
        } else {
            bytes(used)
        };
        let expire = if profile.expire > 0 {
            stamp(Some(profile.expire as i64))
        } else {
            "—".to_string()
        };
        let percent = if profile.total == 0 {
            0.0_f32
        } else {
            ((used as f64 / profile.total as f64) * 100.0).clamp(0.0, 100.0) as f32
        };
        let bar_color = if percent >= 90.0 {
            danger_color()
        } else if percent >= 75.0 {
            warning_color()
        } else {
            accent(cx)
        };
        let schedule = schedule_text(self, &profile);

        let border = if current {
            accent(cx).opacity(0.55)
        } else if batch && picked {
            accent(cx).opacity(0.45)
        } else {
            line(cx)
        };
        let card_fill = if current {
            card_bg(cx).blend(accent(cx).opacity(if dark(cx) { 0.14 } else { 0.06 }))
        } else {
            card_bg(cx)
        };
        let hover_fill = if current {
            card_bg(cx).blend(accent(cx).opacity(if dark(cx) { 0.19 } else { 0.10 }))
        } else {
            hover_bg(cx).opacity(0.55)
        };
        let hover_border = if current {
            accent(cx).opacity(0.72)
        } else {
            line_strong(cx)
        };

        let kind_badge = proto_badge(
            if remote {
                self.say("远程", "Remote")
            } else {
                self.say("本地", "Local")
            },
            cx,
        );

        let active_pill = if current {
            Some(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(4.))
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(999.))
                    .bg(success_color().opacity(0.14))
                    .border_1()
                    .border_color(success_color().opacity(0.3))
                    .child(motion::pulsing_dot(
                        SharedString::from(format!("prof-active-{uid}")),
                        success_color(),
                        true,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_medium()
                            .text_color(widgets::success_text(cx))
                            .child(self.say("当前", "Active")),
                    ),
            )
        } else {
            None
        };

        let left_accent = div()
            .absolute()
            .left_0()
            .top(px(8.))
            .bottom(px(8.))
            .w(px(3.))
            .rounded_tr(px(3.))
            .rounded_br(px(3.))
            .bg(accent(cx));

        let header = self.card_header(
            &profile,
            index,
            total_in_section,
            batch,
            picked,
            remote,
            busy,
            kind_badge,
            active_pill,
            app.clone(),
            labels.clone(),
            cx,
        );

        v_flex()
            .id(SharedString::from(format!("profile-card-{uid}")))
            .relative()
            .overflow_hidden()
            .flex_1()
            .min_w(px(0.))
            .gap(px(8.))
            .pl(if current { px(16.) } else { px(14.) })
            .pr(px(14.))
            .py(px(13.))
            .rounded(px(14.))
            .bg(card_fill)
            .border_1()
            .border_color(border)
            .when(!dark(cx), |s| s.shadow_xs())
            .when(batch || !current, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(hover_fill).border_color(hover_border))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if batch {
                    this.toggle_mark(&format!("sel-{click_uid}"));
                    cx.notify();
                } else if !current {
                    this.request(
                        format!("profile:{click_uid}"),
                        Cmd::ActivateProfile(click_uid.clone()),
                    );
                    cx.notify();
                }
            }))
            .when(current, |s| s.child(left_accent))
            .child(header)
            .when(!profile.desc.trim().is_empty(), |col| {
                col.child(
                    div()
                        .text_xs()
                        .text_color(subtle(cx))
                        .text_ellipsis()
                        .child(profile.desc.clone()),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(if !host.is_empty() {
                        let open_target = if !home_url.is_empty() {
                            home_url.clone()
                        } else {
                            String::new()
                        };
                        let clickable = !open_target.is_empty();
                        h_flex()
                            .id(SharedString::from(format!("host-{uid}")))
                            .flex_1()
                            .min_w(px(0.))
                            .items_center()
                            .gap(px(5.))
                            .when(clickable, |row| {
                                row.cursor_pointer()
                                    .hover(|h| h.text_color(accent(cx)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, _, _| open_url(&open_target))
                            })
                            .text_color(if clickable { accent(cx) } else { muted(cx) })
                            .child(Icon::new(IconName::Globe).xsmall())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_xs()
                                    .text_ellipsis()
                                    .child(host.clone()),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_xs()
                            .text_color(subtle(cx))
                            .child(self.say("本地配置", "Local file"))
                            .into_any_element()
                    })
                    .child(
                        h_flex()
                            .id(SharedString::from(format!("ago-{uid}")))
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(4.))
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|h| h.bg(hover_bg(cx)))
                            .text_color(muted(cx))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener({
                                let uid = uid.clone();
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_mark(&format!("ago-{uid}"));
                                    cx.notify();
                                }
                            }))
                            .child(Icon::new(IconName::Clock).xsmall())
                            .child(div().text_size(px(11.)).child(updated)),
                    ),
            )
            .when(remote && !schedule.is_empty(), |col| {
                col.child(
                    h_flex().w_full().items_center().child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(well_bg(cx))
                            .text_size(px(11.))
                            .text_color(muted(cx))
                            .child(schedule),
                    ),
                )
            })
            .when(has_extra, |col| {
                col.child(
                    v_flex()
                        .w_full()
                        .gap(px(6.))
                        .pt(px(2.))
                        .child(
                            h_flex()
                                .w_full()
                                .min_w(px(0.))
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .min_w(px(0.))
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .min_w(px(0.))
                                                .text_xs()
                                                .font_medium()
                                                .text_ellipsis()
                                                .text_color(ink(cx))
                                                .child(traffic),
                                        )
                                        .when(profile.total > 0, |row| {
                                            row.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_size(px(11.))
                                                    .text_color(bar_color)
                                                    .child(format!("{percent:.0}%")),
                                            )
                                        }),
                                )
                                .when(profile.expire > 0, |row| {
                                    row.child(
                                        h_flex()
                                            .flex_shrink_0()
                                            .items_center()
                                            .gap(px(4.))
                                            .text_color(muted(cx))
                                            .child(Icon::new(IconName::Calendar).xsmall())
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .whitespace_nowrap()
                                                    .child(expire),
                                            ),
                                    )
                                }),
                        )
                        .when(profile.total > 0, |inner| {
                            inner.child(
                                Progress::new(SharedString::from(format!("profile-quota-{uid}")))
                                    .value(percent)
                                    .color(bar_color)
                                    .h(px(6.)),
                            )
                        }),
                )
            })
            .context_menu(move |menu, _, _| {
                profile_context_menu(menu, app.clone(), menu_profile.clone(), batch, labels.clone())
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn card_header(
        &mut self,
        profile: &ProfileCard,
        index: usize,
        total_in_section: usize,
        batch: bool,
        picked: bool,
        remote: bool,
        busy: bool,
        kind_badge: AnyElement,
        active_pill: Option<impl IntoElement>,
        app: Entity<VergeApp>,
        labels: ProfileMenuLabels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let uid = profile.uid.clone();
        let up_uid = uid.clone();
        let down_uid = uid.clone();
        let upd_uid = uid.clone();
        let menu_profile = profile.clone();

        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .gap(px(8.))
                    .when(batch, |row| {
                        let sel_uid = uid.clone();
                        row.child(
                            div()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(
                                    Switch::new(SharedString::from(format!("sel-{sel_uid}")))
                                        .checked(picked)
                                        .on_change(cx.listener(move |this, checked, _, cx| {
                                            cx.stop_propagation();
                                            this.set_mark(
                                                format!("sel-{sel_uid}"),
                                                if *checked { "1" } else { "0" },
                                            );
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .text_color(ink(cx))
                                    .text_ellipsis()
                                    .child(profile.name.clone()),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(kind_badge)
                                    .children(active_pill),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(2.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(remote, |row| {
                        row.child(
                            Button::new(SharedString::from(format!("upd-{uid}")))
                                .xsmall()
                                .ghost()
                                .icon(IconName::RefreshCw)
                                .loading(busy)
                                .tooltip(self.say("刷新订阅", "Update profile"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.request(
                                        format!("profile:{upd_uid}"),
                                        Cmd::UpdateProfile {
                                            uid: upd_uid.clone(),
                                            via: "saved".into(),
                                        },
                                    );
                                    cx.notify();
                                })),
                        )
                    })
                    .when(busy && !remote, |row| row.child(widgets::spin()))
                    .when(total_in_section > 1, |row| {
                        row.child(
                            Button::new(SharedString::from(format!("reorder-up-{uid}")))
                                .xsmall()
                                .ghost()
                                .icon(IconName::ArrowUp)
                                .disabled(index == 0)
                                .tooltip(self.say("上移", "Move up"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.send(Cmd::ReorderProfile {
                                        uid: up_uid.clone(),
                                        up: true,
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("reorder-down-{uid}")))
                                .xsmall()
                                .ghost()
                                .icon(IconName::ArrowDown)
                                .disabled(index + 1 >= total_in_section)
                                .tooltip(self.say("下移", "Move down"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.send(Cmd::ReorderProfile {
                                        uid: down_uid.clone(),
                                        up: false,
                                    });
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("prof-more-{uid}")))
                            .xsmall()
                            .ghost()
                            .icon(IconName::Ellipsis)
                            .tooltip(self.say("更多操作", "More actions"))
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                profile_context_menu(
                                    menu,
                                    app.clone(),
                                    menu_profile.clone(),
                                    batch,
                                    labels.clone(),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn profile_dialog(&mut self, kind: &str, cx: &mut Context<Self>) -> AnyElement {
        match kind {
            "new" => self.create_profile_modal(cx),
            "info" => self.edit_info_modal(cx),
            "qr" => self.qr_share_modal(cx),
            "batch-delete" => self.batch_delete_confirm_modal(cx),
            _ => self.delete_confirm_modal(cx),
        }
    }

    fn create_profile_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let kind = {
            let value = self.mark_text("profile-kind");
            if value.is_empty() {
                "remote".to_string()
            } else {
                value
            }
        };
        let kinds = [
            ("remote", IconName::Cloud, self.say("远程订阅", "Remote")),
            ("local", IconName::HardDrive, self.say("本地配置", "Local")),
            ("merge", IconName::GitMerge, self.say("覆写配置", "Extend Config")),
            ("script", IconName::CodeXml, self.say("扩展脚本", "Extend Script")),
        ];
        let body = v_flex()
            .w_full()
            .gap_3()
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted(cx))
                            .child(self.say("配置类型", "Profile Type")),
                    )
                    .child(
                        h_flex().gap(px(6.)).flex_wrap().children(kinds.into_iter().map(
                            |(id, icon, label)| {
                                let selected = kind == id;
                                let id_owned = id.to_string();
                                let mut button = Button::new(SharedString::from(format!("kind-{id}")))
                                    .small()
                                    .icon(icon)
                                    .label(label);
                                button = if selected {
                                    button.primary()
                                } else {
                                    button.ghost()
                                };
                                button.on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_mark("profile-kind", id_owned.clone());
                                    cx.notify();
                                }))
                            },
                        )),
                    ),
            )
            .when(kind == "remote", |col| {
                col.child(
                    v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("订阅链接", "Subscription URL")),
                        )
                        .child(Input::new(&self.url_input).small())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(subtle(cx))
                                .child(self.say(
                                    "输入 http:// 或 https:// 订阅地址，将自动拉取配置。",
                                    "Enter an http:// or https:// subscription URL to import.",
                                )),
                        ),
                )
            })
            .when(kind != "remote", |col| {
                col.child(
                    v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .child(self.say("名称", "Name")),
                        )
                        .child(Input::new(&self.name_input).small())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(subtle(cx))
                                .child(self.say(
                                    "留空将自动使用当前类型的默认名称。",
                                    "Leave blank to use the default name for this type.",
                                )),
                        ),
                )
            });

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("create-cancel")
                    .small()
                    .ghost()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("create-save")
                    .loading(self.busy("profile-create") || self.busy("profile-import"))
                    .small()
                    .primary()
                    .icon(if kind == "remote" {
                        IconName::Download
                    } else {
                        IconName::Check
                    })
                    .label(if kind == "remote" {
                        self.say("导入", "Import")
                    } else {
                        self.say("创建", "Create")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let kind = {
                            let value = this.mark_text("profile-kind");
                            if value.is_empty() {
                                "remote".to_string()
                            } else {
                                value
                            }
                        };
                        if kind == "remote" {
                            let text = this.url_input.read(cx).value().to_string();
                            if !text.trim().is_empty() {
                                this.import_source(text);
                                this.close_profile_dialog();
                            } else {
                                this.toast(
                                    false,
                                    this.say("请输入订阅链接", "Enter a subscription URL"),
                                );
                            }
                        } else {
                            let typed = this.name_input.read(cx).value().trim().to_string();
                            let name = if typed.is_empty() {
                                this.kind_heading(&kind).to_string()
                            } else {
                                typed
                            };
                            this.request("profile-create", Cmd::CreateProfile { kind, name });
                            this.close_profile_dialog();
                        }
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "profile-new",
            460.,
            420.,
            self.say("新建配置", "Create Profile"),
            Some((IconName::FilePlus, accent(cx))),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.close_profile_dialog();
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn edit_info_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let uid = self.mark_text("dialog-uid");
        let profile = self
            .snap
            .profiles
            .iter()
            .find(|item| item.uid == uid)
            .cloned();
        let Some(profile) = profile else {
            self.close_profile_dialog();
            return div().into_any_element();
        };

        let remote = profile.kind == "remote" || !profile.url.is_empty();
        let save_uid = profile.uid.clone();
        let kind_label = if profile.kind == "local" {
            self.say("本地", "Local")
        } else {
            self.say("远程", "Remote")
        };

        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted(cx))
                            .child(self.say("类型", "Type")),
                    )
                    .child(status_pill(kind_label, accent(cx))),
            )
            .child(form_field(
                self.say("名称", "Name"),
                Input::new(&self.name_input).small(),
                cx,
            ))
            .child(form_field(
                self.say("描述", "Description"),
                Input::new(&self.desc_input).small(),
                cx,
            ))
            .when(remote, |col| {
                col.child(form_field(
                    self.say("订阅链接", "Subscription URL"),
                    Input::new(&self.url_input).small(),
                    cx,
                ))
                .child(form_field(
                    self.say("用户代理 (User-Agent)", "User Agent"),
                    Input::new(&self.ua_input).small(),
                    cx,
                ))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            div().flex_1().child(form_field(
                                self.say("请求超时（秒）", "Timeout (s)"),
                                Input::new(&self.timeout_input).small(),
                                cx,
                            )),
                        )
                        .child(
                            div().flex_1().child(form_field(
                                self.say("更新间隔（分钟）", "Interval (min)"),
                                Input::new(&self.interval_input).small(),
                                cx,
                            )),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(8.))
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(well_bg(cx).opacity(0.65))
                        .border_1()
                        .border_color(line(cx))
                        .child(form_switch(
                            self,
                            "form-with",
                            "form-self",
                            self.say("使用系统代理更新", "Use System Proxy"),
                            cx,
                        ))
                        .child(form_switch(
                            self,
                            "form-self",
                            "form-with",
                            self.say("使用内核代理更新", "Use Clash Proxy"),
                            cx,
                        ))
                        .child(form_switch(
                            self,
                            "form-cert",
                            "",
                            self.say(
                                "允许无效证书（危险）",
                                "Allow Invalid Certificates (Danger)",
                            ),
                            cx,
                        ))
                        .child(form_switch(
                            self,
                            "form-auto",
                            "",
                            self.say("允许自动更新", "Allow Auto Update"),
                            cx,
                        )),
                )
            });

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new(SharedString::from(format!("cancel-info-{uid}")))
                    .small()
                    .ghost()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("save-info-{uid}")))
                    .small()
                    .primary()
                    .icon(IconName::Check)
                    .label(self.say("保存", "Save"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let name = this.name_input.read(cx).value().trim().to_string();
                        let url = this.url_input.read(cx).value().trim().to_string();
                        if name.is_empty() {
                            this.toast(false, this.say("请填写名称", "Enter a name"));
                        } else if remote && url.is_empty() {
                            this.toast(
                                false,
                                this.say("请输入订阅链接", "Enter a subscription URL"),
                            );
                        } else {
                            this.send(Cmd::SaveProfileForm(ProfileForm {
                                uid: save_uid.clone(),
                                name,
                                desc: this.desc_input.read(cx).value().trim().to_string(),
                                url,
                                user_agent: this.ua_input.read(cx).value().trim().to_string(),
                                update_interval: this
                                    .interval_input
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse()
                                    .unwrap_or(0),
                                timeout_seconds: this
                                    .timeout_input
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse()
                                    .unwrap_or(0),
                                with_proxy: this.marked("form-with"),
                                self_proxy: this.marked("form-self"),
                                invalid_certs: this.marked("form-cert"),
                                allow_auto: this.marked("form-auto"),
                            }));
                            this.close_profile_dialog();
                        }
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "profile-info",
            480.,
            440.,
            self.say("编辑配置信息", "Edit Profile Info"),
            Some((IconName::SquarePen, accent(cx))),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.close_profile_dialog();
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn qr_share_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let uid = self.mark_text("dialog-uid");
        let profile = self
            .snap
            .profiles
            .iter()
            .find(|item| item.uid == uid)
            .cloned();
        let Some(profile) = profile else {
            self.close_profile_dialog();
            return div().into_any_element();
        };
        let raw_url = profile.url.clone();
        let qr_url = share_link(&profile.url, &profile.name);
        let prof_name = profile.name.clone();
        let copy_url = if !raw_url.is_empty() {
            raw_url.clone()
        } else {
            qr_url.clone()
        };

        let body = v_flex()
            .w_full()
            .items_center()
            .gap_3()
            .when(!prof_name.is_empty(), |col| {
                col.child(
                    div()
                        .max_w_full()
                        .text_sm()
                        .font_semibold()
                        .text_color(ink(cx))
                        .text_ellipsis()
                        .child(prof_name),
                )
            })
            .child(qr_block(&qr_url, cx))
            .when(!copy_url.is_empty(), |col| {
                col.child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .bg(well_bg(cx))
                        .border_1()
                        .border_color(line(cx))
                        .text_size(px(11.))
                        .text_color(muted(cx))
                        .text_ellipsis()
                        .child(copy_url.clone()),
                )
            });

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("close-qr-modal")
                    .small()
                    .ghost()
                    .label(self.say("关闭", "Close"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .when(!copy_url.is_empty(), |row| {
                row.child(
                    Button::new("copy-sub-url")
                        .small()
                        .primary()
                        .icon(IconName::Copy)
                        .label(self.say("复制订阅链接", "Copy URL"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_url.clone()));
                            this.toast(
                                true,
                                this.say("已复制订阅链接", "Subscription URL copied"),
                            );
                            cx.notify();
                        })),
                )
            })
            .into_any_element();

        modal_shell(
            "profile-qr",
            400.,
            480.,
            self.say("订阅二维码", "Subscription QR Code"),
            Some((IconName::QrCode, accent(cx))),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.close_profile_dialog();
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn delete_confirm_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let uid = self.mark_text("dialog-uid");
        let profile = self
            .snap
            .profiles
            .iter()
            .find(|item| item.uid == uid)
            .cloned();
        let Some(profile) = profile else {
            self.close_profile_dialog();
            return div().into_any_element();
        };
        let uid_yes = profile.uid.clone();

        let body = v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(danger_color().opacity(0.09))
                    .border_1()
                    .border_color(danger_color().opacity(0.26))
                    .child(
                        div()
                            .pt(px(1.))
                            .text_color(danger_color())
                            .child(Icon::new(IconName::CircleAlert).small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(ink(cx))
                                    .text_ellipsis()
                                    .child(profile.name),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(muted(cx))
                                    .child(self.say(
                                        "确定要删除此订阅配置吗？此操作不可恢复。",
                                        "Are you sure you want to delete this profile? This action cannot be undone.",
                                    )),
                            ),
                    ),
            );

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new(SharedString::from(format!("no-del-{uid}")))
                    .small()
                    .ghost()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("yes-del-{uid_yes}")))
                    .small()
                    .danger()
                    .icon(IconName::Trash)
                    .label(self.say("确认删除", "Delete"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.close_profile_dialog();
                        this.request(
                            format!("profile:{uid_yes}"),
                            Cmd::DeleteProfile(uid_yes.clone()),
                        );
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "profile-delete",
            400.,
            280.,
            self.say("确认删除", "Confirm Deletion"),
            Some((IconName::Trash, danger_color())),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.close_profile_dialog();
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
    }

    fn batch_delete_confirm_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity();
        let picked = self
            .selectable_profiles()
            .into_iter()
            .filter(|item| self.marked(&format!("sel-{}", item.uid)))
            .collect::<Vec<_>>();
        if picked.is_empty() {
            self.close_profile_dialog();
            return div().into_any_element();
        }
        let count = picked.len();
        let preview_names: Vec<String> = picked.iter().take(4).map(|p| p.name.clone()).collect();
        let overflow = count.saturating_sub(preview_names.len());
        let prompt = if self.en() {
            format!(
                "Are you sure you want to delete {count} selected profile(s)? This action cannot be undone."
            )
        } else {
            format!("确定要删除选中的 {count} 个订阅配置吗？此操作不可恢复。")
        };

        let body = v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(danger_color().opacity(0.09))
                    .border_1()
                    .border_color(danger_color().opacity(0.26))
                    .child(
                        div()
                            .pt(px(1.))
                            .text_color(danger_color())
                            .child(Icon::new(IconName::CircleAlert).small()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(ink(cx))
                                    .child(prompt),
                            )
                            .child(
                                v_flex()
                                    .w_full()
                                    .gap(px(2.))
                                    .children(preview_names.into_iter().map(|name| {
                                        div()
                                            .text_xs()
                                            .text_color(muted(cx))
                                            .text_ellipsis()
                                            .child(format!("• {name}"))
                                    }))
                                    .when(overflow > 0, |col| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(subtle(cx))
                                                .child(if self.en() {
                                                    format!("… and {overflow} more")
                                                } else {
                                                    format!("… 以及另外 {overflow} 个")
                                                }),
                                        )
                                    }),
                            ),
                    ),
            );

        let footer = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("batch-del-cancel")
                    .small()
                    .ghost()
                    .label(self.say("取消", "Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("batch-del-confirm")
                    .small()
                    .danger()
                    .icon(IconName::Trash)
                    .label(self.say("确认删除", "Delete"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let targets = this
                            .selectable_profiles()
                            .into_iter()
                            .filter(|item| this.marked(&format!("sel-{}", item.uid)))
                            .map(|item| (item.uid, item.current))
                            .collect::<Vec<_>>();
                        let reload = targets.iter().any(|(_, on)| *on);
                        for (uid, _) in targets {
                            this.request(format!("profile:{uid}"), Cmd::DeleteProfile(uid));
                        }
                        if reload {
                            this.request("reload", Cmd::ReloadRuntime);
                        }
                        this.clear_selection();
                        this.set_mark("profile-batch", "0");
                        this.close_profile_dialog();
                        cx.notify();
                    })),
            )
            .into_any_element();

        modal_shell(
            "profile-batch-delete",
            420.,
            320.,
            self.say("批量删除确认", "Confirm Batch Deletion"),
            Some((IconName::Trash, danger_color())),
            move |_, cx| {
                app.update(cx, |this, cx| {
                    this.close_profile_dialog();
                    cx.notify();
                });
            },
            body,
            Some(footer),
            cx,
        )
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
        Self::hint_lines(kind, uid)
            .map(|(zh, en)| self.say(zh, en).to_string())
            .unwrap_or_default()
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
            (false, "remote") => "远程订阅",
            (true, "remote") => "Remote Profiles",
            (false, "local") => "本地配置",
            (true, "local") => "Local Profiles",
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

    pub(crate) fn import_source(&mut self, text: String) {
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
            self.toast(
                false,
                self.say("仅支持 YAML 文件", "Only YAML Files Supported"),
            );
        }
    }
}

fn form_field(
    label: &str,
    control: impl IntoElement,
    cx: &gpui_kit::App,
) -> AnyElement {
    v_flex()
        .w_full()
        .gap(px(5.))
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(muted(cx))
                .child(label.to_string()),
        )
        .child(control)
        .into_any_element()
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
        home: app.say("首页", "Home").to_string(),
        select: app.say("使用", "Select").to_string(),
        qr: app.say("分享二维码", "Share QR Code").to_string(),
        info: app.say("编辑信息", "Edit Info").to_string(),
        file: app.say("编辑文件", "Edit File").to_string(),
        rules: app.say("编辑规则", "Edit Rules").to_string(),
        proxies: app.say("编辑节点", "Edit Proxies").to_string(),
        groups: app.say("编辑代理组", "Edit Proxy Groups").to_string(),
        merge: app.say("扩展覆写配置", "Extend Config").to_string(),
        script: app.say("扩展脚本", "Extend Script").to_string(),
        open: app.say("打开文件", "Open File").to_string(),
        update: app.say("更新", "Update").to_string(),
        update_proxy: app.say("更新（代理）", "Update via Proxy").to_string(),
        delete: app.say("删除", "Delete").to_string(),
    }
}

fn menu_act(
    app: &Entity<VergeApp>,
    icon: IconName,
    label: impl Into<SharedString>,
    action: impl Fn(&mut VergeApp, &mut Window, &mut Context<VergeApp>) + 'static,
) -> PopupMenuItem {
    let app = app.clone();
    PopupMenuItem::new(label)
        .icon(icon)
        .on_click(move |_, window, cx| {
            app.update(cx, |this, cx| {
                action(this, window, cx);
                cx.notify();
            });
        })
}

fn danger_act(
    app: &Entity<VergeApp>,
    icon: IconName,
    label: String,
    action: impl Fn(&mut VergeApp, &mut Window, &mut Context<VergeApp>) + 'static,
) -> PopupMenuItem {
    let app = app.clone();
    let shown = label.clone();
    PopupMenuItem::element(move |_, _| {
        div()
            .text_color(danger_color())
            .child(shown.clone())
    })
    .icon(Icon::new(icon).text_color(danger_color()))
    .on_click(move |_, window, cx| {
        app.update(cx, |this, cx| {
            action(this, window, cx);
            cx.notify();
        });
    })
}

fn profile_context_menu(
    menu: PopupMenu,
    app: Entity<VergeApp>,
    profile: ProfileCard,
    batch: bool,
    labels: ProfileMenuLabels,
) -> PopupMenu {
    let mut menu = menu.min_w(px(184.)).scrollable(true).max_h(px(480.));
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
        menu = menu.item(menu_act(&app, IconName::FileCode, labels.file.clone(), move |this, _, _| {
            this.open_text(&uid, &label, hint)
        }));
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, IconName::ExternalLink, labels.open.clone(), move |this, _, _| {
            this.request(format!("profile-open:{uid}"), Cmd::OpenProfileFile(uid.clone()));
        }));
        return menu;
    }

    if !profile.home.is_empty() {
        let home = profile.home.clone();
        menu = menu.item(menu_act(&app, IconName::House, labels.home.clone(), move |_, _, _| {
            open_url(&home)
        }));
    }
    let uid = profile.uid.clone();
    menu = menu.item(menu_act(&app, IconName::Check, labels.select.clone(), move |this, _, _| {
        this.request(format!("profile:{uid}"), Cmd::ActivateProfile(uid.clone()));
    }));
    if !profile.url.is_empty() {
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, IconName::QrCode, labels.qr.clone(), move |this, _, _| {
            this.set_mark("profile-new", "0");
            this.set_mark("profile-dialog", "qr");
            this.set_mark("dialog-uid", uid.clone());
        }));
    }
    menu = menu.item(PopupMenuItem::separator());

    let info = profile.clone();
    menu = menu.item(menu_act(&app, IconName::Pencil, labels.info.clone(), move |this, window, cx| {
        this.begin_info(&info, window, cx)
    }));
    let uid = profile.uid.clone();
    let label = labels.file.clone();
    menu = menu.item(menu_act(&app, IconName::FileText, labels.file.clone(), move |this, _, _| {
        this.open_text(&uid, &label, "")
    }));
    let uid = profile.uid.clone();
    let label = labels.rules.clone();
    menu = menu.item(menu_act(&app, IconName::List, labels.rules.clone(), move |this, _, _| {
        this.open_chain(&uid, "rules", &label, "")
    }));
    let uid = profile.uid.clone();
    let label = labels.proxies.clone();
    menu = menu.item(menu_act(&app, IconName::Server, labels.proxies.clone(), move |this, _, _| {
        this.open_chain(&uid, "proxies", &label, "")
    }));
    let uid = profile.uid.clone();
    let label = labels.groups.clone();
    menu = menu.item(menu_act(&app, IconName::Layers, labels.groups.clone(), move |this, _, _| {
        this.open_chain(&uid, "groups", &label, "")
    }));
    let uid = profile.uid.clone();
    let label = labels.merge.clone();
    menu = menu.item(menu_act(&app, IconName::GitMerge, labels.merge.clone(), move |this, _, _| {
        this.open_chain(&uid, "merge", &label, "profile-merge")
    }));
    let uid = profile.uid.clone();
    let label = labels.script.clone();
    menu = menu.item(menu_act(&app, IconName::CodeXml, labels.script.clone(), move |this, _, _| {
        this.open_chain(&uid, "script", &label, "profile-script")
    }));
    let uid = profile.uid.clone();
    menu = menu.item(menu_act(&app, IconName::ExternalLink, labels.open.clone(), move |this, _, _| {
        this.request(format!("profile-open:{uid}"), Cmd::OpenProfileFile(uid.clone()));
    }));

    if !profile.url.is_empty() {
        menu = menu.item(PopupMenuItem::separator());
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(&app, IconName::RefreshCw, labels.update.clone(), move |this, _, _| {
            this.request(
                format!("profile:{uid}"),
                Cmd::UpdateProfile {
                    uid: uid.clone(),
                    via: "direct".into(),
                },
            );
        }));
        let uid = profile.uid.clone();
        menu = menu.item(menu_act(
            &app,
            IconName::Globe,
            labels.update_proxy.clone(),
            move |this, _, _| {
                this.request(
                    format!("profile:{uid}"),
                    Cmd::UpdateProfile {
                        uid: uid.clone(),
                        via: "proxy".into(),
                    },
                );
            },
        ));
    }

    menu = menu.item(PopupMenuItem::separator());
    let uid = profile.uid.clone();
    let kind = profile.kind.clone();
    menu.item(danger_act(&app, IconName::Trash, labels.delete.clone(), move |this, _, _| {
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
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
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
        return app
            .say("自动更新已禁用", "Auto update disabled")
            .to_string();
    }
    if profile.option.update_interval == 0 {
        return app.say("未设置定时更新", "No schedule").to_string();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs() as i64)
        .unwrap_or(0);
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
        format!(
            "{} {}h {}m",
            app.say("下次更新", "Next up"),
            mins / 60,
            mins % 60
        )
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
        return if english {
            "just now".into()
        } else {
            "刚刚".into()
        };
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

fn form_switch(
    app: &VergeApp,
    key: &str,
    other: &str,
    label: &str,
    cx: &mut Context<VergeApp>,
) -> AnyElement {
    let key_owned = key.to_string();
    let other_owned = other.to_string();
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_2()
        .child(div().text_xs().text_color(ink(cx)).child(label.to_string()))
        .child(
            Switch::new(SharedString::from(format!("switch-{key_owned}")))
                .checked(app.marked(key))
                .on_change(cx.listener(move |this, on, _, cx| {
                    cx.stop_propagation();
                    this.set_mark(key_owned.clone(), if *on { "1" } else { "0" });
                    if *on && !other_owned.is_empty() {
                        this.set_mark(other_owned.clone(), "0");
                    }
                    cx.notify();
                })),
        )
        .into_any_element()
}

fn qr_block(url: &str, cx: &mut Context<VergeApp>) -> AnyElement {
    let Ok(code) = QrCode::new(url.as_bytes()) else {
        return div()
            .text_xs()
            .text_color(muted(cx))
            .child(url.to_string())
            .into_any_element();
    };
    let width = code.width();
    let cell = if width > 55 {
        2.5
    } else if width > 40 {
        3.0
    } else {
        4.0
    };
    let total = width as f32 * cell;
    let dark_cells: Vec<bool> = code
        .to_colors()
        .into_iter()
        .map(|c| matches!(c, qrcode::Color::Dark))
        .collect();

    // Paint the entire QR matrix on one canvas instead of mounting thousands of per-module divs.
    let qr_canvas = gpui_kit::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let fg: gpui_kit::Hsla = rgb(0x111111).into();
            for y in 0..width {
                let row_offset = y * width;
                let mut x = 0;
                while x < width {
                    if !dark_cells[row_offset + x] {
                        x += 1;
                        continue;
                    }
                    let start_x = x;
                    while x < width && dark_cells[row_offset + x] {
                        x += 1;
                    }
                    let rect = gpui_kit::Bounds::new(
                        gpui_kit::point(
                            bounds.origin.x + px(start_x as f32 * cell),
                            bounds.origin.y + px(y as f32 * cell),
                        ),
                        gpui_kit::size(px((x - start_x) as f32 * cell), px(cell)),
                    );
                    window.paint_quad(gpui_kit::fill(rect, fg));
                }
            }
        },
    )
    .w(px(total))
    .h(px(total));

    div()
        .p(px(14.))
        .bg(rgb(0xFFFFFF))
        .rounded(px(14.))
        .border_1()
        .border_color(line(cx))
        .child(qr_canvas)
        .into_any_element()
}

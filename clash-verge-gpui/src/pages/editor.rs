use crate::style::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Context, IntoElement, ParentElement, SharedString, Window, div, px};
use serde_yaml_ng::{Mapping, Value};

use crate::app::{VergeApp, set_input};
use crate::model::*;
use crate::widgets::{card_bg, line, muted};

const RULE_TYPES: &[&str] = &[
    "DOMAIN",
    "DOMAIN-SUFFIX",
    "DOMAIN-KEYWORD",
    "DOMAIN-REGEX",
    "GEOSITE",
    "GEOIP",
    "SRC-GEOIP",
    "IP-ASN",
    "SRC-IP-ASN",
    "IP-CIDR",
    "IP-CIDR6",
    "SRC-IP-CIDR",
    "IP-SUFFIX",
    "SRC-IP-SUFFIX",
    "SRC-PORT",
    "DST-PORT",
    "IN-PORT",
    "DSCP",
    "PROCESS-NAME",
    "PROCESS-PATH",
    "PROCESS-NAME-REGEX",
    "PROCESS-PATH-REGEX",
    "NETWORK",
    "UID",
    "IN-TYPE",
    "IN-USER",
    "IN-NAME",
    "SUB-RULE",
    "RULE-SET",
    "AND",
    "OR",
    "NOT",
    "MATCH",
];
const NODE_TYPES: &[&str] = &["ss", "vmess", "vless", "trojan", "hysteria2", "tuic", "socks5", "http"];
const GROUP_TYPES: &[&str] = &["select", "url-test", "fallback", "load-balance", "relay"];

impl VergeApp {
    pub(crate) fn profile_editor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_editor();
        match self.mark_text("profile-editor").as_str() {
            "nodes" => self.node_editor(cx),
            "groups" => self.group_editor(cx),
            _ => self.rule_editor(cx),
        }
    }

    fn ensure_editor(&mut self) {
        let kind = self.mark_text("profile-editor");
        let stamp = cache_stamp(&self.viewer_cache, self.viewer_uid.as_deref().unwrap_or(""), &kind);
        if self.marked("editor-ready") && self.mark_text("editor-source") == stamp {
            return;
        }
        let value = serde_yaml_ng::from_str::<Value>(&self.viewer_cache).unwrap_or(Value::Mapping(Mapping::new()));
        let root = value.as_mapping();
        let merge_file = looks_merge(root);
        let (primary_key, merge) = match kind.as_str() {
            "nodes" => {
                if root.is_some_and(|map| map.contains_key(Value::String("proxies".into()))) || !merge_file {
                    ("proxies", false)
                } else {
                    ("prepend", true)
                }
            }
            "groups" => {
                if root.is_some_and(|map| map.contains_key(Value::String("proxy-groups".into()))) || !merge_file {
                    ("proxy-groups", false)
                } else {
                    ("prepend", true)
                }
            }
            _ => {
                if root.is_some_and(|map| map.contains_key(Value::String("rules".into()))) || !merge_file {
                    ("rules", false)
                } else {
                    ("prepend", true)
                }
            }
        };
        self.editor_primary = rows_of(root, primary_key, &kind);
        if merge {
            self.editor_extra = rows_of(root, "append", &kind);
            self.editor_removed = removed_of(root);
            self.set_mark("editor-shape", "merge");
        } else {
            self.editor_extra.clear();
            self.editor_removed.clear();
            self.set_mark("editor-shape", "list");
            self.set_mark("editor-key", primary_key);
        }
        self.set_mark("editor-bucket", "primary");
        self.set_mark("editor-index", "");
        self.set_mark("group-lazy", "0");
        self.set_mark("group-udp", "0");
        self.set_mark("group-hidden", "0");
        self.set_mark("rule-resolve", "0");
        self.set_mark("editor-source", stamp);
        self.set_mark("editor-ready", "1");
    }

    fn rule_editor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let picked = {
            let current = self.mark_text("rule-type");
            if current.is_empty() {
                "DOMAIN-SUFFIX".to_string()
            } else {
                current
            }
        };
        self.list_editor(
            cx,
            self.say("编辑规则", "Edit Rules"),
            &picked,
            RULE_TYPES,
            "rule-type",
            self.say("规则内容", "Rule Content"),
            self.say("代理策略", "Proxy Policy"),
            "",
        )
    }

    fn node_editor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let picked = {
            let current = self.mark_text("node-type");
            if current.is_empty() { "ss".to_string() } else { current }
        };
        self.list_editor(
            cx,
            self.say("编辑节点", "Edit Proxies"),
            &picked,
            NODE_TYPES,
            "node-type",
            self.say(
                "多条 URI 请使用换行分隔（支持 Base64 编码）",
                "Use newlines for multiple uri(Base64 encoding supported)",
            ),
            self.say("端口", "Port"),
            self.say("名称", "Name"),
        )
    }

    fn group_editor(&mut self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let picked = {
            let current = self.mark_text("group-type");
            if current.is_empty() {
                "select".to_string()
            } else {
                current
            }
        };
        self.list_editor(
            cx,
            self.say("编辑代理组", "Edit Proxy Groups"),
            &picked,
            GROUP_TYPES,
            "group-type",
            self.say("引入代理", "Use Proxies"),
            self.say("代理组图标", "Proxy Group Icon"),
            self.say("代理组组名", "Group Name"),
        )
    }

    fn list_editor(
        &mut self,
        cx: &mut Context<Self>,
        title: &str,
        picked: &str,
        types: &[&str],
        type_mark: &str,
        second: &str,
        third: &str,
        first: &str,
    ) -> gpui_kit::AnyElement {
        let kind = self.mark_text("profile-editor");
        let merge = self.mark_text("editor-shape") == "merge";
        let bucket = {
            let value = self.mark_text("editor-bucket");
            if value.is_empty() { "primary".to_string() } else { value }
        };
        let rows = match bucket.as_str() {
            "append" => self.editor_extra.clone(),
            "delete" => self
                .editor_removed
                .iter()
                .map(|item| EditorRow {
                    title: item.clone(),
                    ..EditorRow::default()
                })
                .collect(),
            _ => self.editor_primary.clone(),
        };
        let type_mark = type_mark.to_string();
        let kind_owned = kind.clone();
        let show_content = !(kind == "rules" && picked == "MATCH");
        let policies = if kind == "rules" {
            policy_names(&self.snap.groups)
        } else {
            Vec::new()
        };
        let has_policies = !policies.is_empty();
        let no_resolve = kind == "rules" && no_resolve_type(picked);
        v_flex()
            .flex_1()
            .overflow_y_scrollbar()
            .gap_2()
            .child(div().text_sm().font_semibold().child(title.to_string()))
            .when(merge, |this| {
                let bucket = bucket.clone();
                this.child(
                    h_flex()
                        .gap_1()
                        .children(["primary", "append", "delete"].into_iter().map(|id| {
                            let label = match id {
                                "append" => self.say("添加后置规则", "Append Rule"),
                                "delete" => self.say("删除", "Delete"),
                                _ => self.say("添加前置规则", "Prepend Rule"),
                            };
                            let label = if kind_owned == "nodes" {
                                match id {
                                    "append" => self.say("添加后置代理节点", "Append Proxy"),
                                    "delete" => self.say("删除", "Delete"),
                                    _ => self.say("添加前置代理节点", "Prepend Proxy"),
                                }
                            } else if kind_owned == "groups" {
                                match id {
                                    "append" => self.say("添加后置代理组", "Append Group"),
                                    "delete" => self.say("删除", "Delete"),
                                    _ => self.say("添加前置代理组", "Prepend Group"),
                                }
                            } else {
                                label
                            };
                            let selected = bucket == id;
                            let id = id.to_string();
                            let mut button = Button::new(SharedString::from(format!("bucket-{id}")))
                                .xsmall()
                                .label(label);
                            button = if selected { button.primary() } else { button.ghost() };
                            button.on_click(cx.listener(move |this, _, _, cx| {
                                this.set_mark("editor-bucket", id.clone());
                                cx.notify();
                            }))
                        })),
                )
            })
            .child(div().text_xs().text_color(muted(cx)).child(if kind == "rules" {
                self.say("规则类型", "Rule Type").to_string()
            } else if kind == "groups" {
                self.say("代理组类型", "Group Type").to_string()
            } else {
                self.say("类型", "Type").to_string()
            }))
            .child(h_flex().gap_1().flex_wrap().children(types.iter().map(|item| {
                let selected = picked == *item;
                let item = (*item).to_string();
                let mark = type_mark.clone();
                let mut button = Button::new(SharedString::from(format!("etype-{item}")))
                    .xsmall()
                    .label(item.clone());
                button = if selected { button.primary() } else { button.ghost() };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.set_mark(&mark, item.clone());
                    cx.notify();
                }))
            })))
            .when(!first.is_empty(), |this| {
                this.child(div().text_xs().text_color(muted(cx)).child(first.to_string()))
                    .child(Input::new(&self.edit_a).small())
            })
            .when(show_content && !second.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(muted(cx))
                        .whitespace_normal()
                        .child(second.to_string()),
                )
                .child(Input::new(&self.edit_b).small())
            })
            .when(!third.is_empty(), |this| {
                this.child(div().text_xs().text_color(muted(cx)).child(third.to_string()))
                    .child(Input::new(&self.edit_c).small())
            })
            .when(has_policies, |this| {
                this.child(
                    h_flex()
                        .gap_1()
                        .flex_wrap()
                        .children(policies.into_iter().enumerate().map(|(index, name)| {
                            let mut button = Button::new(SharedString::from(format!("policy-{index}")))
                                .xsmall()
                                .ghost()
                                .label(name.clone());
                            button.on_click(cx.listener(move |this, _, window, cx| {
                                set_input(&this.edit_c, &name, window, cx);
                                cx.notify();
                            }))
                        })),
                )
            })
            .when(no_resolve, |this| {
                let on = self.marked("rule-resolve");
                let mut button = Button::new("rule-resolve")
                    .xsmall()
                    .label(self.say("跳过 DNS 解析", "No Resolve"));
                button = if on { button.primary() } else { button.ghost() };
                this.child(button.on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_mark("rule-resolve");
                    cx.notify();
                })))
            })
            .when(kind == "groups", |this| this.child(self.group_toggles(cx)))
            .child(self.editor_actions(merge, &kind, cx))
            .child(if rows.is_empty() {
                div().into_any_element()
            } else {
                self.editor_rows(rows, cx)
            })
            .into_any_element()
    }

    fn group_toggles(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let lazy = self.marked("group-lazy");
        let udp = self.marked("group-udp");
        let hidden = self.marked("group-hidden");
        h_flex()
            .gap_1()
            .flex_wrap()
            .child(self.flag_button("group-lazy", self.say("懒惰状态", "Lazy"), lazy, cx))
            .child(self.flag_button("group-udp", self.say("禁用 UDP", "Disable UDP"), udp, cx))
            .child(self.flag_button("group-hidden", self.say("隐藏代理组", "Hidden"), hidden, cx))
    }

    fn flag_button(&mut self, id: &str, label: &str, on: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let id = id.to_string();
        let mut button = Button::new(SharedString::from(format!("flag-{id}")))
            .xsmall()
            .label(label.to_string());
        button = if on { button.primary() } else { button.ghost() };
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_mark(&id);
            cx.notify();
        }))
    }

    fn editor_actions(&mut self, merge: bool, kind: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let kind_owned = kind.to_string();
        let mut row = h_flex().gap_2().flex_wrap();
        if merge {
            let (prepend, append) = match kind {
                "nodes" => (
                    self.say("添加前置代理节点", "Prepend Proxy"),
                    self.say("添加后置代理节点", "Append Proxy"),
                ),
                "groups" => (
                    self.say("添加前置代理组", "Prepend Group"),
                    self.say("添加后置代理组", "Append Group"),
                ),
                _ => (
                    self.say("添加前置规则", "Prepend Rule"),
                    self.say("添加后置规则", "Append Rule"),
                ),
            };
            row = row
                .child(self.add_button("editor-prepend", prepend, "primary", kind_owned.clone(), cx))
                .child(self.add_button("editor-append", append, "append", kind_owned.clone(), cx))
                .child(self.add_button("editor-delete", self.say("删除", "Delete"), "delete", kind_owned, cx));
        } else {
            let label = match kind {
                "nodes" => self.say("添加前置代理节点", "Prepend Proxy"),
                "groups" => self.say("添加前置代理组", "Prepend Group"),
                _ => self.say("添加前置规则", "Prepend Rule"),
            };
            row = row.child(self.add_button("editor-add", label, "primary", kind_owned, cx));
        }
        row.child(
            Button::new("editor-save")
                .small()
                .primary()
                .label(self.say("保存", "Save"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.save_editor();
                    cx.notify();
                })),
        )
        .child(
            Button::new("editor-cancel")
                .small()
                .ghost()
                .label(self.say("取消", "Cancel"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.viewer_open = false;
                    this.viewer_body = None;
                    this.set_mark("profile-editor", "");
                    this.marks.remove("editor-ready");
                    this.marks.remove("editor-source");
                    cx.notify();
                })),
        )
    }

    fn add_button(
        &mut self,
        id: &str,
        label: &str,
        bucket: &str,
        kind: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let bucket = bucket.to_string();
        let id = SharedString::from(id.to_string());
        Button::new(id)
            .small()
            .ghost()
            .label(label.to_string())
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.add_editor_rows(&kind, &bucket, window, cx) {
                    set_input(&this.edit_a, "", window, cx);
                    set_input(&this.edit_b, "", window, cx);
                    set_input(&this.edit_c, "", window, cx);
                }
                cx.notify();
            }))
    }

    fn editor_rows(&mut self, rows: Vec<EditorRow>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let shown = rows.len().min(500);
        v_flex()
            .gap_1()
            .children(rows.into_iter().take(shown).enumerate().map(|(index, row)| {
                let label = row_label(&row);
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .bg(card_bg(cx))
                    .border_1()
                    .border_color(line(cx))
                    .child(div().flex_1().text_xs().text_ellipsis().child(label))
                    .child(self.row_button(index, true, "↑", cx))
                    .child(self.row_button(index, false, "↓", cx))
                    .child({
                        Button::new(SharedString::from(format!("erow-del-{index}")))
                            .xsmall()
                            .danger()
                            .label(self.say("删除", "Delete"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_editor_row(index);
                                cx.notify();
                            }))
                    })
            }))
            .into_any_element()
    }

    fn row_button(&mut self, index: usize, up: bool, label: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let id = if up {
            format!("erow-up-{index}")
        } else {
            format!("erow-down-{index}")
        };
        Button::new(SharedString::from(id))
            .xsmall()
            .ghost()
            .label(label.to_string())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.move_editor_row(index, up);
                cx.notify();
            }))
    }

    fn add_editor_rows(&mut self, kind: &str, bucket: &str, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = match self.rows_from_form(kind, cx) {
            Ok(rows) => rows,
            Err(message) => {
                self.toast(false, message);
                return false;
            }
        };
        if rows.is_empty() {
            self.toast(false, self.say("规则条件缺失", "Rule Condition Required"));
            return false;
        }
        self.set_mark("editor-bucket", bucket);
        for row in rows {
            self.push_editor_row(bucket, row);
        }
        true
    }

    fn rows_from_form(&mut self, kind: &str, cx: &gpui_kit::App) -> Result<Vec<EditorRow>, String> {
        let first = self.edit_a.read(cx).value().trim().to_string();
        let second = self.edit_b.read(cx).value().trim().to_string();
        let third = self.edit_c.read(cx).value().trim().to_string();
        match kind {
            "nodes" => match node_rows(&first, &second, &third, &{
                let value = self.mark_text("node-type");
                if value.is_empty() { "ss".to_string() } else { value }
            }) {
                Ok(rows) => Ok(rows),
                Err(code) if code == "empty" => Err(self.say("规则条件缺失", "Rule Condition Required").to_string()),
                Err(_) => Err(self.say("无效规则", "Invalid Rule").to_string()),
            },
            "groups" => {
                if first.is_empty() {
                    return Err(self.say("代理组名称不能为空", "Group Name Required").to_string());
                }
                if self.group_name_taken(&first) {
                    return Err(self.say("代理组名称已存在", "Group Name Already Exists").to_string());
                }
                let group_type = {
                    let value = self.mark_text("group-type");
                    if value.is_empty() { "select".to_string() } else { value }
                };
                Ok(vec![EditorRow {
                    title: first.clone(),
                    detail: second,
                    kind: group_type,
                    extra: third,
                    raw: self.group_raw(&first),
                }])
            }
            _ => {
                let rule_type = {
                    let value = self.mark_text("rule-type");
                    if value.is_empty() {
                        "DOMAIN-SUFFIX".to_string()
                    } else {
                        value
                    }
                };
                if rule_type != "MATCH" && second.is_empty() {
                    return Err(self.say("规则条件缺失", "Rule Condition Required").to_string());
                }
                if third.is_empty() {
                    return Err(self.say("无效规则", "Invalid Rule").to_string());
                }
                let mut extra = String::new();
                if self.marked("rule-resolve") && no_resolve_type(&rule_type) {
                    extra = "no-resolve".to_string();
                }
                Ok(vec![EditorRow {
                    title: rule_type,
                    detail: second,
                    kind: third,
                    extra,
                    raw: String::new(),
                }])
            }
        }
    }

    fn group_name_taken(&self, name: &str) -> bool {
        self.editor_primary
            .iter()
            .chain(self.editor_extra.iter())
            .any(|row| row.title == name)
    }

    fn group_raw(&self, name: &str) -> String {
        let mut map = Mapping::new();
        put(&mut map, "name", name);
        if self.marked("group-lazy") {
            map.insert(Value::String("lazy".into()), Value::Bool(true));
        }
        if self.marked("group-udp") {
            map.insert(Value::String("disable-udp".into()), Value::Bool(true));
        }
        if self.marked("group-hidden") {
            map.insert(Value::String("hidden".into()), Value::Bool(true));
        }
        serde_yaml_ng::to_string(&Value::Mapping(map)).unwrap_or_default()
    }

    fn push_editor_row(&mut self, bucket: &str, row: EditorRow) {
        if bucket == "delete" {
            let text = if self.mark_text("profile-editor") == "rules" {
                rule_text(&row)
            } else if row.title.is_empty() {
                row.detail
            } else {
                row.title
            };
            if !text.is_empty() && !self.editor_removed.iter().any(|item| item == &text) {
                self.editor_removed.push(text);
            }
            return;
        }
        let list = if bucket == "append" {
            &mut self.editor_extra
        } else {
            &mut self.editor_primary
        };
        if bucket == "append" {
            list.push(row);
        } else {
            list.insert(0, row);
        }
    }

    fn remove_editor_row(&mut self, index: usize) {
        let bucket = self.mark_text("editor-bucket");
        if bucket == "delete" {
            if index < self.editor_removed.len() {
                self.editor_removed.remove(index);
            }
            return;
        }
        let list = if bucket == "append" {
            &mut self.editor_extra
        } else {
            &mut self.editor_primary
        };
        if index < list.len() {
            list.remove(index);
        }
    }

    fn move_editor_row(&mut self, index: usize, up: bool) {
        let bucket = self.mark_text("editor-bucket");
        if bucket == "delete" {
            swap_strings(&mut self.editor_removed, index, up);
            return;
        }
        let list = if bucket == "append" {
            &mut self.editor_extra
        } else {
            &mut self.editor_primary
        };
        let target = if up { index.saturating_sub(1) } else { index + 1 };
        if target < list.len() && target != index {
            list.swap(index, target);
        }
    }

    fn save_editor(&mut self) {
        let Some(uid) = self.viewer_uid.clone() else {
            self.toast(false, self.say("缺少订阅标识", "The profile identifier is missing"));
            return;
        };
        let mut value = serde_yaml_ng::from_str::<Value>(&self.viewer_cache).unwrap_or(Value::Mapping(Mapping::new()));
        if value.as_mapping().is_none() {
            value = Value::Mapping(Mapping::new());
        }
        let root = value.as_mapping_mut().expect("mapping");
        let kind = self.mark_text("profile-editor");
        let merge = self.mark_text("editor-shape") == "merge";
        if merge {
            insert_rows(root, "prepend", &kind, &self.editor_primary);
            insert_rows(root, "append", &kind, &self.editor_extra);
            root.insert(
                Value::String("delete".into()),
                Value::Sequence(self.editor_removed.iter().cloned().map(Value::String).collect()),
            );
        } else {
            let key = {
                let marked = self.mark_text("editor-key");
                if marked.is_empty() {
                    match kind.as_str() {
                        "nodes" => "proxies",
                        "groups" => "proxy-groups",
                        _ => "rules",
                    }
                    .to_string()
                } else {
                    marked
                }
            };
            insert_rows(root, &key, &kind, &self.editor_primary);
        }
        match serde_yaml_ng::to_string(&value) {
            Ok(body) => {
                let current = self.snap.profiles.iter().any(|item| item.uid == uid && item.current);
                self.viewer_cache = body.clone();
                self.send(Cmd::SaveProfileFile { uid, body });
                if current {
                    self.send(Cmd::ReloadRuntime);
                }
                self.viewer_open = false;
                self.viewer_body = None;
                self.set_mark("profile-editor", "");
                self.marks.remove("editor-ready");
                self.marks.remove("editor-source");
            }
            Err(_) => self.toast(false, self.say("保存订阅失败", "Failed to save profile")),
        }
    }
}

fn looks_merge(root: Option<&Mapping>) -> bool {
    root.is_some_and(|map| {
        map.contains_key(Value::String("prepend".into()))
            || map.contains_key(Value::String("append".into()))
            || map.contains_key(Value::String("delete".into()))
    })
}

fn policy_names(groups: &[ProxyGroup]) -> Vec<String> {
    let mut names = vec![
        "DIRECT".to_string(),
        "REJECT".to_string(),
        "REJECT-DROP".to_string(),
        "PASS".to_string(),
    ];
    for group in groups {
        if !group.name.is_empty() && !names.iter().any(|item| item == &group.name) {
            names.push(group.name.clone());
        }
    }
    names.truncate(40);
    names
}

fn no_resolve_type(kind: &str) -> bool {
    matches!(
        kind,
        "GEOIP" | "IP-ASN" | "IP-CIDR" | "IP-CIDR6" | "IP-SUFFIX" | "RULE-SET"
    )
}

fn cache_stamp(cache: &str, uid: &str, kind: &str) -> String {
    let head: String = cache.chars().take(24).collect();
    let tail: String = cache.chars().rev().take(24).collect();
    format!("{kind}:{uid}:{}:{head}:{tail}", cache.len())
}

fn node_rows(name: &str, field: &str, port: &str, fallback: &str) -> Result<Vec<EditorRow>, String> {
    let parts: Vec<&str> = field.split_whitespace().filter(|item| !item.is_empty()).collect();
    if parts.iter().any(|item| item.contains("://")) {
        let mut rows = Vec::new();
        for part in &parts {
            if !part.contains("://") {
                continue;
            }
            let Some(mut row) = parse_proxy_uri(part) else {
                return Err("invalid".into());
            };
            if rows.is_empty() && parts.len() == 1 && !name.is_empty() {
                row.title = name.to_string();
            }
            rows.push(row);
        }
        return if rows.is_empty() {
            Err("invalid".into())
        } else {
            Ok(rows)
        };
    }
    if name.is_empty() && field.is_empty() {
        return Err("empty".into());
    }
    Ok(vec![EditorRow {
        title: name.to_string(),
        detail: field.to_string(),
        kind: fallback.to_string(),
        extra: port.to_string(),
        raw: String::new(),
    }])
}

fn parse_proxy_uri(uri: &str) -> Option<EditorRow> {
    let (scheme, rest) = uri.trim().split_once("://")?;
    let scheme_lower = scheme.to_ascii_lowercase();
    let mut kind = match scheme_lower.as_str() {
        "hy2" => "hysteria2",
        "socks" => "socks5",
        "https" => "http",
        other => other,
    };
    if !matches!(
        kind,
        "ss" | "vmess" | "vless" | "trojan" | "hysteria2" | "tuic" | "socks5" | "http"
    ) {
        return None;
    }
    let (body, fragment) = rest
        .split_once('#')
        .map(|(body, name)| (body, percent_decode(name)))
        .unwrap_or((rest, String::new()));
    let body = body.split('?').next().unwrap_or(body);
    if kind == "vmess" || !body.contains('@') && !body.contains(':') {
        if let Some(text) = b64_decode(body).and_then(|bytes| String::from_utf8(bytes).ok()) {
            if kind == "vmess" || text.trim_start().starts_with('{') {
                return vmess_row(&text, &fragment);
            }
            return parse_userinfo(&text, kind, &fragment);
        }
    }
    if kind == "vmess" {
        kind = "vmess";
    }
    parse_userinfo(body, kind, &fragment)
}

fn parse_userinfo(body: &str, kind: &str, fragment: &str) -> Option<EditorRow> {
    let (secret, hostport) = body.rsplit_once('@').unwrap_or(("", body));
    let (server, port) = split_host_port(hostport)?;
    let name = if fragment.is_empty() {
        server.clone()
    } else {
        fragment.to_string()
    };
    let mut map = Mapping::new();
    put(&mut map, "name", &name);
    put(&mut map, "type", kind);
    put(&mut map, "server", &server);
    if let Ok(port_num) = port.parse::<i64>() {
        map.insert(Value::String("port".into()), Value::from(port_num));
    }
    if kind == "ss" {
        if let Some((method, password)) = secret.split_once(':') {
            put(&mut map, "cipher", method);
            put(&mut map, "password", password);
        } else {
            put(&mut map, "password", secret);
        }
    } else if kind == "vless" || kind == "vmess" {
        put(&mut map, "uuid", secret);
    } else {
        put(&mut map, "password", secret);
    }
    let raw = serde_yaml_ng::to_string(&Value::Mapping(map)).unwrap_or_default();
    Some(EditorRow {
        title: name,
        detail: server,
        kind: kind.to_string(),
        extra: port,
        raw,
    })
}

fn vmess_row(text: &str, fragment: &str) -> Option<EditorRow> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let server = value
        .get("add")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .to_string();
    if server.is_empty() {
        return None;
    }
    let port = value
        .get("port")
        .map(|item| {
            item.as_i64()
                .map(|n| n.to_string())
                .unwrap_or_else(|| item.as_str().unwrap_or("").to_string())
        })
        .unwrap_or_default();
    let mut name = value.get("ps").and_then(|item| item.as_str()).unwrap_or("").to_string();
    if name.is_empty() {
        name = if fragment.is_empty() {
            server.clone()
        } else {
            fragment.to_string()
        };
    }
    let mut map = Mapping::new();
    put(&mut map, "name", &name);
    put(&mut map, "type", "vmess");
    put(&mut map, "server", &server);
    if let Ok(port_num) = port.parse::<i64>() {
        map.insert(Value::String("port".into()), Value::from(port_num));
    }
    put(
        &mut map,
        "uuid",
        value.get("id").and_then(|item| item.as_str()).unwrap_or(""),
    );
    if let Some(cipher) = value.get("scy").and_then(|item| item.as_str()) {
        put(&mut map, "cipher", cipher);
    }
    let raw = serde_yaml_ng::to_string(&Value::Mapping(map)).unwrap_or_default();
    Some(EditorRow {
        title: name,
        detail: server,
        kind: "vmess".into(),
        extra: port,
        raw,
    })
}

fn split_host_port(text: &str) -> Option<(String, String)> {
    if let Some(rest) = text.strip_prefix('[') {
        let (host, port) = rest.split_once("]:")?;
        return Some((host.to_string(), port.to_string()));
    }
    let (host, port) = text.rsplit_once(':')?;
    if host.is_empty() || port.is_empty() {
        None
    } else {
        Some((host.to_string(), port.to_string()))
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""), 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    fn val(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != b'=')
        .collect();
    if bytes.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < bytes.len() {
        let a = val(bytes[index])?;
        let b = val(bytes[index + 1])?;
        out.push((a << 2) | (b >> 4));
        if index + 2 >= bytes.len() {
            break;
        }
        let c = val(bytes[index + 2])?;
        out.push((b << 4) | (c >> 2));
        if index + 3 >= bytes.len() {
            break;
        }
        let d = val(bytes[index + 3])?;
        out.push((c << 6) | d);
        index += 4;
    }
    Some(out)
}

fn rows_of(root: Option<&Mapping>, key: &str, kind: &str) -> Vec<EditorRow> {
    let Some(seq) = root
        .and_then(|map| map.get(Value::String(key.into())))
        .and_then(|value| value.as_sequence())
    else {
        return Vec::new();
    };
    seq.iter().filter_map(|item| row_from(item, kind)).collect()
}

fn removed_of(root: Option<&Mapping>) -> Vec<String> {
    root.and_then(|map| map.get(Value::String("delete".into())))
        .and_then(|value| value.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|item| {
                    item.as_str().map(|text| text.to_string()).or_else(|| {
                        item.get("name")
                            .and_then(|name| name.as_str())
                            .map(|text| text.to_string())
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn row_from(item: &Value, kind: &str) -> Option<EditorRow> {
    let raw = serde_yaml_ng::to_string(item).unwrap_or_default();
    if kind == "rules" || (kind != "nodes" && kind != "groups" && item.as_str().is_some()) {
        return split_rule(
            &item
                .as_str()
                .map(|text| text.to_string())
                .unwrap_or_else(|| text_field(item, "rule")),
        );
    }
    if kind == "groups" {
        return Some(EditorRow {
            title: text_field(item, "name"),
            detail: list_field(item, "proxies"),
            kind: text_field(item, "type"),
            extra: text_field(item, "icon"),
            raw,
        });
    }
    Some(EditorRow {
        title: text_field(item, "name"),
        detail: text_field(item, "server"),
        kind: text_field(item, "type"),
        extra: text_field(item, "port"),
        raw,
    })
}

fn split_rule(text: &str) -> Option<EditorRow> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    let title = parts.first()?.to_string();
    if title == "MATCH" {
        return Some(EditorRow {
            title,
            detail: String::new(),
            kind: parts.get(1).copied().unwrap_or("").to_string(),
            extra: parts
                .iter()
                .skip(2)
                .copied()
                .filter(|item| !item.is_empty())
                .collect::<Vec<_>>()
                .join(","),
            raw: String::new(),
        });
    }
    Some(EditorRow {
        title,
        detail: parts.get(1).copied().unwrap_or("").to_string(),
        kind: parts.get(2).copied().unwrap_or("").to_string(),
        extra: parts
            .iter()
            .skip(3)
            .copied()
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(","),
        raw: String::new(),
    })
}

fn rule_text(row: &EditorRow) -> String {
    if row.title == "MATCH" {
        let mut text = format!("MATCH,{}", row.kind);
        if !row.extra.is_empty() {
            text.push(',');
            text.push_str(&row.extra);
        }
        return text;
    }
    let mut text = format!("{},{},{}", row.title, row.detail, row.kind);
    if !row.extra.is_empty() {
        text.push(',');
        text.push_str(&row.extra);
    }
    text
}

fn insert_rows(root: &mut Mapping, key: &str, kind: &str, rows: &[EditorRow]) {
    let seq = rows.iter().map(|row| row_value(row, kind)).collect();
    root.insert(Value::String(key.into()), Value::Sequence(seq));
}

fn row_value(row: &EditorRow, kind: &str) -> Value {
    if kind == "rules" || kind.is_empty() {
        return Value::String(rule_text(row));
    }
    let mut map = if row.raw.trim().is_empty() {
        Mapping::new()
    } else {
        serde_yaml_ng::from_str::<Value>(&row.raw)
            .ok()
            .and_then(|value| value.as_mapping().cloned())
            .unwrap_or_default()
    };
    if kind == "groups" {
        put(&mut map, "name", &row.title);
        put(&mut map, "type", &row.kind);
        let members = row
            .detail
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| Value::String(item.into()))
            .collect();
        map.insert(Value::String("proxies".into()), Value::Sequence(members));
        if row.extra.is_empty() {
            map.remove(Value::String("icon".into()));
        } else {
            put(&mut map, "icon", &row.extra);
        }
    } else {
        put(&mut map, "name", &row.title);
        put(&mut map, "type", &row.kind);
        put(&mut map, "server", &row.detail);
        if let Ok(port) = row.extra.parse::<i64>() {
            map.insert(Value::String("port".into()), Value::from(port));
        } else if !row.extra.is_empty() {
            put(&mut map, "port", &row.extra);
        }
    }
    Value::Mapping(map)
}

fn put(map: &mut Mapping, key: &str, value: &str) {
    if !value.is_empty() {
        map.insert(Value::String(key.into()), Value::String(value.into()));
    }
}

fn text_field(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(|value| {
            value
                .as_str()
                .map(|text| text.to_string())
                .or_else(|| value.as_i64().map(|n| n.to_string()))
        })
        .unwrap_or_default()
}

fn list_field(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(|value| value.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
}

fn row_label(row: &EditorRow) -> String {
    if row.extra.chars().all(|ch| ch.is_ascii_digit()) && !row.extra.is_empty() {
        return format!("{}  {}  {}:{}", row.title, row.kind, row.detail, row.extra);
    }
    [
        row.title.as_str(),
        row.kind.as_str(),
        row.detail.as_str(),
        row.extra.as_str(),
    ]
    .into_iter()
    .filter(|item| !item.is_empty())
    .collect::<Vec<_>>()
    .join("  ")
}

fn swap_strings(list: &mut Vec<String>, index: usize, up: bool) {
    let target = if up { index.saturating_sub(1) } else { index + 1 };
    if target < list.len() && target != index {
        list.swap(index, target);
    }
}

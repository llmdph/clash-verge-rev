use crate::style::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement, SharedString, Window,
    div, px,
};
use serde_yaml_ng::{Mapping, Value};

use crate::app::{VergeApp, set_input};
use crate::model::*;
use crate::widgets::{
    accent, card_bg, hover_bg, ink, line, muted, proto_badge, segmented_tabs, subtle,
    warning_color, well_bg,
};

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
    pub(crate) fn profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_editor(window, cx);
        match self.mark_text("profile-editor").as_str() {
            "nodes" => self.node_editor(window, cx),
            "groups" => self.group_editor(window, cx),
            _ => self.rule_editor(cx),
        }
    }

    fn ensure_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.mark_text("profile-editor");
        let stamp = cache_stamp(&self.viewer_cache, self.viewer_uid.as_deref().unwrap_or(""), &kind);
        if self.marked("editor-ready") && self.mark_text("editor-source") == stamp {
            return;
        }
        let (value, parse_failed) = if self.viewer_cache.trim().is_empty() {
            (Value::Mapping(Mapping::new()), false)
        } else {
            match serde_yaml_ng::from_str::<Value>(&self.viewer_cache) {
                Ok(Value::Null) => (Value::Mapping(Mapping::new()), false),
                Ok(v @ Value::Mapping(_)) => (v, false),
                Ok(_) | Err(_) => (Value::Mapping(Mapping::new()), true),
            }
        };
        self.set_mark("editor-parse-err", if parse_failed { "1" } else { "0" });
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
        self.editor_query.clear();
        set_input(&self.edit_find, "", window, cx);
        self.reset_editor_form(window, cx);
        self.set_mark("editor-source", stamp);
        self.set_mark("editor-ready", "1");
    }

    fn reset_editor_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mark("editor-edit", "");
        self.set_mark("editor-edit-bucket", "");
        set_input(&self.edit_a, "", window, cx);
        set_input(&self.edit_b, "", window, cx);
        set_input(&self.edit_c, "", window, cx);
        let node_inputs: Vec<_> = self.node_inputs.values().cloned().collect();
        for input in node_inputs {
            set_input(&input, "", window, cx);
        }
        let group_inputs: Vec<_> = self.group_inputs.values().cloned().collect();
        for input in group_inputs {
            set_input(&input, "", window, cx);
        }
        for flag in [
            "group-lazy",
            "group-udp",
            "group-hidden",
            "group-all",
            "group-all-proxies",
            "group-all-providers",
            "rule-resolve",
            "node-tls",
            "node-skip-cert",
            "node-udp",
            "node-tfo",
            "node-uot",
        ] {
            self.set_mark(flag, "0");
        }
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

    fn node_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_node_inputs(window, cx);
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

    fn group_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.ensure_group_inputs(window, cx);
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
    ) -> AnyElement {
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
        let editing_idx = self.mark_text("editor-edit");
        let is_editing = !editing_idx.is_empty();
        let bucket_idx = match bucket.as_str() {
            "append" => 1,
            "delete" => 2,
            _ => 0,
        };
        let (prepend_tab, append_tab) = match kind_owned.as_str() {
            "nodes" => (
                self.say("前置代理节点", "Prepend Proxy"),
                self.say("后置代理节点", "Append Proxy"),
            ),
            "groups" => (
                self.say("前置代理组", "Prepend Group"),
                self.say("后置代理组", "Append Group"),
            ),
            _ => (
                self.say("前置规则", "Prepend Rule"),
                self.say("后置规则", "Append Rule"),
            ),
        };
        let delete_tab = self.say("删除项", "Delete");
        let bucket_labels = vec![
            SharedString::from(format!("{prepend_tab} ({})", self.editor_primary.len())),
            SharedString::from(format!("{append_tab} ({})", self.editor_extra.len())),
            SharedString::from(format!("{delete_tab} ({})", self.editor_removed.len())),
        ];

        let form_box = v_flex()
            .w_full()
            .gap_2()
            .p(px(12.))
            .rounded(px(10.))
            .bg(well_bg(cx))
            .border_1()
            .border_color(line(cx))
            .when(is_editing, |this| {
                let display_num = editing_idx.parse::<usize>().map(|n| n + 1).unwrap_or(1);
                let edit_label = if self.en() {
                    format!("Editing item #{display_num}")
                } else {
                    format!("正在编辑第 {display_num} 项")
                };
                this.child(
                    h_flex()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(warning_color().opacity(0.12))
                        .border_1()
                        .border_color(warning_color().opacity(0.32))
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::Pencil).xsmall().text_color(warning_color()))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(warning_color())
                                .child(edit_label),
                        ),
                )
            })
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(muted(cx))
                    .child(if kind == "rules" {
                        self.say("规则类型", "Rule Type").to_string()
                    } else if kind == "groups" {
                        self.say("代理组类型", "Group Type").to_string()
                    } else {
                        self.say("节点类型", "Proxy Type").to_string()
                    }),
            )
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
                this.child(
                    v_flex()
                        .gap(px(3.))
                        .child(div().text_xs().font_medium().text_color(muted(cx)).child(first.to_string()))
                        .child(Input::new(&self.edit_a).small()),
                )
            })
            .when(show_content && !second.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(muted(cx))
                                .whitespace_normal()
                                .child(second.to_string()),
                        )
                        .child(Input::new(&self.edit_b).small()),
                )
            })
            .when(!third.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap(px(3.))
                        .child(div().text_xs().font_medium().text_color(muted(cx)).child(third.to_string()))
                        .child(Input::new(&self.edit_c).small()),
                )
            })
            .when(has_policies, |this| {
                this.child(
                    h_flex()
                        .gap_1()
                        .flex_wrap()
                        .children(policies.into_iter().enumerate().map(|(index, name)| {
                            let button = Button::new(SharedString::from(format!("policy-{index}")))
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
                this.child(
                    h_flex().child(button.on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_mark("rule-resolve");
                        cx.notify();
                    }))),
                )
            })
            .when(self.marked("editor-parse-err"), |this| {
                this.child(
                    h_flex()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(warning_color().opacity(0.12))
                        .border_1()
                        .border_color(warning_color().opacity(0.32))
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::TriangleAlert).xsmall().text_color(warning_color()))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(warning_color())
                                .whitespace_normal()
                                .child(self.say(
                                    "当前 YAML 存在语法错误，请先在源码视图修复后再使用可视化保存",
                                    "Existing YAML has syntax errors. Fix it in the raw editor before saving here.",
                                )),
                        ),
                )
            })
            .when(kind == "groups", |this| this.child(self.group_fields(cx)))
            .when(kind == "groups", |this| this.child(self.group_toggles(cx)))
            .when(kind == "nodes", |this| this.child(self.node_fields(picked, cx)))
            .when(kind == "nodes", |this| this.child(self.node_toggles(cx)))
            .child(div().w_full().h(px(1.)).my(px(2.)).bg(line(cx).opacity(0.65)))
            .child(self.editor_actions(merge, &kind, cx));

        v_flex()
            .w_full()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(ink(cx))
                            .child(title.to_string()),
                    )
                    .when(merge, |row| {
                        row.child(segmented_tabs(
                            "editor-bucket-tabs",
                            bucket_labels,
                            bucket_idx,
                            cx.listener(|this, idx: &usize, window, cx| {
                                let next = match *idx {
                                    1 => "append",
                                    2 => "delete",
                                    _ => "primary",
                                };
                                this.set_mark("editor-bucket", next);
                                this.reset_editor_form(window, cx);
                                cx.notify();
                            }),
                        ))
                    }),
            )
            .child(form_box)
            .child(self.editor_list(rows, &kind, &bucket, cx))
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

    fn editor_actions(&self, merge: bool, kind: &str, cx: &Context<Self>) -> impl IntoElement {
        let kind_owned = kind.to_string();
        let mut left = h_flex().gap_2().flex_wrap().items_center();
        if !self.mark_text("editor-edit").is_empty() {
            let update_label = match kind {
                "nodes" => self.say("更新代理节点", "Update Proxy"),
                "groups" => self.say("更新代理组", "Update Group"),
                _ => self.say("更新规则", "Update Rule"),
            };
            let bucket = self.mark_text("editor-edit-bucket");
            let bucket = if bucket.is_empty() { "primary".to_string() } else { bucket };
            left = left.child(self.add_button("editor-update", update_label, &bucket, kind_owned.clone(), cx));
            left = left.child(
                Button::new("editor-cancel-edit")
                    .xsmall()
                    .ghost()
                    .label(self.say("取消编辑", "Cancel Edit"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.reset_editor_form(window, cx);
                        cx.notify();
                    })),
            );
        } else if merge {
            let (prepend, append) = match kind {
                "nodes" => (
                    self.say("添加前置节点", "Prepend Proxy"),
                    self.say("添加后置节点", "Append Proxy"),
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
            left = left
                .child(self.add_button("editor-prepend", prepend, "primary", kind_owned.clone(), cx))
                .child(self.add_button("editor-append", append, "append", kind_owned.clone(), cx))
                .child(self.add_button("editor-delete", self.say("添加到删除", "Add Delete"), "delete", kind_owned, cx));
        } else {
            let label = match kind {
                "nodes" => self.say("添加代理节点", "Add Proxy"),
                "groups" => self.say("添加代理组", "Add Group"),
                _ => self.say("添加规则", "Add Rule"),
            };
            left = left.child(self.add_button("editor-add", label, "primary", kind_owned, cx));
        }

        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_2()
            .flex_wrap()
            .child(left)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("editor-cancel")
                            .small()
                            .ghost()
                            .label(self.say("取消", "Cancel"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_editor_form(window, cx);
                                this.close_viewer();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("editor-save")
                            .small()
                            .primary()
                            .icon(IconName::Check)
                            .loading(self.busy_prefix("profile:"))
                            .label(self.say("保存", "Save"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_editor(window, cx);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn add_button(
        &self,
        id: &str,
        label: &str,
        bucket: &str,
        kind: String,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let bucket = bucket.to_string();
        let id = SharedString::from(id.to_string());
        Button::new(id)
            .small()
            .ghost()
            .icon(IconName::Plus)
            .label(label.to_string())
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.add_editor_rows(&kind, &bucket, window, cx) {
                    this.reset_editor_form(window, cx);
                }
                cx.notify();
            }))
    }

    fn editor_list(
        &self,
        rows: Vec<EditorRow>,
        kind: &str,
        bucket: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        if rows.is_empty() {
            return div()
                .w_full()
                .py(px(18.))
                .rounded(px(10.))
                .bg(well_bg(cx).opacity(0.45))
                .border_1()
                .border_color(line(cx))
                .text_center()
                .text_xs()
                .text_color(muted(cx))
                .child(self.say("当前列表为空，请在上方添加条目", "No entries yet. Add one above."))
                .into_any_element();
        }
        let query = self.editor_query.trim().to_string();
        let has_query = !query.is_empty();
        let search = crate::widgets::TextSearch::new(&query, false, false, false);
        let total = rows.len();
        let matched = rows
            .into_iter()
            .enumerate()
            .filter(|(_, row)| query.is_empty() || editor_hit(&search, row))
            .collect::<Vec<_>>();
        let hidden = matched.len().saturating_sub(500);

        let search_bar = h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(
                div().flex_1().child(
                    Input::new(&self.edit_find)
                        .small()
                        .prefix(Icon::new(IconName::Search).xsmall().text_color(subtle(cx)))
                        .when(has_query, |input| {
                            input.suffix(
                                Button::new("editor-find-clear")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::X)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        set_input(&this.edit_find, "", window, cx);
                                        this.editor_query.clear();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
            )
            .child(proto_badge(
                if has_query {
                    format!("{} / {}", matched.len(), total)
                } else {
                    format!("{total}")
                },
                cx,
            ));

        let mut column = v_flex().w_full().gap_2().child(search_bar);
        if has_query && matched.is_empty() {
            column = column.child(
                div()
                    .py(px(12.))
                    .text_center()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say("未找到匹配项", "No matches found")),
            );
        }
        if hidden > 0 {
            column = column.child(
                div()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(self.say(
                        "仅显示前 500 条，请用搜索缩小范围",
                        "Showing the first 500 items. Search to narrow them.",
                    )),
            );
        }
        if matched.is_empty() {
            column.into_any_element()
        } else {
            column
                .child(self.editor_rows(matched, total, has_query, kind, bucket, cx))
                .into_any_element()
        }
    }

    fn editor_rows(
        &self,
        rows: Vec<(usize, EditorRow)>,
        total: usize,
        has_query: bool,
        kind: &str,
        bucket: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        let shown = rows.len().min(500);
        let is_delete = bucket == "delete";
        let kind_owned = kind.to_string();
        v_flex()
            .w_full()
            .gap(px(4.))
            .children(rows.into_iter().take(shown).map(|(index, row)| {
                let content: AnyElement = if is_delete {
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap_2()
                        .child(proto_badge(self.say("删除", "DEL"), cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(row.title.clone()),
                        )
                        .into_any_element()
                } else if kind_owned == "nodes" {
                    let endpoint = if row.extra.is_empty() {
                        row.detail.clone()
                    } else {
                        format!("{}:{}", row.detail, row.extra)
                    };
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap_2()
                        .when(!row.kind.is_empty(), |r| {
                            r.child(proto_badge(row.kind.to_uppercase(), cx))
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(row.title.clone()),
                        )
                        .when(!endpoint.is_empty(), |r| {
                            r.child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .text_ellipsis()
                                    .child(endpoint),
                            )
                        })
                        .into_any_element()
                } else if kind_owned == "groups" {
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap_2()
                        .when(!row.kind.is_empty(), |r| r.child(proto_badge(row.kind.clone(), cx)))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(ink(cx))
                                .text_ellipsis()
                                .child(row.title.clone()),
                        )
                        .when(!row.detail.is_empty(), |r| {
                            r.child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_xs()
                                    .text_color(muted(cx))
                                    .text_ellipsis()
                                    .child(row.detail.clone()),
                            )
                        })
                        .into_any_element()
                } else {
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap_2()
                        .when(!row.title.is_empty(), |r| {
                            r.child(proto_badge(row.title.clone(), cx))
                        })
                        .when(!row.detail.is_empty(), |r| {
                            r.child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_xs()
                                    .text_color(ink(cx))
                                    .text_ellipsis()
                                    .child(row.detail.clone()),
                            )
                        })
                        .when(!row.kind.is_empty(), |r| {
                            r.child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(accent(cx).opacity(0.12))
                                    .text_xs()
                                    .font_medium()
                                    .text_color(accent(cx))
                                    .child(row.kind.clone()),
                            )
                        })
                        .when(!row.extra.is_empty(), |r| {
                            r.child(proto_badge(row.extra.clone(), cx))
                        })
                        .into_any_element()
                };

                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(card_bg(cx))
                    .border_1()
                    .border_color(line(cx))
                    .hover(|s| s.bg(hover_bg(cx)))
                    .child(content)
                    .child(
                        h_flex()
                            .gap(px(2.))
                            .items_center()
                            .flex_shrink_0()
                            .child(self.row_button(
                                index,
                                true,
                                has_query || index == 0,
                                IconName::ChevronUp,
                                self.say("上移", "Move Up"),
                                cx,
                            ))
                            .child(self.row_button(
                                index,
                                false,
                                has_query || index + 1 >= total,
                                IconName::ChevronDown,
                                self.say("下移", "Move Down"),
                                cx,
                            ))
                            .when(!is_delete, |row_el| {
                                row_el.child(
                                    Button::new(SharedString::from(format!("erow-edit-{index}")))
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Pencil)
                                        .tooltip(self.say("编辑", "Edit"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            match this.mark_text("profile-editor").as_str() {
                                                "groups" => this.load_group_row(index, window, cx),
                                                "nodes" => this.load_node_row(index, window, cx),
                                                _ => this.load_rule_row(index, window, cx),
                                            }
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new(SharedString::from(format!("erow-del-{index}")))
                                    .xsmall()
                                    .danger()
                                    .icon(IconName::Trash)
                                    .tooltip(self.say("删除", "Delete"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_editor_row(index);
                                        this.reset_editor_form(window, cx);
                                        cx.notify();
                                    })),
                            ),
                    )
            }))
            .into_any_element()
    }

    fn row_button(
        &self,
        index: usize,
        up: bool,
        disabled: bool,
        icon: IconName,
        tip: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let id = if up {
            format!("erow-up-{index}")
        } else {
            format!("erow-down-{index}")
        };
        Button::new(SharedString::from(id))
            .xsmall()
            .ghost()
            .disabled(disabled)
            .icon(icon)
            .tooltip(tip.to_string())
            .on_click(cx.listener(move |this, _, window, cx| {
                if disabled {
                    return;
                }
                this.move_editor_row(index, up);
                this.reset_editor_form(window, cx);
                cx.notify();
            }))
    }

    fn add_editor_rows(&mut self, kind: &str, bucket: &str, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = match self.rows_from_form(kind, bucket, cx) {
            Ok(rows) => rows,
            Err(message) => {
                self.toast(false, message);
                return false;
            }
        };
        if rows.is_empty() {
            let msg = match kind {
                "nodes" => self.say("请填写节点信息或粘贴节点 URI", "Enter proxy details or paste a proxy URI"),
                "groups" => self.say("代理组名称不能为空", "Group Name Required"),
                _ => self.say("规则条件缺失", "Rule Condition Required"),
            };
            self.toast(false, msg);
            return false;
        }
        if bucket != "delete" && !self.mark_text("editor-edit").is_empty() {
            let index = self.mark_text("editor-edit").parse::<usize>().unwrap_or(usize::MAX);
            let target = self.mark_text("editor-edit-bucket");
            let list = if target == "append" { &mut self.editor_extra } else { &mut self.editor_primary };
            if index < list.len() {
                if let Some(row) = rows.into_iter().next() {
                    list[index] = row;
                }
                self.set_mark("editor-edit", "");
                self.set_mark("editor-edit-bucket", "");
                return true;
            }
        }
        self.set_mark("editor-bucket", bucket);
        for row in rows {
            self.push_editor_row(bucket, row);
        }
        true
    }

    fn rows_from_form(&mut self, kind: &str, bucket: &str, cx: &gpui_kit::App) -> Result<Vec<EditorRow>, String> {
        let first = self.edit_a.read(cx).value().trim().to_string();
        let second = self.edit_b.read(cx).value().trim().to_string();
        let third = self.edit_c.read(cx).value().trim().to_string();
        let is_delete = bucket == "delete";
        match kind {
            "nodes" => {
                if is_delete {
                    let target = if !first.is_empty() { first } else { second };
                    if target.is_empty() {
                        return Err(self
                            .say("请填写要删除的节点名称", "Enter the proxy name to delete")
                            .to_string());
                    }
                    return Ok(vec![EditorRow {
                        title: target,
                        ..EditorRow::default()
                    }]);
                }
                let decoded_uris = if second.contains("://") {
                    None
                } else {
                    b64_decode(&second)
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                        .filter(|text| text.contains("://"))
                };
                if second.contains("://") || decoded_uris.is_some() {
                    let source = decoded_uris.as_deref().unwrap_or(&second);
                    let fallback = {
                        let value = self.mark_text("node-type");
                        if value.is_empty() { "ss".to_string() } else { value }
                    };
                    match node_rows(&first, source, &third, &fallback) {
                        Ok(rows) => Ok(rows),
                        Err(code) if code == "empty" => Err(self
                            .say("请填写节点信息或粘贴节点 URI", "Enter proxy details or paste a proxy URI")
                            .to_string()),
                        Err(_) => Err(self.say("无法解析节点 URI", "Invalid proxy URI").to_string()),
                    }
                } else if !first.is_empty() || !second.is_empty() || !third.is_empty() {
                    if first.is_empty() || second.is_empty() {
                        return Err(self
                            .say("请填写节点名称和服务器地址", "Node name and server are required")
                            .to_string());
                    }
                    if !valid_port(&third) {
                        return Err(self
                            .say("请输入有效的端口号 (1-65535)", "Enter a valid port number (1–65535)")
                            .to_string());
                    }
                    let node_type = {
                        let value = self.mark_text("node-type");
                        if value.is_empty() { "ss".to_string() } else { value }
                    };
                    if node_type == "vmess" {
                        let aid = self
                            .node_inputs
                            .get("alterId")
                            .map(|input| input.read(cx).value().trim().to_string())
                            .unwrap_or_default();
                        if !aid.is_empty() && aid.parse::<u16>().is_err() {
                            return Err(self
                                .say("请输入有效的 alterId 数字 (0-65535)", "Enter a valid numeric alterId (0–65535)")
                                .to_string());
                        }
                    }
                    let raw = self.node_raw(&first, &second, &third, &node_type, cx);
                    Ok(vec![EditorRow {
                        title: first,
                        detail: second,
                        kind: node_type,
                        extra: third,
                        raw,
                    }])
                } else {
                    Err(self
                        .say("请填写节点信息或粘贴节点 URI", "Enter proxy details or paste a proxy URI")
                        .to_string())
                }
            }
            "groups" => {
                if first.is_empty() {
                    return Err(self.say("代理组名称不能为空", "Group Name Required").to_string());
                }
                if is_delete {
                    return Ok(vec![EditorRow {
                        title: first,
                        ..EditorRow::default()
                    }]);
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
                    raw: self.group_raw(&first, cx),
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

    fn editing_row_mapping(&self) -> Mapping {
        let Some(index) = self.mark_text("editor-edit").parse::<usize>().ok() else {
            return Mapping::new();
        };
        let bucket = self.mark_text("editor-edit-bucket");
        let list = if bucket == "append" {
            &self.editor_extra
        } else {
            &self.editor_primary
        };
        list.get(index)
            .and_then(|row| serde_yaml_ng::from_str::<Value>(&row.raw).ok())
            .and_then(|value| value.as_mapping().cloned())
            .unwrap_or_default()
    }

    fn group_name_taken(&self, name: &str) -> bool {
        let skip = self.mark_text("editor-edit").parse::<usize>().ok();
        let editing_extra = self.mark_text("editor-edit-bucket") == "append";
        let hit = |rows: &[EditorRow], selected: bool| {
            rows.iter().enumerate().any(|(index, row)| row.title == name && !(selected && skip == Some(index)))
        };
        hit(&self.editor_primary, !editing_extra) || hit(&self.editor_extra, editing_extra)
    }

    fn load_node_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let bucket = {
            let value = self.mark_text("editor-bucket");
            if value.is_empty() { "primary".to_string() } else { value }
        };
        if bucket == "delete" { return; }
        let row = if bucket == "append" { self.editor_extra.get(index).cloned() } else { self.editor_primary.get(index).cloned() };
        let Some(row) = row else { return };
        let kind = if row.kind.is_empty() { "ss".to_string() } else { row.kind.clone() };
        set_input(&self.edit_a, &row.title, window, cx);
        set_input(&self.edit_b, &row.detail, window, cx);
        set_input(&self.edit_c, &row.extra, window, cx);
        self.set_mark("node-type", kind.clone());
        self.ensure_node_inputs(window, cx);
        let parsed = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&row.raw).ok();
        let map = parsed.as_ref().and_then(|value| value.as_mapping());
        let get_text = |key: &str| map.map(|item| yaml_text(item, key)).unwrap_or_default();
        let get_flag = |key: &str| map.and_then(|item| item.get(serde_yaml_ng::Value::String(key.into()))).and_then(|value| value.as_bool()).unwrap_or(false);
        let pwd_val = if matches!(kind.as_str(), "vless" | "vmess") {
            let uuid = get_text("uuid");
            if uuid.is_empty() { get_text("password") } else { uuid }
        } else {
            get_text("password")
        };
        if let Some(input) = self.node_inputs.get("password").cloned() {
            set_input(&input, &pwd_val, window, cx);
        }
        for key in ["cipher", "alterId", "network", "alpn", "flow", "client-fingerprint", "obfs", "congestion-controller"] {
            let val = get_text(key);
            if let Some(input) = self.node_inputs.get(key).cloned() {
                set_input(&input, &val, window, cx);
            }
        }
        let sni = if !get_text("sni").is_empty() { get_text("sni") } else { get_text("servername") };
        if let Some(input) = self.node_inputs.get("sni").cloned() { set_input(&input, &sni, window, cx); }
        let path = map
            .and_then(|m| {
                m.get(serde_yaml_ng::Value::String("ws-opts".into()))
                    .or_else(|| m.get(serde_yaml_ng::Value::String("http-opts".into())))
                    .or_else(|| m.get(serde_yaml_ng::Value::String("h2-opts".into())))
            })
            .and_then(|opts| opts.as_mapping())
            .map(|opts| yaml_text(opts, "path"))
            .or_else(|| map.and_then(|m| m.get(serde_yaml_ng::Value::String("grpc-opts".into()))).and_then(|opts| opts.as_mapping()).map(|opts| yaml_text(opts, "grpc-service-name")))
            .unwrap_or_default();
        if let Some(input) = self.node_inputs.get("path").cloned() { set_input(&input, &path, window, cx); }
        let reality = map.and_then(|m| m.get(serde_yaml_ng::Value::String("reality-opts".into()))).and_then(|opts| opts.as_mapping());
        let pbk = reality.map(|opts| yaml_text(opts, "public-key")).unwrap_or_default();
        let sid = reality.map(|opts| yaml_text(opts, "short-id")).unwrap_or_default();
        if let Some(input) = self.node_inputs.get("public-key").cloned() { set_input(&input, &pbk, window, cx); }
        if let Some(input) = self.node_inputs.get("short-id").cloned() { set_input(&input, &sid, window, cx); }
        self.set_mark("node-tls", if get_flag("tls") { "1" } else { "0" });
        self.set_mark("node-skip-cert", if get_flag("skip-cert-verify") { "1" } else { "0" });
        self.set_mark("node-udp", if get_flag("udp") { "1" } else { "0" });
        self.set_mark("node-tfo", if get_flag("tfo") { "1" } else { "0" });
        self.set_mark("node-uot", if get_flag("udp-over-tcp") { "1" } else { "0" });
        self.set_mark("editor-edit", index.to_string());
        self.set_mark("editor-edit-bucket", if bucket == "append" { "append" } else { "primary" });
    }

    fn load_rule_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let bucket = {
            let value = self.mark_text("editor-bucket");
            if value.is_empty() { "primary".to_string() } else { value }
        };
        if bucket == "delete" { return; }
        let row = if bucket == "append" { self.editor_extra.get(index).cloned() } else { self.editor_primary.get(index).cloned() };
        let Some(row) = row else { return };
        self.set_mark("rule-type", &row.title);
        set_input(&self.edit_b, &row.detail, window, cx);
        set_input(&self.edit_c, &row.kind, window, cx);
        self.set_mark("rule-resolve", if row.extra.contains("no-resolve") { "1" } else { "0" });
        self.set_mark("editor-edit", index.to_string());
        self.set_mark("editor-edit-bucket", if bucket == "append" { "append" } else { "primary" });
    }

    fn ensure_node_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("node-inputs") { return; }
        for key in ["password", "cipher", "alterId", "sni", "network", "path", "alpn", "flow", "client-fingerprint", "public-key", "short-id", "obfs", "congestion-controller"] {
            let input = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            self.node_inputs.insert(key.to_string(), input);
        }
        self.set_mark("node-inputs", "1");
    }

    fn node_fields(&mut self, picked: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = [
            ("password", "密码 / 密钥 / UUID", "Password / UUID"),
            ("cipher", "加密方式", "Cipher"),
            ("alterId", "额外 ID (alterId)", "Alter ID"),
            ("sni", "SNI / 域名", "SNI / Server Name"),
            ("network", "传输协议 (ws/grpc/h2/http/tcp)", "Network"),
            ("path", "路径 / gRPC 服务名", "Path / gRPC service name"),
            ("alpn", "ALPN (逗号分隔)", "ALPN"),
            ("flow", "流控 Flow", "Flow"),
            ("client-fingerprint", "客户端指纹", "Fingerprint"),
            ("public-key", "Reality 公钥", "Reality Public Key"),
            ("short-id", "Reality Short ID", "Reality Short ID"),
            ("obfs", "混淆 Obfs", "Obfs"),
            ("congestion-controller", "拥塞控制", "Congestion Controller"),
        ];
        let mut column = v_flex().gap_1();
        for (key, zh, en) in fields {
            if key == "alterId" && picked != "vmess" {
                continue;
            }
            let Some(input) = self.node_inputs.get(key).cloned() else { continue };
            column = column
                .child(div().text_xs().text_color(muted(cx)).child(self.say(zh, en)))
                .child(Input::new(&input).small());
        }
        column
    }

    fn node_toggles(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let tls = self.marked("node-tls");
        let skip = self.marked("node-skip-cert");
        let udp = self.marked("node-udp");
        let tfo = self.marked("node-tfo");
        let uot = self.marked("node-uot");
        h_flex()
            .gap_1()
            .flex_wrap()
            .child(self.flag_button("node-tls", self.say("TLS 加密", "TLS"), tls, cx))
            .child(self.flag_button("node-skip-cert", self.say("跳过证书验证", "Skip Cert"), skip, cx))
            .child(self.flag_button("node-udp", self.say("UDP", "UDP"), udp, cx))
            .child(self.flag_button("node-tfo", self.say("TCP 快速打开", "TFO"), tfo, cx))
            .child(self.flag_button("node-uot", self.say("UDP over TCP", "UOT"), uot, cx))
    }

    fn node_raw(&self, name: &str, server: &str, port: &str, kind: &str, cx: &gpui_kit::App) -> String {
        let mut map = self.editing_row_mapping();
        put(&mut map, "name", name);
        put(&mut map, "type", kind);
        put(&mut map, "server", server);
        if let Ok(p) = port.parse::<i64>() {
            map.insert(Value::String("port".into()), Value::from(p));
        } else if !port.is_empty() {
            put(&mut map, "port", port);
        }
        let get = |key: &str| self.node_inputs.get(key).map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default();
        let pwd = get("password");
        if matches!(kind, "vless" | "vmess") {
            map.remove(Value::String("password".into()));
            set_or_remove_text(&mut map, "uuid", &pwd);
        } else {
            set_or_remove_text(&mut map, "password", &pwd);
        }
        set_or_remove_text(&mut map, "cipher", &get("cipher"));
        if kind == "vmess" {
            set_or_remove_number(&mut map, "alterId", &get("alterId"));
        } else {
            map.remove(Value::String("alterId".into()));
        }
        let sni = get("sni");
        let use_sni = matches!(kind, "hysteria" | "hysteria2" | "tuic" | "anytls" | "trojan");
        if sni.is_empty() {
            map.remove(Value::String("sni".into()));
            map.remove(Value::String("servername".into()));
        } else if use_sni {
            map.remove(Value::String("servername".into()));
            put(&mut map, "sni", &sni);
        } else {
            map.remove(Value::String("sni".into()));
            put(&mut map, "servername", &sni);
        }
        let network = get("network");
        set_or_remove_text(&mut map, "network", &network);
        let path = get("path");
        if network == "grpc" {
            let mut opts = map
                .get(Value::String("grpc-opts".into()))
                .and_then(Value::as_mapping)
                .cloned()
                .unwrap_or_default();
            set_or_remove_text(&mut opts, "grpc-service-name", &path);
            if opts.is_empty() {
                map.remove(Value::String("grpc-opts".into()));
            } else {
                map.insert(Value::String("grpc-opts".into()), Value::Mapping(opts));
            }
        } else if network == "h2" {
            let mut opts = map
                .get(Value::String("h2-opts".into()))
                .and_then(Value::as_mapping)
                .cloned()
                .unwrap_or_default();
            set_or_remove_text(&mut opts, "path", &path);
            if opts.is_empty() {
                map.remove(Value::String("h2-opts".into()));
            } else {
                map.insert(Value::String("h2-opts".into()), Value::Mapping(opts));
            }
        } else {
            let opts_key = if network == "http" { "http-opts" } else { "ws-opts" };
            let mut opts = map
                .get(Value::String(opts_key.into()))
                .and_then(Value::as_mapping)
                .cloned()
                .unwrap_or_default();
            set_or_remove_text(&mut opts, "path", &path);
            if opts.is_empty() {
                map.remove(Value::String(opts_key.into()));
            } else {
                map.insert(Value::String(opts_key.into()), Value::Mapping(opts));
            }
        }
        set_or_remove_list(&mut map, "alpn", &get("alpn"));
        set_or_remove_text(&mut map, "flow", &get("flow"));
        set_or_remove_text(&mut map, "client-fingerprint", &get("client-fingerprint"));
        let pbk = get("public-key");
        let sid = get("short-id");
        let mut reality = map
            .get(Value::String("reality-opts".into()))
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        set_or_remove_text(&mut reality, "public-key", &pbk);
        set_or_remove_text(&mut reality, "short-id", &sid);
        if reality.is_empty() {
            map.remove(Value::String("reality-opts".into()));
        } else {
            map.insert(Value::String("reality-opts".into()), Value::Mapping(reality));
        }
        set_or_remove_text(&mut map, "obfs", &get("obfs"));
        set_or_remove_text(&mut map, "congestion-controller", &get("congestion-controller"));

        set_or_remove_bool(&mut map, "tls", self.marked("node-tls"));
        set_or_remove_bool(&mut map, "skip-cert-verify", self.marked("node-skip-cert"));
        set_or_remove_bool(&mut map, "udp", self.marked("node-udp"));
        set_or_remove_bool(&mut map, "tfo", self.marked("node-tfo"));
        set_or_remove_bool(&mut map, "udp-over-tcp", self.marked("node-uot"));
        serde_yaml_ng::to_string(&Value::Mapping(map)).unwrap_or_default()
    }

    fn load_group_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let bucket = {
            let value = self.mark_text("editor-bucket");
            if value.is_empty() { "primary".to_string() } else { value }
        };
        if bucket == "delete" {
            return;
        }
        let row = if bucket == "append" { self.editor_extra.get(index).cloned() } else { self.editor_primary.get(index).cloned() };
        let Some(row) = row else { return };
        self.ensure_group_inputs(window, cx);
        set_input(&self.edit_a, &row.title, window, cx);
        set_input(&self.edit_b, &row.detail, window, cx);
        set_input(&self.edit_c, &row.extra, window, cx);
        self.set_mark("group-type", if row.kind.is_empty() { "select".to_string() } else { row.kind.clone() });
        let parsed = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&row.raw).ok();
        let map = parsed.as_ref().and_then(|value| value.as_mapping());
        for key in ["use", "url", "expected-status", "interval", "timeout", "max-failed-times", "interface-name", "routing-mark", "filter", "exclude-filter", "exclude-type"] {
            let text = map.map(|item| yaml_text(item, key)).unwrap_or_default();
            if let Some(input) = self.group_inputs.get(key).cloned() {
                set_input(&input, &text, window, cx);
            }
        }
        let flag = |key: &str| map.and_then(|item| item.get(serde_yaml_ng::Value::String(key.into()))).and_then(|value| value.as_bool()).unwrap_or(false);
        self.set_mark("group-all", if flag("include-all") { "1" } else { "0" });
        self.set_mark("group-all-proxies", if flag("include-all-proxies") { "1" } else { "0" });
        self.set_mark("group-all-providers", if flag("include-all-providers") { "1" } else { "0" });
        self.set_mark("group-lazy", if flag("lazy") { "1" } else { "0" });
        self.set_mark("group-udp", if flag("disable-udp") { "1" } else { "0" });
        self.set_mark("group-hidden", if flag("hidden") { "1" } else { "0" });
        self.set_mark("editor-edit", index.to_string());
        self.set_mark("editor-edit-bucket", if bucket == "append" { "append" } else { "primary" });
    }

    fn ensure_group_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked("group-inputs") {
            return;
        }
        for key in ["use", "url", "expected-status", "interval", "timeout", "max-failed-times", "interface-name", "routing-mark", "filter", "exclude-filter", "exclude-type"] {
            let input = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            self.group_inputs.insert(key.to_string(), input);
        }
        self.set_mark("group-inputs", "1");
    }

    fn group_fields(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = [
            ("use", "引入代理集合", "Providers"),
            ("url", "健康检查测试地址", "Health check URL"),
            ("expected-status", "期望状态码", "Expected status"),
            ("interval", "检查间隔", "Interval"),
            ("timeout", "超时", "Timeout"),
            ("max-failed-times", "最大失败次数", "Max failures"),
            ("interface-name", "出站接口", "Outbound interface"),
            ("routing-mark", "路由标记", "Routing mark"),
            ("filter", "过滤节点", "Filter"),
            ("exclude-filter", "排除节点", "Exclude"),
            ("exclude-type", "排除节点类型", "Exclude type"),
        ];
        let mut column = v_flex().gap_1();
        for (key, zh, en) in fields {
            let Some(input) = self.group_inputs.get(key).cloned() else { continue };
            column = column
                .child(div().text_xs().text_color(muted(cx)).child(self.say(zh, en)))
                .child(Input::new(&input).small());
        }
        column
            .child(self.flag_button("group-all", self.say("引入所有出站代理、代理集合", "Include all"), self.marked("group-all"), cx))
            .child(self.flag_button("group-all-proxies", self.say("引入所有出站代理", "Include proxies"), self.marked("group-all-proxies"), cx))
            .child(self.flag_button("group-all-providers", self.say("引入所有代理集合", "Include providers"), self.marked("group-all-providers"), cx))
    }

    fn group_text(&self, key: &str, cx: &gpui_kit::App) -> String {
        self.group_inputs.get(key).map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default()
    }

    fn group_raw(&self, name: &str, cx: &gpui_kit::App) -> String {
        let mut map = self.editing_row_mapping();
        put(&mut map, "name", name);
        set_or_remove_list(&mut map, "use", &self.group_text("use", cx));
        set_or_remove_text(&mut map, "url", &self.group_text("url", cx));
        set_or_remove_status(&mut map, &self.group_text("expected-status", cx));
        set_or_remove_number(&mut map, "interval", &self.group_text("interval", cx));
        set_or_remove_number(&mut map, "timeout", &self.group_text("timeout", cx));
        set_or_remove_number(&mut map, "max-failed-times", &self.group_text("max-failed-times", cx));
        set_or_remove_text(&mut map, "interface-name", &self.group_text("interface-name", cx));
        set_or_remove_number(&mut map, "routing-mark", &self.group_text("routing-mark", cx));
        set_or_remove_text(&mut map, "filter", &self.group_text("filter", cx));
        set_or_remove_text(&mut map, "exclude-filter", &self.group_text("exclude-filter", cx));
        set_or_remove_list(&mut map, "exclude-type", &self.group_text("exclude-type", cx));
        set_or_remove_bool(&mut map, "include-all", self.marked("group-all"));
        set_or_remove_bool(&mut map, "include-all-proxies", self.marked("group-all-proxies"));
        set_or_remove_bool(&mut map, "include-all-providers", self.marked("group-all-providers"));
        set_or_remove_bool(&mut map, "lazy", self.marked("group-lazy"));
        set_or_remove_bool(&mut map, "disable-udp", self.marked("group-udp"));
        set_or_remove_bool(&mut map, "hidden", self.marked("group-hidden"));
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
        self.set_mark("editor-edit", "");
        self.set_mark("editor-edit-bucket", "");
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
        self.set_mark("editor-edit", "");
        self.set_mark("editor-edit-bucket", "");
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

    fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(uid) = self.viewer_uid.clone() else {
            self.toast(false, self.say("缺少订阅标识", "The profile identifier is missing"));
            return;
        };
        // Fail closed on unparseable existing YAML so saving never overwrites a broken profile with an empty mapping.
        let mut value = if self.viewer_cache.trim().is_empty() {
            Value::Mapping(Mapping::new())
        } else {
            match serde_yaml_ng::from_str::<Value>(&self.viewer_cache) {
                Ok(Value::Null) => Value::Mapping(Mapping::new()),
                Ok(v @ Value::Mapping(_)) => v,
                Ok(_) | Err(_) => {
                    self.toast(
                        false,
                        self.say(
                            "原配置 YAML 解析失败，已中止保存以防覆盖原文件",
                            "Existing YAML could not be parsed; save aborted to prevent overwriting the file",
                        ),
                    );
                    return;
                }
            }
        };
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
                // `Cmd::SaveProfileFile` already refreshes and reloads the runtime when the file affects it.
                self.viewer_cache = body.clone();
                self.request(format!("profile:{uid}"), Cmd::SaveProfileFile { uid, body });
                self.reset_editor_form(window, cx);
                self.close_viewer();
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
    let mut parts: Vec<&str> = Vec::new();
    for line in field.lines().map(str::trim).filter(|item| !item.is_empty()) {
        // Keep spaces inside a single URI's #fragment, while still supporting space-separated URIs on one line.
        if line.matches("://").count() > 1 {
            parts.extend(line.split_whitespace().filter(|item| !item.is_empty()));
        } else {
            parts.push(line);
        }
    }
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
    let kind = match scheme_lower.as_str() {
        "hy2" | "hysteria2" => "hysteria2",
        "hy" | "hysteria" => "hysteria",
        "socks" => "socks5",
        "https" => "http",
        "wg" => "wireguard",
        other => other,
    };
    if !matches!(
        kind,
        "ss" | "ssr" | "vmess" | "vless" | "trojan" | "hysteria" | "hysteria2" | "tuic" | "anytls" | "wireguard" | "socks5" | "http"
    ) {
        return None;
    }
    let (body, fragment) = rest
        .split_once('#')
        .map(|(body, name)| (body, percent_decode(name)))
        .unwrap_or((rest, String::new()));
    let (body, query) = body.split_once('?').unwrap_or((body, ""));
    if kind == "vmess" || !body.contains('@') && !body.contains(':') {
        if let Some(text) = b64_decode(body).and_then(|bytes| String::from_utf8(bytes).ok()) {
            if kind == "vmess" || text.trim_start().starts_with('{') {
                return vmess_row(&text, &fragment);
            }
            return parse_userinfo(&text, kind, &fragment, query);
        }
    }
    parse_userinfo(body, kind, &fragment, query)
}

fn parse_userinfo(body: &str, kind: &str, fragment: &str, query: &str) -> Option<EditorRow> {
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
    let secret = if kind == "ss" && !secret.contains(':') {
        b64_decode(secret).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_else(|| secret.to_string())
    } else {
        secret.to_string()
    };
    if kind == "ss" {
        if let Some((method, password)) = secret.split_once(':') {
            put(&mut map, "cipher", method);
            put(&mut map, "password", password);
        } else {
            put(&mut map, "password", &secret);
        }
    } else if kind == "vless" || kind == "vmess" {
        put(&mut map, "uuid", &secret);
    } else if kind == "tuic" {
        if let Some((uuid, password)) = secret.split_once(':') {
            put(&mut map, "uuid", uuid);
            put(&mut map, "password", password);
        } else {
            put(&mut map, "uuid", &secret);
        }
    } else if !secret.is_empty() {
        put(&mut map, "password", &secret);
    }
    apply_share_query(&mut map, kind, query);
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
    if !valid_port(&port) {
        return None;
    }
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
    if let Some(alter) = value.get("aid").or_else(|| value.get("alterId")).and_then(|item| item.as_i64().or_else(|| item.as_str().and_then(|text| text.parse().ok()))) {
        map.insert(Value::String("alterId".into()), Value::from(alter));
    }
    let tls = value.get("tls").and_then(|item| item.as_str()).unwrap_or("");
    if tls == "tls" || tls == "true" {
        map.insert(Value::String("tls".into()), Value::Bool(true));
    }
    if let Some(sni) = value.get("sni").and_then(|item| item.as_str()) {
        put(&mut map, "servername", sni);
    }
    apply_vmess_network(&mut map, &value);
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
        let port = port.split('/').next().unwrap_or(port);
        return (!host.is_empty() && valid_port(port)).then(|| (host.to_string(), port.to_string()));
    }
    let (host, port) = text.rsplit_once(':')?;
    let port = port.split('/').next().unwrap_or(port);
    if host.is_empty() || !valid_port(port) {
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
    let parts = split_top_level_csv(text);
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

fn split_top_level_csv(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(text[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

fn valid_port(text: &str) -> bool {
    text.trim().parse::<u16>().is_ok_and(|port| port > 0)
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

fn set_or_remove_text(map: &mut Mapping, key: &str, value: &str) {
    if value.is_empty() {
        map.remove(Value::String(key.into()));
    } else {
        map.insert(Value::String(key.into()), Value::String(value.into()));
    }
}

fn set_or_remove_number(map: &mut Mapping, key: &str, value: &str) {
    if value.is_empty() {
        map.remove(Value::String(key.into()));
    } else if let Ok(number) = value.parse::<i64>() {
        map.insert(Value::String(key.into()), Value::from(number));
    } else {
        put(map, key, value);
    }
}

fn put_list(map: &mut Mapping, key: &str, value: &str) {
    let items: Vec<Value> = value.split(',').map(str::trim).filter(|item| !item.is_empty()).map(|item| Value::String(item.into())).collect();
    if !items.is_empty() {
        map.insert(Value::String(key.into()), Value::Sequence(items));
    }
}

fn set_or_remove_list(map: &mut Mapping, key: &str, value: &str) {
    let items: Vec<Value> = value.split(',').map(str::trim).filter(|item| !item.is_empty()).map(|item| Value::String(item.into())).collect();
    if items.is_empty() {
        map.remove(Value::String(key.into()));
    } else {
        map.insert(Value::String(key.into()), Value::Sequence(items));
    }
}

fn set_or_remove_status(map: &mut Mapping, value: &str) {
    if value.is_empty() {
        map.remove(Value::String("expected-status".into()));
    } else if value.contains(',') {
        let items: Vec<Value> = value.split(',').map(str::trim).filter(|item| !item.is_empty()).map(|item| {
            item.parse::<i64>().map(Value::from).unwrap_or_else(|_| Value::String(item.into()))
        }).collect();
        map.insert(Value::String("expected-status".into()), Value::Sequence(items));
    } else {
        set_or_remove_number(map, "expected-status", value);
    }
}

fn set_or_remove_bool(map: &mut Mapping, key: &str, on: bool) {
    if on {
        map.insert(Value::String(key.into()), Value::Bool(true));
    } else {
        map.remove(Value::String(key.into()));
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

fn yaml_text(map: &serde_yaml_ng::Mapping, key: &str) -> String {
    match map.get(serde_yaml_ng::Value::String(key.into())) {
        Some(serde_yaml_ng::Value::String(text)) => text.clone(),
        Some(serde_yaml_ng::Value::Bool(on)) => on.to_string(),
        Some(value) => value.as_i64().map(|number| number.to_string()).or_else(|| {
            value.as_sequence().map(|items| {
                items.iter().filter_map(|item| item.as_str().map(str::to_string).or_else(|| item.as_i64().map(|number| number.to_string()))).collect::<Vec<_>>().join(",")
            })
        }).unwrap_or_default(),
        None => String::new(),
    }
}

fn query_pairs(query: &str) -> Vec<(String, String)> {
    query.split('&').filter_map(|pair| {
        if pair.is_empty() { return None; }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(key);
        if key.is_empty() { None } else { Some((key, percent_decode(value))) }
    }).collect()
}

fn query_get<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str()).filter(|value| !value.is_empty())
}

fn apply_share_query(map: &mut Mapping, kind: &str, query: &str) {
    if query.is_empty() { return; }
    let pairs = query_pairs(query);
    let security = query_get(&pairs, "security").unwrap_or("");
    if matches!(kind, "vless" | "vmess" | "trojan") && !security.is_empty() && security != "none" {
        map.insert(Value::String("tls".into()), Value::Bool(true));
    }
    if let Some(sni) = query_get(&pairs, "sni").or_else(|| query_get(&pairs, "peer")) {
        let key = if matches!(kind, "hysteria" | "hysteria2" | "tuic" | "anytls" | "trojan") { "sni" } else { "servername" };
        put(map, key, sni);
    }
    if let Some(flow) = query_get(&pairs, "flow") {
        if !flow.eq_ignore_ascii_case("none") { put(map, "flow", flow); }
    }
    if let Some(encryption) = query_get(&pairs, "encryption") {
        if encryption != "none" { put(map, "encryption", encryption); }
    }
    if let Some(alpn) = query_get(&pairs, "alpn") { put_list(map, "alpn", alpn); }
    if query_flag(&pairs, "allowInsecure") || query_flag(&pairs, "insecure") || query_flag(&pairs, "skip-cert-verify") {
        map.insert(Value::String("skip-cert-verify".into()), Value::Bool(true));
    }
    if let Some(fingerprint) = query_get(&pairs, "fp").or_else(|| query_get(&pairs, "fingerprint")) {
        put(map, "client-fingerprint", fingerprint);
    }
    if security == "reality" {
        let mut opts = Mapping::new();
        if let Some(key) = query_get(&pairs, "pbk") { put(&mut opts, "public-key", key); }
        if let Some(id) = query_get(&pairs, "sid") { put(&mut opts, "short-id", id); }
        if !opts.is_empty() { map.insert(Value::String("reality-opts".into()), Value::Mapping(opts)); }
    }
    let network = query_get(&pairs, "type").or_else(|| query_get(&pairs, "net")).unwrap_or("");
    if matches!(network, "ws" | "grpc" | "h2" | "http" | "xhttp") {
        put(map, "network", network);
    }
    if network == "ws" || network == "http" || network == "xhttp" {
        let mut opts = Mapping::new();
        if let Some(path) = query_get(&pairs, "path") { put(&mut opts, "path", path); }
        if let Some(host) = query_get(&pairs, "host") {
            let mut headers = Mapping::new();
            put(&mut headers, "Host", host);
            opts.insert(Value::String("headers".into()), Value::Mapping(headers));
        }
        if !opts.is_empty() {
            let key = if network == "http" { "http-opts" } else { "ws-opts" };
            map.insert(Value::String(key.into()), Value::Mapping(opts));
        }
    }
    if network == "grpc" {
        if let Some(name) = query_get(&pairs, "serviceName").or_else(|| query_get(&pairs, "path")) {
            let mut opts = Mapping::new();
            put(&mut opts, "grpc-service-name", name);
            map.insert(Value::String("grpc-opts".into()), Value::Mapping(opts));
        }
    }
    if kind == "hysteria2" || kind == "hysteria" {
        if let Some(obfs) = query_get(&pairs, "obfs") { put(map, "obfs", obfs); }
        if let Some(password) = query_get(&pairs, "obfs-password") { put(map, "obfs-password", password); }
    }
    if kind == "tuic" {
        if let Some(control) = query_get(&pairs, "congestion_control") { put(map, "congestion-controller", control); }
        if let Some(password) = query_get(&pairs, "password") { put(map, "password", password); }
    }
    if kind == "ss" {
        if query_flag(&pairs, "uot") { map.insert(Value::String("udp-over-tcp".into()), Value::Bool(true)); }
        if query_flag(&pairs, "tfo") { map.insert(Value::String("tfo".into()), Value::Bool(true)); }
        if let Some(plugin) = query_get(&pairs, "plugin") { apply_ss_plugin(map, plugin); }
    }
}

fn query_flag(pairs: &[(String, String)], key: &str) -> bool {
    pairs.iter().any(|(name, value)| name == key && !matches!(value.as_str(), "0" | "false" | "False"))
}

fn apply_ss_plugin(map: &mut Mapping, plugin: &str) {
    let mut parts = plugin.split(';');
    let name = parts.next().unwrap_or("");
    let mut options = Vec::new();
    for part in parts {
        if part.is_empty() { continue; }
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        options.push((key.to_string(), value.to_string()));
    }
    let find = |key: &str| options.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
    match name {
        "obfs-local" | "simple-obfs" => {
            put(map, "plugin", "obfs");
            let mut opts = Mapping::new();
            if let Some(mode) = find("obfs") { put(&mut opts, "mode", mode); }
            if let Some(host) = find("obfs-host") { put(&mut opts, "host", host); }
            map.insert(Value::String("plugin-opts".into()), Value::Mapping(opts));
        }
        "v2ray-plugin" => {
            put(map, "plugin", "v2ray-plugin");
            let mut opts = Mapping::new();
            put(&mut opts, "mode", "websocket");
            if let Some(host) = find("host").or_else(|| find("obfs-host")) { put(&mut opts, "host", host); }
            if let Some(path) = find("path") { put(&mut opts, "path", path); }
            if find("tls").is_some() { opts.insert(Value::String("tls".into()), Value::Bool(true)); }
            map.insert(Value::String("plugin-opts".into()), Value::Mapping(opts));
        }
        _ => {}
    }
}

fn apply_vmess_network(map: &mut Mapping, value: &serde_json::Value) {
    let net = value.get("net").and_then(|item| item.as_str()).unwrap_or("");
    let network = match net {
        "ws" | "httpupgrade" => "ws",
        "grpc" => "grpc",
        "h2" => "h2",
        "http" => "http",
        _ => "",
    };
    if network.is_empty() { return; }
    put(map, "network", network);
    let host = value.get("host").and_then(|item| item.as_str()).unwrap_or("");
    let path = value.get("path").and_then(|item| item.as_str()).unwrap_or("");
    if network == "grpc" {
        if !path.is_empty() {
            let mut opts = Mapping::new();
            put(&mut opts, "grpc-service-name", path);
            map.insert(Value::String("grpc-opts".into()), Value::Mapping(opts));
        }
        return;
    }
    if network == "ws" || network == "http" {
        let mut opts = Mapping::new();
        if !path.is_empty() { put(&mut opts, "path", path); }
        if !host.is_empty() {
            let mut headers = Mapping::new();
            put(&mut headers, "Host", host);
            opts.insert(Value::String("headers".into()), Value::Mapping(headers));
        }
        if !opts.is_empty() {
            let key = if network == "http" { "http-opts" } else { "ws-opts" };
            map.insert(Value::String(key.into()), Value::Mapping(opts));
        }
    }
}

fn editor_hit(search: &crate::widgets::TextSearch, row: &EditorRow) -> bool {
    search.hit(&row_label(row)) || search.hit(&row.title) || search.hit(&row.detail) || search.hit(&row.kind) || search.hit(&row.extra)
}

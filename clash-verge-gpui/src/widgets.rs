use crate::style::*;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::component::chart::LineChart;
use gpui_kit::{div, px, rgb, AnyElement, App, Hsla, IntoElement, ParentElement, SharedString, Styled};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;

pub fn dark(cx: &App) -> bool {
    cx.theme().mode.is_dark()
}

pub fn page_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x1C1E27).into() } else { rgb(0xECECEC).into() }
}

pub fn side_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x252736).into() } else { rgb(0xF7F7F8).into() }
}

pub fn card_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x2E303D).into() } else { rgb(0xFFFFFF).into() }
}

pub fn line(cx: &App) -> Hsla {
    cx.theme().border
}

pub fn muted(cx: &App) -> Hsla {
    cx.theme().muted_foreground
}

pub fn ink(cx: &App) -> Hsla {
    cx.theme().foreground
}

pub fn accent(cx: &App) -> Hsla {
    cx.theme().primary
}

pub fn spin() -> AnyElement {
    Spinner::new().xsmall().into_any_element()
}


pub fn card(cx: &App, title: impl Into<SharedString>, body: impl IntoElement) -> AnyElement {
    card_frame(cx, false, None, true, title_header(cx, title), body)
}

pub fn fill_card(cx: &App, title: impl Into<SharedString>, body: impl IntoElement, min_h: Option<f32>) -> AnyElement {
    card_frame(cx, true, min_h, true, title_header(cx, title), body)
}

pub fn card_with_action(
    cx: &App,
    title: impl Into<SharedString>,
    action: impl IntoElement,
    body: impl IntoElement,
) -> AnyElement {
    card_frame(cx, false, None, true, action_header(cx, title, action), body)
}

pub fn fill_card_with_action(
    cx: &App,
    title: impl Into<SharedString>,
    action: impl IntoElement,
    body: impl IntoElement,
    min_h: Option<f32>,
) -> AnyElement {
    card_frame(cx, true, min_h, true, action_header(cx, title, action), body)
}

pub fn open_card_with_action(
    cx: &App,
    title: impl Into<SharedString>,
    action: impl IntoElement,
    body: impl IntoElement,
    min_h: Option<f32>,
) -> AnyElement {
    card_frame(cx, true, min_h, false, action_header(cx, title, action), body)
}

fn title_header(cx: &App, title: impl Into<SharedString>) -> impl IntoElement {
    div().text_sm().font_semibold().text_color(ink(cx)).text_ellipsis().child(title.into())
}

fn action_header(cx: &App, title: impl Into<SharedString>, action: impl IntoElement) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().flex_1().min_w(px(0.)).text_sm().font_semibold().text_color(ink(cx)).text_ellipsis().child(title.into()))
        .child(action)
}

fn card_frame(
    cx: &App,
    fill: bool,
    min_h: Option<f32>,
    clip: bool,
    header: impl IntoElement,
    body: impl IntoElement,
) -> AnyElement {
    v_flex()
        .w_full()
        .min_w(px(0.))
        .when(fill, |this| this.flex_grow(1.))
        .when_some(min_h, |this, height| this.min_h(px(height)))
        .gap_2()
        .p(px(14.))
        .rounded(px(12.))
        .bg(card_bg(cx))
        .border_1()
        .border_color(line(cx))
        .when(clip, |this| this.overflow_hidden())
        .child(header)
        .child(if fill {
            div().w_full().flex_grow(1.).child(body).into_any_element()
        } else {
            body.into_any_element()
        })
        .into_any_element()
}

pub fn kv(cx: &App, name: &str, value: impl Into<SharedString>) -> AnyElement {
    h_flex()
        .w_full()
        .min_w(px(0.))
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().flex_shrink_0().text_xs().text_color(muted(cx)).child(name.to_string()))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_xs()
                .text_right()
                .text_color(ink(cx))
                .text_ellipsis()
                .child(value.into()),
        )
        .into_any_element()
}

pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

pub fn speed(value: u64) -> String {
    format!("{}/s", bytes(value))
}

pub fn stamp(value: Option<i64>) -> String {
    let Some(raw) = value else {
        return "—".into();
    };
    let secs = if raw > 10_000_000_000 { raw / 1000 } else { raw };
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

pub fn delay_text(ms: Option<i64>, testing: bool) -> String {
    if testing {
        return "测试中".into();
    }
    match ms {
        Some(value) if value > 0 => format!("{value} ms"),
        Some(_) => "超时".into(),
        None => "未测试".into(),
    }
}

pub fn delay_color(ms: Option<i64>) -> Hsla {
    match ms {
        Some(value) if value > 0 && value < 200 => rgb(0x34C759).into(),
        Some(value) if value >= 200 && value < 500 => rgb(0xFF9F0A).into(),
        Some(value) if value >= 500 => rgb(0xFF453A).into(),
        Some(_) => rgb(0xFF453A).into(),
        None => rgb(0x8E8E93).into(),
    }
}

pub fn kind_label(kind: &str) -> &str {
    match kind {
        "remote" => "远程",
        "local" => "本地",
        "merge" => "合并",
        "script" => "脚本",
        "rules" => "规则",
        "proxies" => "代理",
        "groups" => "代理组",
        _ => kind,
    }
}


pub fn page_frame(
    cx: &App,
    title: impl Into<SharedString>,
    actions: impl IntoElement,
    body: impl IntoElement,
) -> AnyElement {
    v_flex()
        .size_full()
        .min_w(px(0.))
        .min_h(px(0.))
        .overflow_hidden()
        .child(
            h_flex()
                .h(px(58.))
                .w_full()
                .min_w(px(0.))
                .flex_none()
                .px(px(20.))
                .items_center()
                .justify_between()
                .gap_3()
                .border_b_1()
                .border_color(line(cx))
                .child(div().flex_1().min_w(px(0.)).text_lg().font_semibold().text_ellipsis().text_color(ink(cx)).child(title.into()))
                .child(h_flex().flex_shrink_0().gap_2().items_center().child(actions)),
        )
        .child(div().flex_1().w_full().min_h(px(0.)).min_w(px(0.)).overflow_y_scrollbar().id("page-scroll").pt(px(14.)).pb(px(40.)).px(px(16.)).child(body))
        .into_any_element()
}

pub fn setting_row(label: impl Into<SharedString>, control: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(40.))
        .px(px(8.))
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().text_sm().text_color(ink(cx)).child(label.into()))
        .child(control)
        .into_any_element()
}

pub fn setting_link(cx: &App, label: impl Into<SharedString>, hint: impl Into<SharedString>) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(40.))
        .px(px(8.))
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().text_sm().text_color(ink(cx)).child(label.into()))
        .child(h_flex().gap_2().items_center().child(div().text_xs().text_color(muted(cx)).child(hint.into())).child(div().text_color(muted(cx)).child(">")))
        .into_any_element()
}

pub fn section_card(title: impl Into<SharedString>, body: impl IntoElement, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .rounded(px(8.))
        .bg(card_bg(cx))
        .border_1()
        .border_color(line(cx))
        .child(div().px(px(16.)).pt(px(14.)).pb(px(6.)).text_lg().font_semibold().text_color(ink(cx)).child(title.into()))
        .child(body)
        .into_any_element()
}

pub fn byte_parts(value: u64) -> (String, String) {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = value as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        (format!("{value}"), UNITS[unit].into())
    } else if size >= 100.0 {
        (format!("{size:.0}"), UNITS[unit].into())
    } else {
        (format!("{size:.1}"), UNITS[unit].into())
    }
}

pub fn speed_parts(value: u64) -> (String, String) {
    let (number, unit) = byte_parts(value);
    (number, format!("{unit}/s"))
}

pub fn traffic_window(history: &[(u64, u64)], minutes: usize) -> Vec<(f64, f64)> {
    let slots = if minutes <= 1 { 60 } else { 80 };
    let seconds = minutes.saturating_mul(60).max(slots);
    let take = seconds.min(history.len());
    let recent: Vec<(u64, u64)> = if take == 0 {
        Vec::new()
    } else {
        history[history.len() - take..].to_vec()
    };
    if recent.is_empty() {
        return vec![(0.0, 0.0); slots];
    }
    if recent.len() <= slots {
        let mut padded = vec![(0.0, 0.0); slots - recent.len()];
        padded.extend(recent.into_iter().map(|(up, down)| (up as f64, down as f64)));
        return padded;
    }
    let mut out = Vec::with_capacity(slots);
    for index in 0..slots {
        let start = index * recent.len() / slots;
        let end = ((index + 1) * recent.len() / slots).max(start + 1);
        let chunk = &recent[start..end];
        let count = chunk.len() as f64;
        let up = chunk.iter().map(|item| item.0 as f64).sum::<f64>() / count;
        let down = chunk.iter().map(|item| item.1 as f64).sum::<f64>() / count;
        out.push((up, down));
    }
    out
}

pub fn spark_window(history: &[(u64, u64)]) -> Vec<(f64, f64)> {
    let take = 36.min(history.len());
    if take == 0 {
        return vec![(0.0, 0.0), (0.0, 0.0)];
    }
    history[history.len() - take..]
        .iter()
        .map(|(up, down)| (*up as f64, *down as f64))
        .collect()
}

pub fn traffic_plot(prefix: &str, samples: &[(f64, f64)], height: f32, axis: bool, start: &str, end: &str, smooth: bool) -> AnyElement {
    let mut samples = samples.to_vec();
    if samples.len() < 2 {
        samples.insert(0, (0.0, 0.0));
    }
    let last = samples.len() - 1;
    let max = samples.iter().fold(1.0_f64, |acc, (up, down)| acc.max(*up).max(*down));
    let up: Vec<(usize, f64)> = samples.iter().enumerate().map(|(index, (value, _))| (index, *value)).collect();
    let down: Vec<(usize, f64)> = samples.iter().enumerate().map(|(index, (_, value))| (index, *value)).collect();
    let start_down = start.to_string();
    let end_down = end.to_string();
    let up_id = SharedString::from(format!("{prefix}-up"));
    let down_id = SharedString::from(format!("{prefix}-down"));
    let up_chart = LineChart::new(up)
        .id(up_id)
        .x(|(_, _)| String::new())
        .y(|(_, value)| *value)
        .stroke(rgb(0xFF9F0A))
        .x_axis(axis)
        .y_axis(false)
        .grid(false)
        .interactive(false)
        .appear(false)
        .y_domain(0.0_f64, max)
        .y_padding(6.0, 2.0);
    let down_chart = LineChart::new(down)
        .id(down_id)
        .x(move |(index, _)| if *index == 0 { start_down.clone() } else if *index == last { end_down.clone() } else { String::new() })
        .y(|(_, value)| *value)
        .stroke(rgb(0x0A84FF))
        .x_axis(axis)
        .y_axis(false)
        .grid(axis)
        .interactive(false)
        .appear(false)
        .x_tick_count(2)
        .y_domain(0.0_f64, max)
        .y_padding(6.0, 2.0);
    let up_chart = if smooth { up_chart.natural() } else { up_chart.linear() };
    let down_chart = if smooth { down_chart.natural() } else { down_chart.linear() };
    let label_gap = if axis { 22.0 } else { 0.0 };
    div()
        .relative()
        .h(px(height + label_gap))
        .w_full()
        .child(div().absolute().top_0().left_0().right_0().h(px(height)).child(up_chart))
        .child(div().absolute().top_0().left_0().right_0().h(px(height)).child(down_chart))
        .into_any_element()
}


pub struct TextSearch {
    query: String,
    lower: String,
    case_sensitive: bool,
    regex: Option<regex::Regex>,
    invalid: bool,
}

impl TextSearch {
    pub fn new(query: &str, case_sensitive: bool, whole_word: bool, use_regex: bool) -> Self {
        let query = query.to_string();
        if query.is_empty() {
            return Self { query, lower: String::new(), case_sensitive, regex: None, invalid: false };
        }
        if use_regex || whole_word {
            let pattern = if use_regex { query.clone() } else { format!("(?-u:\\b){}(?-u:\\b)", regex::escape(&query)) };
            let built = regex::RegexBuilder::new(&pattern).case_insensitive(!case_sensitive).build();
            return match built {
                Ok(regex) => Self { lower: query.to_lowercase(), query, case_sensitive, regex: Some(regex), invalid: false },
                Err(_) => Self { lower: String::new(), query, case_sensitive, regex: None, invalid: true },
            };
        }
        Self { lower: query.to_lowercase(), query, case_sensitive, regex: None, invalid: false }
    }

    pub fn idle(&self) -> bool { self.query.is_empty() }

    pub fn invalid(&self) -> bool { self.invalid }

    pub fn hit(&self, text: &str) -> bool {
        if self.invalid { return false; }
        if self.query.is_empty() { return true; }
        if let Some(regex) = &self.regex { return regex.is_match(text); }
        if self.case_sensitive { text.contains(&self.query) } else { text.to_lowercase().contains(&self.lower) }
    }
}

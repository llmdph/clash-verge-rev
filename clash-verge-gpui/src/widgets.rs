use crate::motion;
use crate::style::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, SharedString, Window, WindowControlArea, div, linear_color_stop,
    linear_gradient, px, rgb,
};

pub const HEADER_HEIGHT: f32 = 52.0;
const WIN_CONTROLS_RESERVE: f32 = if cfg!(target_os = "macos") { 20.0 } else { 148.0 };

// ── Color & Surface Palette ──────────────────────────────────────────────────

pub fn dark(cx: &App) -> bool {
    cx.theme().mode.is_dark()
}

pub fn page_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x111319).into() } else { rgb(0xF4F5F8).into() }
}

pub fn side_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x161922).into() } else { rgb(0xFAFBFD).into() }
}

pub fn card_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x1C202B).into() } else { rgb(0xFFFFFF).into() }
}

pub fn well_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x232836).into() } else { rgb(0xF1F3F7).into() }
}

pub fn hover_bg(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x272D3E).into() } else { rgb(0xEEF2F8).into() }
}

pub fn line(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x2A3042).into() } else { rgb(0xE4E8F0).into() }
}

pub fn line_strong(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x373F56).into() } else { rgb(0xCFD6E4).into() }
}

pub fn muted(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x94A0B8).into() } else { rgb(0x647087).into() }
}

pub fn subtle(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x8894AC).into() } else { rgb(0x5B667D).into() }
}

pub fn ink(cx: &App) -> Hsla {
    if dark(cx) { rgb(0xF1F4FA).into() } else { rgb(0x141824).into() }
}

pub fn accent(cx: &App) -> Hsla {
    cx.theme().primary
}

pub fn success_color() -> Hsla {
    rgb(0x16A34A).into()
}

pub fn success_text(cx: &App) -> Hsla {
    if dark(cx) { rgb(0x4ADE80).into() } else { rgb(0x15803D).into() }
}

pub fn warning_color() -> Hsla {
    rgb(0xD97706).into()
}

pub fn warning_text(cx: &App) -> Hsla {
    if dark(cx) { rgb(0xFBBF24).into() } else { rgb(0xB45309).into() }
}

pub fn danger_color() -> Hsla {
    rgb(0xDC2626).into()
}

pub fn danger_text(cx: &App) -> Hsla {
    if dark(cx) { rgb(0xF87171).into() } else { rgb(0xDC2626).into() }
}

pub fn info_color() -> Hsla {
    rgb(0x3B82F6).into()
}

pub(crate) fn relative_luminance(color: Hsla) -> f32 {
    let c = gpui_kit::Rgba::from(color);
    let linearize = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linearize(c.r) + 0.7152 * linearize(c.g) + 0.0722 * linearize(c.b)
}

pub fn spin() -> AnyElement {
    Spinner::new().xsmall().into_any_element()
}

// ── Page Frames ──────────────────────────────────────────────────────────────

/// Standard scrollable page layout with a clean top header bar.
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
        .child(page_header(cx, title, actions))
        .child(
            div()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_y_scrollbar()
                .id("page-scroll")
                .pt(px(16.))
                .pb(px(36.))
                .px(px(20.))
                .child(body),
        )
        .into_any_element()
}

/// Full-viewport flex page layout where the inner body manages its own scrolling
/// (used for Logs, Rules, Connections, and Proxies so lists fill 100% height cleanly).
pub fn page_frame_fixed(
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
        .child(page_header(cx, title, actions))
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_hidden()
                .pt(px(14.))
                .pb(px(16.))
                .px(px(20.))
                .child(body),
        )
        .into_any_element()
}

fn page_header(
    cx: &App,
    title: impl Into<SharedString>,
    actions: impl IntoElement,
) -> AnyElement {
    h_flex()
        .h(px(HEADER_HEIGHT))
        .w_full()
        .min_w(px(0.))
        .flex_none()
        .pl(px(20.))
        .pr(px(WIN_CONTROLS_RESERVE))
        .items_center()
        .justify_between()
        .gap_3()
        .bg(page_bg(cx))
        .border_b_1()
        .border_color(line(cx))
        .child(
            h_flex()
                .flex_1()
                .h_full()
                .min_w(px(48.))
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .text_lg()
                        .font_semibold()
                        .text_ellipsis()
                        .text_color(ink(cx))
                        .child(title.into()),
                ),
        )
        .child(h_flex().flex_shrink_0().gap_2().items_center().child(actions))
        .into_any_element()
}

// ── Modern Cards ─────────────────────────────────────────────────────────────

pub fn icon_badge(icon: IconName, color: Hsla) -> AnyElement {
    div()
        .w(px(28.))
        .h(px(28.))
        .rounded(px(8.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(color.opacity(0.13))
        .text_color(color)
        .child(Icon::new(icon).small())
        .into_any_element()
}

pub fn icon_card(
    cx: &App,
    icon: IconName,
    icon_color: Hsla,
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
    body: impl IntoElement,
    min_h: Option<f32>,
    clip: bool,
) -> AnyElement {
    let header = h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .gap_2()
                .child(icon_badge(icon, icon_color))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .font_semibold()
                        .text_color(ink(cx))
                        .text_ellipsis()
                        .child(title.into()),
                ),
        )
        .children(action);
    card_frame(cx, true, min_h, clip, header, body)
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
        .gap_3()
        .p(px(16.))
        .rounded(px(14.))
        .bg(card_bg(cx))
        .border_1()
        .border_color(line(cx))
        .when(!dark(cx), |this| this.shadow_xs())
        .when(clip, |this| this.overflow_hidden())
        .child(header)
        .child(if fill {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.))
                .flex_grow(1.)
                .child(body)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.))
                .child(body)
                .into_any_element()
        })
        .into_any_element()
}

pub fn section_card_icon(
    cx: &App,
    icon: IconName,
    icon_color: Hsla,
    title: impl Into<SharedString>,
    body: impl IntoElement,
) -> AnyElement {
    v_flex()
        .w_full()
        .rounded(px(14.))
        .bg(card_bg(cx))
        .border_1()
        .border_color(line(cx))
        .when(!dark(cx), |this| this.shadow_xs())
        .overflow_hidden()
        .child(
            h_flex()
                .w_full()
                .px(px(16.))
                .py(px(12.))
                .gap_2()
                .items_center()
                .border_b_1()
                .border_color(line(cx))
                .child(icon_badge(icon, icon_color))
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(ink(cx))
                        .child(title.into()),
                ),
        )
        .child(v_flex().p(px(10.)).child(body))
        .into_any_element()
}

// ── Modals & Slide-Over Drawers ──────────────────────────────────────────────

/// Centered animated modal dialog with backdrop fade + card lift + click-outside close.
#[allow(clippy::too_many_arguments)]
pub fn modal_shell(
    id: &'static str,
    width: f32,
    max_body_h: f32,
    title: impl Into<SharedString>,
    icon: Option<(IconName, Hsla)>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let on_close = std::rc::Rc::new(on_close);
    let close_backdrop = on_close.clone();
    let close_btn = on_close;
    let card = v_flex()
        .id(SharedString::from(format!("modal-card-{id}")))
        .w(px(width))
        .max_w_full()
        .max_h_full()
        .overflow_hidden()
        .bg(card_bg(cx))
        .rounded(px(16.))
        .border_1()
        .border_color(line_strong(cx))
        .shadow_xl()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .px(px(18.))
                .py(px(14.))
                .items_center()
                .justify_between()
                .gap_2()
                .border_b_1()
                .border_color(line(cx))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap_2()
                        .when_some(icon, |row, (ic, color)| row.child(icon_badge(ic, color)))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_base()
                                .font_semibold()
                                .text_ellipsis()
                                .text_color(ink(cx))
                                .child(title.into()),
                        ),
                )
                .child(
                    Button::new(SharedString::from(format!("modal-x-{id}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .on_click(move |_: &ClickEvent, window, cx| close_btn(window, cx)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .max_h(px(max_body_h))
                .overflow_y_scrollbar()
                .id(SharedString::from(format!("modal-scroll-{id}")))
                .px(px(18.))
                .py(px(14.))
                .child(body),
        )
        .when_some(footer, |this, footer| {
            this.child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .px(px(18.))
                    .py(px(12.))
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .border_t_1()
                    .border_color(line(cx))
                    .bg(well_bg(cx).opacity(0.45))
                    .child(footer),
            )
        });

    let animated_card = motion::modal_enter(card, SharedString::from(format!("modal-anim-{id}")));
    let backdrop = div()
        .id(SharedString::from(format!("modal-mask-{id}")))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(20.))
        .bg(rgb(0x000000).opacity(if dark(cx) { 0.58 } else { 0.36 }))
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            close_backdrop(window, cx);
        })
        .child(animated_card);

    motion::backdrop_enter(backdrop, SharedString::from(format!("modal-bg-{id}")))
}

/// Right-side slide-over drawer with smooth horizontal slide+fade entrance.
#[allow(clippy::too_many_arguments)]
pub fn drawer_shell(
    id: &'static str,
    width: f32,
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let on_close = std::rc::Rc::new(on_close);
    let close_backdrop = on_close.clone();
    let close_btn = on_close;
    let panel = v_flex()
        .id(SharedString::from(format!("drawer-panel-{id}")))
        .w(px(width))
        .max_w_full()
        .h_full()
        .overflow_hidden()
        .bg(card_bg(cx))
        .border_l_1()
        .border_color(line_strong(cx))
        .shadow_2xl()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .px(px(18.))
                .py(px(14.))
                .items_center()
                .justify_between()
                .gap_2()
                .border_b_1()
                .border_color(line(cx))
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
                                .child(title.into()),
                        )
                        .when_some(subtitle, |col, sub| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_ellipsis()
                                    .text_color(muted(cx))
                                    .child(sub),
                            )
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("drawer-x-{id}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .on_click(move |_: &ClickEvent, window, cx| close_btn(window, cx)),
                ),
        )
        .child(
            div()
                .flex_1()
                .w_full()
                .min_h(px(0.))
                .overflow_y_scrollbar()
                .id(SharedString::from(format!("drawer-scroll-{id}")))
                .px(px(18.))
                .py(px(14.))
                .child(body),
        )
        .when_some(footer, |this, footer| {
            this.child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .px(px(18.))
                    .py(px(12.))
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .border_t_1()
                    .border_color(line(cx))
                    .bg(well_bg(cx).opacity(0.45))
                    .child(footer),
            )
        });

    let animated = motion::drawer_enter(panel, SharedString::from(format!("drawer-anim-{id}")));
    let backdrop = div()
        .id(SharedString::from(format!("drawer-mask-{id}")))
        .absolute()
        .top(px(HEADER_HEIGHT))
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .justify_end()
        .bg(rgb(0x000000).opacity(if dark(cx) { 0.45 } else { 0.25 }))
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            close_backdrop(window, cx);
        })
        .child(animated);

    motion::backdrop_enter(backdrop, SharedString::from(format!("drawer-bg-{id}")))
}

// ── Spring Segmented Tabs ────────────────────────────────────────────────────

/// Spring-animated segmented control backed by `gpui-component`'s `TabBar::segmented()`.
pub fn segmented_tabs(
    id: impl Into<ElementId>,
    labels: Vec<SharedString>,
    selected_index: usize,
    on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut bar = TabBar::new(id)
        .segmented()
        .small()
        .selected_index(selected_index)
        .on_click(on_select);
    for label in labels {
        bar = bar.child(Tab::new().label(label));
    }
    bar.into_any_element()
}

// ── Rows, Badges, Empty & Loading States ─────────────────────────────────────

pub fn kv(cx: &App, name: &str, value: impl Into<SharedString>) -> AnyElement {
    h_flex()
        .w_full()
        .min_w(px(0.))
        .min_h(px(26.))
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(muted(cx))
                .child(name.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_xs()
                .font_medium()
                .text_right()
                .text_color(ink(cx))
                .text_ellipsis()
                .child(value.into()),
        )
        .into_any_element()
}

pub fn setting_row(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(42.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(9.))
        .items_center()
        .justify_between()
        .gap_3()
        .hover(|this| this.bg(hover_bg(cx).opacity(0.6)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_sm()
                .font_medium()
                .text_color(ink(cx))
                .child(label.into()),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
        .into_any_element()
}

pub fn setting_row_desc(
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(52.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(9.))
        .items_center()
        .justify_between()
        .gap_3()
        .hover(|this| this.bg(hover_bg(cx).opacity(0.6)))
        .child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(ink(cx))
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted(cx))
                        .whitespace_normal()
                        .child(desc.into()),
                ),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
        .into_any_element()
}

pub fn setting_link_icon(
    cx: &App,
    icon: IconName,
    icon_color: Hsla,
    label: impl Into<SharedString>,
    trailing: Option<AnyElement>,
) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(42.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(9.))
        .items_center()
        .justify_between()
        .gap_3()
        .cursor_pointer()
        .hover(|this| this.bg(hover_bg(cx).opacity(0.75)))
        .child(
            h_flex()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(26.))
                        .h(px(26.))
                        .rounded(px(7.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(icon_color.opacity(0.12))
                        .text_color(icon_color)
                        .child(Icon::new(icon).xsmall()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_sm()
                        .font_medium()
                        .text_color(ink(cx))
                        .text_ellipsis()
                        .child(label.into()),
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap_2()
                .items_center()
                .children(trailing)
                .child(Icon::new(IconName::ChevronRight).xsmall().text_color(subtle(cx))),
        )
        .into_any_element()
}

struct StatusPill {
    text: SharedString,
    color: Hsla,
}

fn readable_pill_text(color: Hsla, cx: &App) -> Hsla {
    if color == success_color() {
        return success_text(cx);
    }
    if color == warning_color() {
        return warning_text(cx);
    }
    if color == danger_color() {
        return danger_text(cx);
    }
    let mut fg = color;
    if dark(cx) {
        for _ in 0..10 {
            if relative_luminance(fg) >= 0.24 || fg.l >= 0.82 {
                break;
            }
            fg.l = (fg.l + 0.05).min(0.82);
        }
    } else {
        for _ in 0..10 {
            if relative_luminance(fg) <= 0.16 || fg.l <= 0.18 {
                break;
            }
            fg.l = (fg.l - 0.05).max(0.18);
        }
    }
    fg
}

impl gpui_kit::RenderOnce for StatusPill {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fg = readable_pill_text(self.color, cx);
        div()
            .flex_shrink_0()
            .whitespace_nowrap()
            .px(px(8.))
            .py(px(2.))
            .rounded(px(999.))
            .bg(self.color.opacity(if dark(cx) { 0.16 } else { 0.12 }))
            .border_1()
            .border_color(self.color.opacity(if dark(cx) { 0.30 } else { 0.28 }))
            .text_xs()
            .font_medium()
            .text_color(fg)
            .child(self.text)
    }
}

impl IntoElement for StatusPill {
    type Element = gpui_kit::ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        gpui_kit::ViewElement::new(self)
    }
}

pub fn status_pill(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    StatusPill {
        text: text.into(),
        color,
    }
    .into_any_element()
}

pub fn proto_badge(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(well_bg(cx))
        .border_1()
        .border_color(line(cx))
        .text_xs()
        .text_color(muted(cx))
        .child(text.into())
        .into_any_element()
}

pub fn empty_state(
    cx: &App,
    icon: IconName,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> AnyElement {
    v_flex()
        .w_full()
        .py(px(44.))
        .px(px(20.))
        .items_center()
        .justify_center()
        .gap_3()
        .child(
            div()
                .w(px(48.))
                .h(px(48.))
                .rounded(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .bg(well_bg(cx))
                .border_1()
                .border_color(line(cx))
                .text_color(muted(cx))
                .child(Icon::new(icon).large()),
        )
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(ink(cx))
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_xs()
                .text_center()
                .whitespace_normal()
                .text_color(muted(cx))
                .child(subtitle.into()),
        )
        .children(action)
        .into_any_element()
}

pub fn skeleton_line(id: impl Into<ElementId>, width_px: f32, height_px: f32) -> AnyElement {
    div()
        .id(id)
        .w(px(width_px))
        .h(px(height_px))
        .child(Skeleton::new().w_full().h_full().rounded(px(6.)))
        .into_any_element()
}

// ── Formatting Helpers ───────────────────────────────────────────────────────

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
        .map(|time| time.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

pub fn delay_text_i18n(ms: Option<i64>, testing: bool, english: bool) -> String {
    if testing {
        return if english { "Testing".into() } else { "测试中".into() };
    }
    match ms {
        Some(value) if value > 0 => format!("{value} ms"),
        Some(_) => if english { "Timeout".into() } else { "超时".into() },
        None => if english { "Untested".into() } else { "未测试".into() },
    }
}

pub fn delay_color(ms: Option<i64>, cx: &App) -> Hsla {
    match ms {
        Some(value) if value > 0 && value < 200 => success_text(cx),
        Some(value) if value >= 200 && value < 500 => warning_text(cx),
        Some(_) => danger_text(cx),
        None => muted(cx),
    }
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

// ── Traffic Charts (Interactive Multi-Series AreaChart) ──────────────────────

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
    const SLOTS: usize = 36;
    let take = SLOTS.min(history.len());
    if take == 0 {
        return vec![(0.0, 0.0); SLOTS];
    }
    let mut padded = vec![(0.0, 0.0); SLOTS.saturating_sub(take)];
    padded.extend(
        history[history.len() - take..]
            .iter()
            .map(|(up, down)| (*up as f64, *down as f64)),
    );
    padded
}

#[derive(Clone)]
struct TrafficPoint {
    label: SharedString,
    up: f64,
    down: f64,
}

/// Interactive dual-series gradient AreaChart for the Home Traffic Stats card.
#[allow(clippy::too_many_arguments)]
pub fn traffic_area_chart(
    id: &str,
    samples: &[(f64, f64)],
    height: f32,
    minutes: usize,
    smooth: bool,
    upload_name: &str,
    download_name: &str,
    cx: &App,
) -> AnyElement {
    let mut samples = samples.to_vec();
    while samples.len() < 2 {
        samples.insert(0, (0.0, 0.0));
    }
    let len = samples.len();
    let max = samples
        .iter()
        .fold(1024.0_f64, |acc, (up, down)| acc.max(*up).max(*down));
    let total_secs = (minutes.max(1) * 60) as f64;
    let english = upload_name == "Upload";
    let data: Vec<TrafficPoint> = samples
        .into_iter()
        .enumerate()
        .map(|(i, (up, down))| {
            let secs_ago = ((len - 1 - i) as f64 / (len - 1).max(1) as f64 * total_secs).round() as u64;
            let label: SharedString = if secs_ago == 0 {
                if english { "Now".into() } else { "现在".into() }
            } else if secs_ago >= 60 {
                let mins = secs_ago / 60;
                let rem = secs_ago % 60;
                if english {
                    if rem == 0 {
                        format!("-{mins}m").into()
                    } else {
                        format!("-{mins}m{rem}s").into()
                    }
                } else if rem == 0 {
                    format!("{mins} 分钟前").into()
                } else {
                    format!("{mins} 分 {rem} 秒前").into()
                }
            } else if english {
                format!("-{secs_ago}s").into()
            } else {
                format!("{secs_ago} 秒前").into()
            };
            TrafficPoint { label, up, down }
        })
        .collect();

    let up_color: Hsla = rgb(0xF59E0B).into();
    let up_text_color: Hsla = warning_text(cx);
    let down_color: Hsla = accent(cx);
    let up_fill = linear_gradient(
        180.,
        linear_color_stop(up_color.opacity(0.28), 0.),
        linear_color_stop(up_color.opacity(0.01), 1.),
    );
    let down_fill = linear_gradient(
        180.,
        linear_color_stop(down_color.opacity(0.32), 0.),
        linear_color_stop(down_color.opacity(0.02), 1.),
    );

    let mut chart = AreaChart::new(data)
        .id(SharedString::from(id.to_string()))
        .x(|p| p.label.clone())
        .y(|p| p.down)
        .stroke(down_color)
        .fill(down_fill)
        .name(download_name.to_string());
    chart = if smooth { chart.natural() } else { chart.linear() };
    chart = chart
        .y(|p| p.up)
        .stroke(up_color)
        .fill(up_fill)
        .name(upload_name.to_string());
    chart = if smooth { chart.natural() } else { chart.linear() };

    let chart = chart
        .x_axis(false)
        .y_axis(false)
        .grid(true)
        .grid_dashed(true)
        .interactive(true)
        .appear(true)
        .appear_key((minutes, smooth))
        .y_domain(0.0_f64, max)
        .y_padding(12.0, 2.0)
        .tooltip_title(|p| p.label.clone())
        .tooltip_value(|_, _, val| speed(val.max(0.0) as u64).into())
        .tooltip_value_color(move |_, idx, _| if idx == 0 { down_color } else { up_text_color });

    div().w_full().h(px(height)).child(chart).into_any_element()
}

/// Compact gradient sparkline for the sidebar footer.
pub fn sidebar_sparkline(samples: &[(f64, f64)], height: f32, cx: &App) -> AnyElement {
    let mut samples = samples.to_vec();
    while samples.len() < 2 {
        samples.insert(0, (0.0, 0.0));
    }
    let max = samples
        .iter()
        .fold(1024.0_f64, |acc, (up, down)| acc.max(*up).max(*down));
    let data: Vec<TrafficPoint> = samples
        .into_iter()
        .enumerate()
        .map(|(i, (up, down))| TrafficPoint {
            label: i.to_string().into(),
            up,
            down,
        })
        .collect();
    let up_color: Hsla = rgb(0xF59E0B).into();
    let down_color: Hsla = accent(cx);
    let chart = AreaChart::new(data)
        .id("sidebar-sparkline")
        .x(|p| p.label.clone())
        .y(|p| p.down)
        .stroke(down_color)
        .fill(linear_gradient(
            180.,
            linear_color_stop(down_color.opacity(0.28), 0.),
            linear_color_stop(down_color.opacity(0.0), 1.),
        ))
        .natural()
        .y(|p| p.up)
        .stroke(up_color)
        .fill(linear_gradient(
            180.,
            linear_color_stop(up_color.opacity(0.22), 0.),
            linear_color_stop(up_color.opacity(0.0), 1.),
        ))
        .natural()
        .x_axis(false)
        .y_axis(false)
        .grid(false)
        .interactive(false)
        .appear(false)
        .y_domain(0.0_f64, max)
        .y_padding(4.0, 1.0);

    div().w_full().h(px(height)).child(chart).into_any_element()
}

// ── Search Matcher ───────────────────────────────────────────────────────────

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
            return Self {
                query,
                lower: String::new(),
                case_sensitive,
                regex: None,
                invalid: false,
            };
        }
        if use_regex || whole_word {
            let pattern = if use_regex {
                query.clone()
            } else {
                format!("(?-u:\\b){}(?-u:\\b)", regex::escape(&query))
            };
            let built = regex::RegexBuilder::new(&pattern)
                .case_insensitive(!case_sensitive)
                .build();
            return match built {
                Ok(regex) => Self {
                    lower: query.to_lowercase(),
                    query,
                    case_sensitive,
                    regex: Some(regex),
                    invalid: false,
                },
                Err(_) => Self {
                    lower: String::new(),
                    query,
                    case_sensitive,
                    regex: None,
                    invalid: true,
                },
            };
        }
        Self {
            lower: query.to_lowercase(),
            query,
            case_sensitive,
            regex: None,
            invalid: false,
        }
    }

    pub fn idle(&self) -> bool {
        self.query.is_empty()
    }

    pub fn invalid(&self) -> bool {
        self.invalid
    }

    pub fn hit(&self, text: &str) -> bool {
        if self.invalid {
            return false;
        }
        if self.query.is_empty() {
            return true;
        }
        if let Some(regex) = &self.regex {
            return regex.is_match(text);
        }
        if self.case_sensitive {
            text.contains(&self.query)
        } else {
            text.to_lowercase().contains(&self.lower)
        }
    }
}

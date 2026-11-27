use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::animation::{EffectTransition, ease_out_cubic};
use gpui_kit::base::{TransitionId, spring};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ElementId, Hsla, IntoElement, ParentElement,
    Pixels, Radians, Styled, Window, bounce, div, ease_in_out, px, radians,
};

/// Smooth subtle page entrance transition keyed on `(page, epoch)`.
pub fn page_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(190))
        .ease(ease_out_cubic)
        .slide_y(px(8.), px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Modal card entrance transition (subtle lift + fade).
pub fn modal_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(180))
        .ease(ease_out_cubic)
        .slide_y(px(12.), px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Backdrop dim fade-in transition.
pub fn backdrop_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(140))
        .ease(ease_out_cubic)
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Right-side slide-over drawer entrance transition.
pub fn drawer_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(210))
        .ease(ease_out_cubic)
        .slide_x(px(28.), px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Floating popover / dropdown entrance transition.
pub fn popover_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(130))
        .ease(ease_out_cubic)
        .slide_y(px(-6.), px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Toast notification slide + fade entrance transition.
pub fn toast_enter<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
    from_left: bool,
) -> AnyElement {
    let start_x = if from_left { px(-18.) } else { px(18.) };
    EffectTransition::new(Duration::from_millis(200))
        .ease(ease_out_cubic)
        .slide_x(start_x, px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// Physics spring-driven width (e.g. sidebar collapse/expand).
pub fn spring_width(
    id: impl Into<TransitionId>,
    target: f32,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let value = spring(id, target, cx.theme().motion_tokens().spring_move, window, cx);
    px(value.max(0.0))
}

/// Physics spring-driven chevron rotation (0 rad collapsed, PI/2 rad expanded).
pub fn spring_chevron_angle(
    id: impl Into<TransitionId>,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> Radians {
    let target = if open { std::f32::consts::FRAC_PI_2 } else { 0.0 };
    let angle = spring(id, target, cx.theme().motion_tokens().spring_control, window, cx);
    radians(angle)
}

/// Live status dot with breathing halo when active.
pub fn pulsing_dot(id: impl Into<ElementId>, color: Hsla, active: bool) -> AnyElement {
    if !active {
        return div()
            .w(px(7.))
            .h(px(7.))
            .rounded(px(999.))
            .flex_shrink_0()
            .bg(color)
            .into_any_element();
    }
    let halo = div()
        .absolute()
        .inset_0()
        .rounded(px(999.))
        .bg(color.opacity(0.45))
        .with_animation(
            id,
            Animation::new(Duration::from_millis(1600))
                .repeat()
                .with_easing(bounce(ease_in_out)),
            move |el, delta| {
                let alpha = 0.15 + delta * 0.45;
                el.bg(color.opacity(alpha))
            },
        );
    div()
        .relative()
        .w(px(12.))
        .h(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(halo)
        .child(
            div()
                .w(px(6.))
                .h(px(6.))
                .rounded(px(999.))
                .bg(color),
        )
        .into_any_element()
}

/// Continuously rotating icon for active refresh/testing states.
pub fn spinning_icon(id: impl Into<ElementId>, icon: IconName, color: Hsla) -> AnyElement {
    Icon::new(icon)
        .xsmall()
        .text_color(color)
        .with_animation(
            id,
            Animation::new(Duration::from_millis(900)).repeat(),
            |el, delta| el.rotate(radians(delta * std::f32::consts::TAU)),
        )
        .into_any_element()
}

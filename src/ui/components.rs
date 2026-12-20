//! Reusable Rune UI primitives for Minimaldoro.
//!
//! All controls follow Warm Editorial Minimalism across calibrated Light and Dark
//! themes: continuous superellipse corners, tactile hover and press feedback,
//! keyboard focus rings, return-key activation, and accessible labels/roles.

use rune::{Color, Cursor, El, Icon, LiveRegion, Tx, TxHandler, el, icon, row, text};

use crate::state::{AppState, ToastState};
use crate::ui::icons;
use crate::ui::theme::{UiTheme, font_body_medium, font_label, font_micro};

/// Signature warm vermilion primary CTA button (`t.accent` -> `t.accent_end`).
pub fn primary_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon_opt: Option<&'static Icon>,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label_text = label.into();

    let mut btn = row()
        .key(key)
        .h(34.0)
        .px(14.0)
        .gap(6.0)
        .center()
        .continuous_corners()
        .radius(10.0)
        .fill(t.accent)
        .linear_gradient(135_f32.to_radians(), [(0.0, t.accent), (1.0, t.accent_end)])
        .border(1.0, Color::WHITE.alpha(if t.dark { 0.14 } else { 0.18 }))
        .shadow(2.0, 8.0, t.accent.alpha(if t.dark { 0.34 } else { 0.24 }))
        .hover_brightness(1.06)
        .press_brightness(0.94)
        .press_scale(0.97)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label_text.clone())
        .on_press(TxHandler::new::<AppState>(on_press));

    if let Some(ic) = icon_opt {
        btn = btn.child(icon(ic, 14.0).color(Color::WHITE).a11y_hidden());
    }

    btn.child(
        text(label_text)
            .font(font_label())
            .color(Color::WHITE)
            .text_shadow(0.0, 1.0, 2.0, Color::BLACK.alpha(0.18)),
    )
}

/// Tactile neutral secondary action button.
pub fn secondary_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon_opt: Option<&'static Icon>,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label_text = label.into();

    let mut btn = row()
        .key(key)
        .h(34.0)
        .px(14.0)
        .gap(6.0)
        .center()
        .continuous_corners()
        .radius(10.0)
        .fill(t.surface)
        .border(1.0, t.border)
        .shadow(1.0, 2.0, t.shadow_card)
        .hover_fill(t.surface_hover)
        .hover_border(t.border_strong)
        .press_fill(t.surface_muted)
        .press_scale(0.97)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label_text.clone())
        .on_press(TxHandler::new::<AppState>(on_press));

    if let Some(ic) = icon_opt {
        btn = btn.child(icon(ic, 14.0).color(t.text_secondary).a11y_hidden());
    }

    btn.child(text(label_text).font(font_label()).color(t.text))
}

/// High-contrast destructive action button using calibrated danger tokens.
pub fn danger_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon_opt: Option<&'static Icon>,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label_text = label.into();

    let mut btn = row()
        .key(key)
        .h(34.0)
        .px(14.0)
        .gap(6.0)
        .center()
        .continuous_corners()
        .radius(10.0)
        .fill(t.danger_soft)
        .border(1.0, t.danger_border)
        .hover_fill(t.danger.alpha(if t.dark { 0.22 } else { 0.16 }))
        .hover_border(t.danger.alpha(0.55))
        .press_fill(t.danger.alpha(if t.dark { 0.28 } else { 0.22 }))
        .press_scale(0.97)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.danger)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label_text.clone())
        .on_press(TxHandler::new::<AppState>(on_press));

    if let Some(ic) = icon_opt {
        btn = btn.child(icon(ic, 14.0).color(t.danger).a11y_hidden());
    }

    btn.child(text(label_text).font(font_label()).color(t.danger))
}

/// Compact 30×30 square-rounded icon button with active accent highlight,
/// hover tint, tactile press scale, focus ring, tooltip, and accessible label.
pub fn icon_btn(
    key: impl Into<String>,
    ic: &'static Icon,
    label: impl Into<String>,
    active: bool,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label_text = label.into();

    let (bg, border, hover_bg, hover_border, fg) = if active {
        (
            t.accent_soft,
            t.accent_border,
            t.accent.alpha(if t.dark { 0.22 } else { 0.16 }),
            t.accent.alpha(0.50),
            t.accent,
        )
    } else {
        (
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            t.surface_hover,
            t.border,
            t.text_secondary,
        )
    };

    let mut btn = row()
        .key(key)
        .size(30.0, 30.0)
        .center()
        .continuous_corners()
        .radius(8.0)
        .fill(bg)
        .border(1.0, border)
        .hover_fill(hover_bg)
        .hover_border(hover_border)
        .press_scale(0.94)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label_text.clone())
        .help(label_text)
        .on_press(TxHandler::new::<AppState>(on_press))
        .child(icon(ic, 15.0).color(fg).a11y_hidden());

    if active {
        btn = btn.checked(true);
    }

    btn
}

/// Tactile filter / option pill button with crisp selected accent state.
pub fn chip_button(
    key: impl Into<String>,
    label: impl Into<String>,
    selected: bool,
    t: &UiTheme,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let key = key.into();
    let label_text = label.into();

    let (bg, border, hover_bg, hover_border, fg) = if selected {
        (
            t.accent_soft,
            t.accent_border,
            t.accent.alpha(if t.dark { 0.22 } else { 0.16 }),
            t.accent.alpha(0.50),
            t.today_ink,
        )
    } else {
        (
            t.surface,
            t.border,
            t.surface_hover,
            t.border_strong,
            t.text_secondary,
        )
    };

    row()
        .key(key)
        .h(28.0)
        .px(12.0)
        .center()
        .continuous_corners()
        .radius(999.0)
        .fill(bg)
        .border(1.0, border)
        .hover_fill(hover_bg)
        .hover_border(hover_border)
        .press_scale(0.96)
        .hover_alone()
        .focusable(true)
        .focus_ring(2.0, 2.0, t.accent)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label_text.clone())
        .checked(selected)
        .on_press(TxHandler::new::<AppState>(on_press))
        .child(text(label_text).font(font_label()).color(fg))
}

/// Compact semantic pill badge (`Urgent`, `Today`, `Past`, etc.).
pub fn status_badge(
    key: impl Into<String>,
    label: impl Into<String>,
    bg: Color,
    border: Color,
    fg: Color,
) -> El {
    row()
        .key(key.into())
        .h(22.0)
        .px(8.0)
        .center()
        .continuous_corners()
        .radius(999.0)
        .fill(bg)
        .border(1.0, border)
        .child(text(label.into()).font(font_micro()).color(fg))
}

/// Floating elevated toast pill with message, optional `"Undo"` action, and
/// dismiss button. Uses inverted high-contrast tones legible in Light and Dark.
pub fn toast_bar(toast: &ToastState, t: &UiTheme) -> El {
    // `toast_bg` is inverted relative to the active theme (dark pill in Light
    // mode, light pill in Dark mode), so derive contrast-safe accents for it.
    let undo_fg = if t.dark {
        Color::srgb(0xC83705)
    } else {
        Color::srgb(0xFF9461)
    };
    let undo_bg = if t.dark {
        Color::BLACK.alpha(0.06)
    } else {
        Color::WHITE.alpha(0.10)
    };
    let undo_hover_bg = if t.dark {
        Color::BLACK.alpha(0.11)
    } else {
        Color::WHITE.alpha(0.16)
    };
    let dismiss_hover_bg = if t.dark {
        Color::BLACK.alpha(0.08)
    } else {
        Color::WHITE.alpha(0.12)
    };
    let pill_border = if toast.is_error {
        t.danger.alpha(0.60)
    } else {
        t.toast_text.alpha(0.12)
    };

    let mut bar = row()
        .key("toast-bar")
        .min_h(42.0)
        .max_w(460.0)
        .pl(14.0)
        .pr(8.0)
        .py(6.0)
        .gap(10.0)
        .center_y()
        .continuous_corners()
        .radius(12.0)
        .fill(t.toast_bg)
        .border(1.0, pill_border)
        .shadow(8.0, 24.0, t.shadow_modal)
        .role(if toast.is_error { "alert" } else { "status" })
        .live_region(if toast.is_error {
            LiveRegion::Assertive
        } else {
            LiveRegion::Polite
        });

    if toast.is_error {
        let dot_color = if t.dark {
            Color::srgb(0xDC2626)
        } else {
            Color::srgb(0xF87171)
        };
        bar = bar.child(
            el().size(7.0, 7.0)
                .radius(999.0)
                .fill(dot_color)
                .a11y_hidden(),
        );
    }

    bar = bar.child(
        text(toast.message.clone())
            .font(font_body_medium())
            .color(t.toast_text)
            .shrink()
            .truncate()
            .help_when_truncated(toast.message.clone()),
    );

    if toast.can_undo {
        bar = bar.child(
            row()
                .key("toast-undo-btn")
                .h(26.0)
                .px(9.0)
                .gap(4.0)
                .center()
                .continuous_corners()
                .radius(7.0)
                .fill(undo_bg)
                .hover_fill(undo_hover_bg)
                .press_scale(0.95)
                .hover_alone()
                .focusable(true)
                .focus_ring(2.0, 2.0, undo_fg)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .role("button")
                .label("Undo delete")
                .on_press(|s: &mut AppState, tx: &mut Tx| s.undo_last_delete(tx))
                .child(icon(&icons::UNDO, 12.5).color(undo_fg).a11y_hidden())
                .child(text("Undo").font(font_label()).color(undo_fg)),
        );
    }

    bar.child(
        row()
            .key("toast-dismiss-btn")
            .size(26.0, 26.0)
            .center()
            .continuous_corners()
            .radius(7.0)
            .fill(Color::TRANSPARENT)
            .hover_fill(dismiss_hover_bg)
            .press_scale(0.94)
            .hover_alone()
            .focusable(true)
            .focus_ring(2.0, 2.0, t.accent)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Dismiss notification")
            .help("Dismiss")
            .on_press(|s: &mut AppState, tx: &mut Tx| s.dismiss_toast(tx))
            .child(
                icon(&icons::CLOSE, 13.0)
                    .color(t.toast_text.alpha(0.75))
                    .a11y_hidden(),
            ),
    )
}

use repose_core::prelude::{Color, Modifier, View};
use repose_core::{AlignItems, Dp, JustifyContent};
use repose_ui::{Box as RBox, Column, Row, Spacer, ViewExt as _, ZStack};

use super::palette::*;
use super::{SharedUi, Sink, UiAction};

pub fn compose(ui: &SharedUi, s: f32, vp: [f32; 2], sink: &Sink) -> View {
    if !matches!(ui.phase, crate::sim::state::Phase::Playing) {
        return Spacer();
    }
    let cluster_w = 3.0 * ICON_BUTTON + 2.0 * 12.0 + 24.0;
    let _ = cluster_w;
    let chips = Row(
        rect(vp, s, [0.0, 0.0, 1.0, 0.0], [20.0, 10.0, -cluster_w, 0.0])
            .gap(Dp(10.0 * s))
            .align_items(AlignItems::START),
    )
    .child((
        chip_view("SCORE", &ui.score.to_string(), GOLD, s),
        chip_view(
            "ROOM",
            &format!("{}/{}", ui.room, crate::sim::state::ROOMS),
            GRAVITY,
            s,
        ),
        chip_view(
            "TIME",
            &format!("{:02}", ui.time_left.ceil().max(0.0) as i32),
            CREAM,
            s,
        ),
        chip_view("LEFT", &ui.enemies_left.to_string(), CREAM, s),
        chip_view("HP", &hp_text(ui.hp), hp_color(ui.hp), s),
        chip_view(
            "PULL",
            &format!("{} {}", ui.gravity.glyph(), ui.gravity.label()),
            if ui.flip_ready { GRAVITY } else { SKY_DARK },
            s,
        ),
    ));
    let flip_pad = Row(
        rect(vp, s, [0.0, 1.0, 1.0, 1.0], [20.0, -104.0, -20.0, -16.0])
            .gap(Dp(12.0 * s))
            .justify_content(JustifyContent::CENTER)
            .align_items(AlignItems::CENTER),
    )
    .child((
        flip_button(
            "rotate_left",
            "FLIP CCW",
            s,
            UiAction::FlipCcw,
            sink,
            !ui.flip_ready,
        ),
        fire_button("shoot", "FIRE", s, sink),
        flip_button(
            "rotate_right",
            "FLIP CW",
            s,
            UiAction::FlipCw,
            sink,
            !ui.flip_ready,
        ),
    ));
    let cluster = Row(rect(
        vp,
        s,
        [1.0, 0.0, 1.0, 0.0],
        [-(3.0 * ICON_BUTTON + 2.0 * 12.0), 10.0, -12.0, 0.0],
    )
    .gap(Dp(12.0 * s))
    .align_items(AlignItems::START))
    .child((
        icon_button("pause", s, UiAction::Pause, sink, ui.paused),
        icon_button(
            if ui.muted { "volume_off" } else { "volume_up" },
            s,
            UiAction::Mute,
            sink,
            false,
        ),
        icon_button("menu", s, UiAction::Menu, sink, false),
    ));
    ZStack(Modifier::new().fill_max_size()).child(vec![chips, cluster, flip_pad])
}

fn lock_push(sink: &Sink, action: UiAction) {
    sink.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(action);
}

fn flip_button(
    glyph: &str,
    caption: &str,
    s: f32,
    action: UiAction,
    sink: &Sink,
    disabled: bool,
) -> View {
    let mut m = chunky(GRAVITY, 20.0, 9.0, s);
    if disabled {
        m = m.disabled();
    } else {
        m = m.on_click({
            let sink = sink.clone();
            move || lock_push(&sink, action)
        });
    }
    RBox(m).child(
        Column(
            Modifier::new()
                .gap(Dp(2.0 * s))
                .align_items(AlignItems::CENTER),
        )
        .child((
            icon(glyph, 30.0, s),
            label(Modifier::new(), caption, 15.0, CREAM, s),
        )),
    )
}

fn fire_button(glyph: &str, caption: &str, s: f32, sink: &Sink) -> View {
    let m = chunky(GOLD, 20.0, 9.0, s).on_click({
        let sink = sink.clone();
        move || lock_push(&sink, UiAction::Fire)
    });
    RBox(m).child(
        Column(
            Modifier::new()
                .gap(Dp(2.0 * s))
                .align_items(AlignItems::CENTER),
        )
        .child((
            icon(glyph, 30.0, s),
            label(Modifier::new(), caption, 15.0, INK, s),
        )),
    )
}

fn hp_text(hp: i32) -> String {
    let filled = hp.clamp(0, crate::sim::state::MAX_HP);
    format!("{}/{}", filled, crate::sim::state::MAX_HP)
}

fn hp_color(hp: i32) -> Color {
    if hp <= 1 { HP_LOW } else { HP_FULL }
}

fn chip_view(label_text: &str, value: &str, bg: Color, s: f32) -> View {
    RBox(chip(bg, s)).child(
        Row(Modifier::new()
            .gap(Dp(7.0 * s))
            .align_items(AlignItems::CENTER))
        .child((
            label(Modifier::new(), label_text, 15.0, CREAM, s),
            label(Modifier::new(), value, 27.0, CREAM, s),
        )),
    )
}

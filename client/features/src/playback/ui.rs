//! 类 B 站播放器 UI 面板，连接 `GatewayHandle` 与纯播控状态机。

#[cfg(test)]
mod tests;

use std::rc::Rc;

use client_shared::format::format_duration;
use client_shared::tokens::{MOTION_PLAYER_BAR_MS, is_desktop_layout};
use client_shared::ui::badge::{BadgeTone, pill_badge};
use client_shared::ui::button::{ButtonVariant, icon_action_button};
use client_shared::ui::icon::{IconKind, icon_tinted};
use client_shared::ui::state_panel::error_state;
use client_shared::ui::surface::{card_container, divider, progress_bar};
use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_playback::commands::SaveWatchProgressCommand;
use contracts_playback::queries::ResolvePlaybackQuery;
use contracts_playback::types::WatchProgress;
use gateway_port::GatewayHandle;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::playback::fsm::{
    DesktopKey, PlaybackAction, PlaybackEvent, PlaybackMachine, PlaybackState, SEEK_STEP_SECONDS,
};

/// 播放面板入参目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackTarget {
    /// 视频标识。
    pub video_id: VideoId,
    /// 分集集号。
    pub ep: EpisodeNumber,
    /// 分集时长（秒）。
    pub duration_seconds: u32,
    /// 起播位置（秒）。
    pub start_position_seconds: u32,
}

/// 观看进度持久化回调类型。
pub type ProgressSavedCallback = Rc<dyn Fn(&WatchProgress)>;

/// 类 B 站播放器控制面板。
pub fn playback_panel(
    gateway: GatewayHandle,
    target: impl Fn() -> Option<PlaybackTarget> + Copy + 'static,
    title: impl IntoReactive<SharedString>,
    reload_nonce: impl Fn() -> u64 + Copy + 'static,
    prefer_hevc: bool,
    on_progress_saved: ProgressSavedCallback,
) -> impl IntoElement {
    let machine = signal(PlaybackMachine::new(prefer_hevc));
    let clock_ms = signal(1_797_000_010_000_u64);
    let last_target = stored(None::<(PlaybackTarget, u64)>);
    let gateway_stored = stored(gateway);
    let callback_stored = stored(on_progress_saved);

    let dispatch = move |event: PlaybackEvent| {
        run_playback_event(gateway_stored, machine, clock_ms, callback_stored, event);
    };

    effect(move || {
        let current = target();
        let nonce = reload_nonce();
        if let Some(t) = current {
            let changed = last_target.with(|prev| *prev != Some((t, nonce)));
            if changed {
                let _prev = last_target.replace(Some((t, nonce)));
                machine.update(|m| m.prefer_hevc = prefer_hevc);
                dispatch(PlaybackEvent::SelectEpisode {
                    video_id: t.video_id,
                    ep: t.ep,
                    duration_seconds: t.duration_seconds,
                    start_position_seconds: t.start_position_seconds,
                });
            }
        }
    });

    bind_desktop_shortcuts(dispatch);

    card_container()
        .w_full()
        .gap_3()
        .child(player_header(title, machine))
        .child(player_stage(machine, dispatch))
        .child(player_progress_row(machine))
        .child(divider())
        .child(player_controls_bar(machine, dispatch))
}

fn bind_desktop_shortcuts(dispatch: impl Fn(PlaybackEvent) + Copy + 'static) {
    on_key("space", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Space));
    });
    on_key("left", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Left));
    });
    on_key("right", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Right));
    });
    on_key("up", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Up));
    });
    on_key("down", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Down));
    });
    on_key("f", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::F));
    });
    on_key("m", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::M));
    });
    on_key("escape", move |_| {
        dispatch(PlaybackEvent::KeyInput(DesktopKey::Escape));
    });
}

fn run_playback_event(
    gateway: Stored<GatewayHandle>,
    machine: Signal<PlaybackMachine>,
    clock_ms: Signal<u64>,
    on_saved: Stored<ProgressSavedCallback>,
    event: PlaybackEvent,
) {
    let mut actions = Vec::new();
    machine.update(|m| {
        actions = m.transition(event);
    });
    execute_actions(gateway, machine, clock_ms, on_saved, actions);
}

fn execute_actions(
    gateway: Stored<GatewayHandle>,
    machine: Signal<PlaybackMachine>,
    clock_ms: Signal<u64>,
    on_saved: Stored<ProgressSavedCallback>,
    actions: Vec<PlaybackAction>,
) {
    for action in actions {
        match action {
            PlaybackAction::ResolveManifest { seq, video_id, ep } => {
                let gw = gateway.with(|g| g.clone());
                match gw.send(ResolvePlaybackQuery { video_id, ep }) {
                    Ok(manifest) => {
                        run_playback_event(
                            gateway,
                            machine,
                            clock_ms,
                            on_saved,
                            PlaybackEvent::ManifestResolved { seq, manifest },
                        );
                    }
                    Err(problem) => {
                        run_playback_event(
                            gateway,
                            machine,
                            clock_ms,
                            on_saved,
                            PlaybackEvent::ManifestFailed { seq, problem },
                        );
                    }
                }
            }
            PlaybackAction::LoadStream { .. } => {
                let state = machine.with_untracked(|m| m.state);
                if state == PlaybackState::Buffering {
                    run_playback_event(
                        gateway,
                        machine,
                        clock_ms,
                        on_saved,
                        PlaybackEvent::FirstFrameReady,
                    );
                }
            }
            PlaybackAction::SeekStream { .. } => {}
            PlaybackAction::SaveProgress {
                video_id,
                ep,
                position_seconds,
                duration_seconds,
            } => {
                let updated_at_ms = clock_ms.with_untracked(|ts| *ts);
                clock_ms.set(updated_at_ms.saturating_add(1_000));
                let gw = gateway.with(|g| g.clone());
                if let Ok(saved) = gw.send(SaveWatchProgressCommand {
                    video_id,
                    ep,
                    position_seconds,
                    duration_seconds,
                    updated_at_ms,
                }) {
                    on_saved.with(|cb| cb(&saved));
                }
            }
        }
    }
}

fn player_header(
    title: impl IntoReactive<SharedString>,
    machine: Signal<PlaybackMachine>,
) -> impl IntoElement {
    view()
        .w_full()
        .gap_2()
        .child(
            text(title)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .number_of_lines(1)
                .text_color(move || theme().card_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        machine.with(|m| {
                            m.ep.map_or_else(String::new, |ep| format!("第 {} 集", ep.0))
                        })
                    })
                    .text_xs()
                    .tabular_nums()
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(pill_badge(
                            move || SharedString::from(machine.with(PlaybackMachine::codec_label)),
                            BadgeTone::Primary,
                        ))
                        .child(pill_badge(
                            move || SharedString::from(machine.with(|m| m.state.label())),
                            BadgeTone::Accent,
                        ))
                        .child(when(
                            move || machine.with(|m| m.fullscreen),
                            || pill_badge("全屏", BadgeTone::Muted),
                        )),
                ),
        )
}

fn player_stage(
    machine: Signal<PlaybackMachine>,
    dispatch: impl Fn(PlaybackEvent) + Copy + 'static,
) -> impl IntoElement {
    let min_h = move || {
        if machine.with(|m| m.fullscreen) {
            px(340.0)
        } else if is_desktop_layout() {
            px(240.0)
        } else {
            px(196.0)
        }
    };

    view()
        .w_full()
        .min_h(min_h)
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .p_4()
        .justify_center()
        .items_center()
        .gap_2()
        .child(
            when(
                move || machine.with(|m| m.state == PlaybackState::Failed),
                move || {
                    let problem = machine.with(|m| m.error.clone()).unwrap_or_else(|| {
                        contracts_core::ProblemDetails::network("播放流加载失败")
                    });
                    error_state(&problem, move || dispatch(PlaybackEvent::Retry))
                },
            )
            .otherwise(move || {
                view()
                    .items_center()
                    .gap_2()
                    .child(icon_tinted(IconKind::Film, 36.0, move || {
                        theme().muted_foreground
                    }))
                    .child(
                        text(move || {
                            machine.with(|m| match &m.active_stream {
                                Some(stream) => format!("流地址: {}", stream.url),
                                None => "等待选集解析播放流…".to_owned(),
                            })
                        })
                        .text_xs()
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        text(move || {
                            machine.with(|m| {
                                let vol = if m.muted {
                                    "静音".to_owned()
                                } else {
                                    format!("音量 {}%", (m.volume * 100.0).round() as u32)
                                };
                                format!("倍速 {} · {vol}", m.speed.label())
                            })
                        })
                        .text_xs()
                        .tabular_nums()
                        .text_color(move || theme().muted_foreground),
                    )
            }),
        )
}

fn player_progress_row(machine: Signal<PlaybackMachine>) -> impl IntoElement {
    let percent = move || {
        machine.with(|m| {
            if m.duration_seconds == 0 {
                0.0
            } else {
                (m.position_seconds as f32 / m.duration_seconds as f32) * 100.0
            }
        })
    };
    let time_text = move || {
        machine.with(|m| {
            format!(
                "{} / {}",
                format_duration(m.position_seconds),
                format_duration(m.duration_seconds)
            )
        })
    };

    view()
        .w_full()
        .gap_1p5()
        .child(progress_bar(percent, "播放进度"))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(time_text)
                        .text_xs()
                        .tabular_nums()
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || SharedString::from(machine.with(|m| m.speed.label())))
                        .text_xs()
                        .tabular_nums()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            text(move || {
                if is_desktop_layout() {
                    "快捷键: 空格 播放/暂停 · ←/→ 快退快进 · F 全屏 · M 静音"
                } else {
                    "手势: 横滑调进度 · 左滑调亮度 · 右滑调音量 · 长按 2x"
                }
            })
            .text_xs()
            .text_color(move || theme().muted_foreground),
        )
}

fn player_controls_bar(
    machine: Signal<PlaybackMachine>,
    dispatch: impl Fn(PlaybackEvent) + Copy + 'static,
) -> impl IntoElement {
    let bar = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(icon_action_button(
            move || {
                if machine.with(|m| m.state == PlaybackState::Playing) {
                    "暂停"
                } else {
                    "播放"
                }
            },
            IconKind::Play,
            "播放或暂停",
            ButtonVariant::Primary,
            move || dispatch(PlaybackEvent::TogglePlayPause),
        ))
        .child(icon_action_button(
            format!("-{SEEK_STEP_SECONDS}s"),
            IconKind::Rewind,
            "快退 5 秒",
            ButtonVariant::Secondary,
            move || {
                dispatch(PlaybackEvent::SeekBy {
                    delta_seconds: -(SEEK_STEP_SECONDS as i32),
                });
            },
        ))
        .child(icon_action_button(
            format!("+{SEEK_STEP_SECONDS}s"),
            IconKind::Forward,
            "快进 5 秒",
            ButtonVariant::Secondary,
            move || {
                dispatch(PlaybackEvent::SeekBy {
                    delta_seconds: SEEK_STEP_SECONDS as i32,
                });
            },
        ))
        .child(icon_action_button(
            move || SharedString::from(format!("倍速 {}", machine.with(|m| m.speed.label()))),
            IconKind::Forward,
            "切换播放倍速",
            ButtonVariant::Ghost,
            move || dispatch(PlaybackEvent::CycleSpeed),
        ))
        .child(icon_action_button(
            move || {
                if machine.with(|m| m.muted) {
                    "取消静音"
                } else {
                    "静音"
                }
            },
            IconKind::VolumeOff,
            "切换静音",
            ButtonVariant::Ghost,
            move || dispatch(PlaybackEvent::ToggleMute),
        ))
        .child(icon_action_button(
            "换源",
            IconKind::Refresh,
            "刷新播放源",
            ButtonVariant::Ghost,
            move || dispatch(PlaybackEvent::RequestSourceRefresh),
        ))
        .child(icon_action_button(
            move || {
                if machine.with(|m| m.fullscreen) {
                    "退出全屏"
                } else {
                    "全屏"
                }
            },
            IconKind::Fullscreen,
            "切换全屏",
            ButtonVariant::Ghost,
            move || dispatch(PlaybackEvent::ToggleFullscreen),
        ));

    if reduce_motion() {
        bar
    } else {
        bar.transition_opacity()
            .duration(MOTION_PLAYER_BAR_MS as f32)
    }
}

//! Bilibili-style native video player view with desktop keyboard shortcuts, mobile gestures, and Liquid Glass HUD.

use std::rc::Rc;
use std::time::Duration;

use hg_client_shared::ui::controls::{
    ButtonVariant, ControlSize, glass_button, glass_icon_button, glass_slider,
};
use hg_client_shared::ui::icons::IconName;
use hg_client_shared::ui::motion::{BASE_MS, PLAYER_HUD_IDLE_MS};
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge};
use hg_client_shared::ui::tokens::{RADIUS_LG, current_theme, palette};
use hg_contracts_media::ResolvedPlayback;
use nsh_core::desktop::WindowMode;
use nsh_core::element::desktop::current_window;
use nsh_core::prelude::*;

use crate::player_model::PlayerModel;

const SEEK_STEP_SECS: f64 = 5.0;
const VOLUME_STEP: f32 = 0.05;
const VERTICAL_SWIPE_THRESHOLD_PT: f32 = 64.0;

/// Configuration and callbacks for [`bilibili_player_view`].
pub struct PlayerViewProps {
    /// Active resolved playback stream.
    pub playback: ResolvedPlayback,
    /// Drama title shown in the HUD header.
    pub title: String,
    /// Total released episodes for prev/next navigation.
    pub total_episodes: u32,
    /// Resume position in seconds when loading this episode.
    pub initial_position_secs: f64,
    /// Initial volume (`0.0..=1.0`).
    pub initial_volume: f32,
    /// Initial playback speed (`0.5..=3.0`).
    pub initial_rate: f32,
    /// Initial mute state.
    pub initial_muted: bool,
    /// Invoked when the user switches to another episode via HUD, shortcuts, swipe, or auto-next.
    pub on_select_episode: Rc<dyn Fn(u32)>,
    /// Invoked periodically and on seek/end with `(position_secs, duration_secs)`.
    pub on_progress_commit: Rc<dyn Fn(f64, f64)>,
    /// Invoked when the native video element reports a stream error.
    pub on_stream_error: Rc<dyn Fn(String)>,
}

#[derive(Clone)]
struct PlayerRuntime {
    model: Signal<PlayerModel>,
    scrubber_pos: Signal<f64>,
    hud_visible: Signal<bool>,
    hud_gen: Signal<u64>,
    vref: ElementRef,
    current_ep: u32,
    total_episodes: u32,
    on_select_episode: Rc<dyn Fn(u32)>,
    on_progress_commit: Rc<dyn Fn(f64, f64)>,
}

impl PlayerRuntime {
    fn show_hud_and_schedule_hide(&self) {
        self.hud_visible.set(true);
        let next_gen = self.hud_gen.get().saturating_add(1);
        self.hud_gen.set(next_gen);

        let hud_visible = self.hud_visible;
        let hud_gen = self.hud_gen;
        let model = self.model;
        drop(set_timeout(
            Duration::from_millis(PLAYER_HUD_IDLE_MS),
            move || {
                if hud_gen.get() == next_gen && !model.with(|m| m.paused) {
                    hud_visible.set(false);
                }
            },
        ));
    }

    fn toggle_hud(&self) {
        if self.hud_visible.get() {
            self.hud_visible.set(false);
        } else {
            self.show_hud_and_schedule_hide();
        }
    }

    fn seek_relative(&self, delta_secs: f64) {
        let target = self.model.with(|m| {
            let mut next = m.clone();
            next.seek_by(delta_secs)
        });
        self.seek_absolute(target);
    }

    fn seek_absolute(&self, target_secs: f64) {
        let mut clamped = target_secs;
        let mut duration = 0.0;
        self.model.update(|m| {
            clamped = m.seek_to(target_secs);
            duration = m.duration_secs;
        });
        self.scrubber_pos.set(clamped);
        self.vref.seek(clamped);
        (self.on_progress_commit)(clamped, duration);
        self.show_hud_and_schedule_hide();
    }

    fn toggle_fullscreen(&self) {
        let mut is_full = false;
        self.model.update(|m| {
            is_full = m.toggle_fullscreen();
        });
        if is_desktop() {
            let mode = if is_full {
                WindowMode::FullScreen
            } else {
                WindowMode::Normal
            };
            current_window().set_mode(mode);
        }
        self.show_hud_and_schedule_hide();
    }

    fn select_prev_episode(&self) {
        if self.current_ep > 1 {
            (self.on_select_episode)(self.current_ep.saturating_sub(1));
        }
    }

    fn select_next_episode(&self) {
        if self.current_ep < self.total_episodes {
            (self.on_select_episode)(self.current_ep.saturating_add(1));
        }
    }
}

/// Renders the Bilibili-style native video player with keyboard shortcuts, mobile gestures, and auto-hiding HUD.
pub fn bilibili_player_view(props: PlayerViewProps) -> impl IntoElement {
    let initial_model = PlayerModel::new(
        props.initial_volume,
        props.initial_rate,
        props.initial_muted,
    );
    let runtime = PlayerRuntime {
        model: signal(initial_model),
        scrubber_pos: signal(props.initial_position_secs.max(0.0)),
        hud_visible: signal(true),
        hud_gen: signal(0),
        vref: element_ref(),
        current_ep: props.playback.ep_num,
        total_episodes: props.total_episodes,
        on_select_episode: props.on_select_episode,
        on_progress_commit: props.on_progress_commit,
    };

    register_desktop_shortcuts(&runtime);
    runtime.show_hud_and_schedule_hide();

    let video_el = build_video_element(
        &props.playback,
        props.initial_position_secs,
        &runtime,
        props.on_stream_error,
    );
    let top_hud = build_hud_top_bar(
        props.title,
        props.playback.ep_num,
        props.total_episodes,
        &runtime,
    );
    let bottom_hud = build_hud_bottom_bar(&runtime);

    let tap_rt = runtime.clone();
    let move_rt = runtime.clone();
    let boost_start_rt = runtime.clone();
    let boost_end_rt = runtime.clone();
    let pan_rt = runtime.clone();

    view()
        .w_full()
        .aspect_ratio(16.0 / 9.0)
        .rounded(px(RADIUS_LG))
        .overflow_hidden()
        .relative()
        .bg(move || palette().scrim_bottom)
        .on_press(move || tap_rt.toggle_hud())
        .on_mouse_move(move |_: &MouseEvent| move_rt.show_hud_and_schedule_hide())
        .on_long_press(move || {
            boost_start_rt.model.update(|m| {
                m.start_long_press_boost();
            });
            boost_start_rt.show_hud_and_schedule_hide();
        })
        .on_press_up(move || {
            if boost_end_rt.model.with(PlayerModel::is_boosting) {
                boost_end_rt.model.update(|m| {
                    m.end_long_press_boost();
                });
            }
        })
        .on_pan_end(move |ev: &PanEvent| {
            let dy: f32 = ev.translation.y.into();
            if let Some(target_ep) = PlayerModel::vertical_swipe_episode(
                dy,
                VERTICAL_SWIPE_THRESHOLD_PT,
                pan_rt.current_ep,
                pan_rt.total_episodes,
            ) {
                (pan_rt.on_select_episode)(target_ep);
            }
        })
        .child(video_el)
        .child(top_hud)
        .child(bottom_hud)
}

fn build_video_element(
    playback: &ResolvedPlayback,
    initial_position_secs: f64,
    rt: &PlayerRuntime,
    on_stream_error: Rc<dyn Fn(String)>,
) -> impl IntoElement {
    let model = rt.model;
    let scrubber_pos = rt.scrubber_pos;
    let load_vref = rt.vref;
    let load_model = rt.model;
    let progress_rt = rt.clone();
    let end_rt = rt.clone();
    let buffer_model = rt.model;

    video(playback.proxy_url.clone())
        .poster(playback.poster_url.clone())
        .paused(move || model.with(|m| m.paused))
        .muted(move || model.with(|m| m.muted))
        .volume(move || model.with(|m| m.volume))
        .rate(move || model.with(|m| m.rate))
        .controls(false)
        .element_ref(&rt.vref)
        .size_full()
        .on_load(move |info: &VideoInfo| {
            let duration = f64::from(info.duration);
            load_model.update(|m| {
                m.duration_secs = duration;
                if initial_position_secs > 1.0 && initial_position_secs < duration {
                    m.position_secs = initial_position_secs;
                }
            });
            if initial_position_secs > 1.0 && initial_position_secs < duration {
                load_vref.seek(initial_position_secs);
                scrubber_pos.set(initial_position_secs);
            }
        })
        .on_progress(move |ev: &VideoProgress| {
            let pos = f64::from(ev.current_time);
            let dur = f64::from(ev.duration);
            progress_rt.model.update(|m| {
                m.position_secs = pos;
                if dur > 0.0 {
                    m.duration_secs = dur;
                }
            });
            progress_rt.scrubber_pos.set(pos);
            (progress_rt.on_progress_commit)(pos, dur);
        })
        .on_buffer(move |buffering: &bool| {
            buffer_model.update(|m| {
                m.buffering = *buffering;
            });
        })
        .on_end(move || {
            let dur = end_rt.model.with(|m| m.duration_secs);
            (end_rt.on_progress_commit)(dur, dur);
            end_rt.select_next_episode();
        })
        .on_error(move |msg: &str| {
            on_stream_error(msg.to_owned());
        })
}

fn register_desktop_shortcuts(rt: &PlayerRuntime) {
    if !is_desktop() {
        return;
    }

    let r = rt.clone();
    on_key("space", move |_| {
        r.model.update(|m| {
            m.toggle_pause();
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("c", move |_| {
        r.model.update(|m| {
            m.speed_up();
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("x", move |_| {
        r.model.update(|m| {
            m.speed_down();
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("z", move |_| {
        r.model.update(|m| {
            m.reset_speed();
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("arrowleft", move |_| r.seek_relative(-SEEK_STEP_SECS));

    let r = rt.clone();
    on_key("arrowright", move |_| r.seek_relative(SEEK_STEP_SECS));

    let r = rt.clone();
    on_key("arrowup", move |_| {
        r.model.update(|m| {
            m.adjust_volume(VOLUME_STEP);
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("arrowdown", move |_| {
        r.model.update(|m| {
            m.adjust_volume(-VOLUME_STEP);
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("m", move |_| {
        r.model.update(|m| {
            m.toggle_mute();
        });
        r.show_hud_and_schedule_hide();
    });

    let r = rt.clone();
    on_key("f", move |_| r.toggle_fullscreen());

    let r = rt.clone();
    on_key("[", move |_| r.select_prev_episode());

    let r = rt.clone();
    on_key("]", move |_| r.select_next_episode());
}

fn build_hud_top_bar(
    title: String,
    ep_num: u32,
    total_episodes: u32,
    rt: &PlayerRuntime,
) -> impl IntoElement {
    let hud_visible = rt.hud_visible;
    let model = rt.model;
    let ep_badge = format!("第 {ep_num:02} / {total_episodes:02} 集");

    view()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .px_4()
        .py_3()
        .flex_row()
        .items_center()
        .justify_between()
        .bg(move || palette().scrim_bottom)
        .transition_opacity()
        .duration(BASE_MS)
        .opacity(move || if hud_visible.get() { 1.0_f32 } else { 0.0_f32 })
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight(600))
                        .text_color(move || palette().on_scrim),
                )
                .child(glass_badge(ep_badge, BadgeTone::PosterScrim)),
        )
        .child(
            text(move || {
                model.with(|m| {
                    if m.is_boosting() {
                        "2.0x 倍速中".to_owned()
                    } else if m.buffering {
                        "缓冲中…".to_owned()
                    } else {
                        String::new()
                    }
                })
            })
            .text_xs()
            .font_family("monospace")
            .font_weight(FontWeight(600))
            .text_color(move || palette().on_scrim),
        )
}

fn build_hud_bottom_bar(rt: &PlayerRuntime) -> impl IntoElement {
    let hud_visible = rt.hud_visible;
    let model = rt.model;
    let seek_rt = rt.clone();
    let max_duration = move || model.with(|m| m.duration_secs.max(1.0));

    let slider_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_3()
        .child(glass_slider(
            "播放进度",
            rt.scrubber_pos,
            0.0,
            max_duration(),
            1.0,
            move |pos| seek_rt.seek_absolute(pos),
        ))
        .child(
            text(move || {
                model.with(|m| {
                    format!(
                        "{} / {}",
                        PlayerModel::format_timecode(m.position_secs),
                        PlayerModel::format_timecode(m.duration_secs)
                    )
                })
            })
            .text_xs()
            .font_family("monospace")
            .text_color(move || palette().on_scrim),
        );

    view()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .px_4()
        .py_3()
        .gap_2()
        .bg(move || palette().glass_surface)
        .border_t_1()
        .border_color(move || palette().glass_border)
        .transition_opacity()
        .duration(BASE_MS)
        .opacity(move || if hud_visible.get() { 1.0_f32 } else { 0.0_f32 })
        .child(slider_row)
        .child(build_hud_controls_row(rt))
}

fn build_hud_controls_row(rt: &PlayerRuntime) -> impl IntoElement {
    let play_rt = rt.clone();
    let prev_rt = rt.clone();
    let next_rt = rt.clone();
    let speed_rt = rt.clone();
    let mute_rt = rt.clone();
    let fs_rt = rt.clone();
    let model = rt.model;

    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(glass_icon_button(
                    IconName::SkipPrev,
                    "上一集",
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    move || prev_rt.select_prev_episode(),
                ))
                .child(glass_icon_button(
                    IconName::Play,
                    "播放或暂停",
                    ButtonVariant::Primary,
                    ControlSize::Sm,
                    move || {
                        play_rt.model.update(|m| {
                            m.toggle_pause();
                        });
                        play_rt.show_hud_and_schedule_hide();
                    },
                ))
                .child(glass_icon_button(
                    IconName::SkipNext,
                    "下一集",
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    move || next_rt.select_next_episode(),
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || model.with(|m| format!("{:.2}x", m.rate)))
                        .text_xs()
                        .font_family("monospace")
                        .font_weight(FontWeight(600))
                        .text_color(move || current_theme().foreground),
                )
                .child(glass_button(
                    "倍速",
                    ButtonVariant::Secondary,
                    ControlSize::Sm,
                    move || {
                        speed_rt.model.update(|m| {
                            m.cycle_speed();
                        });
                        speed_rt.show_hud_and_schedule_hide();
                    },
                ))
                .child(glass_icon_button(
                    IconName::Volume,
                    "静音切换",
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    move || {
                        mute_rt.model.update(|m| {
                            m.toggle_mute();
                        });
                        mute_rt.show_hud_and_schedule_hide();
                    },
                ))
                .child(glass_icon_button(
                    IconName::Fullscreen,
                    "全屏切换",
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    move || fs_rt.toggle_fullscreen(),
                )),
        )
}

//! 纯函数式核心播控有限状态机与移动端手势消歧辅助器。

#[cfg(test)]
mod tests;

use client_shared::tokens::GESTURE_SLOP_PX;
use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_core::ProblemDetails;
use contracts_playback::types::{PlaybackManifest, StreamCodec, StreamSource};

/// 签名 URL 临近过期静默换源提前量（毫秒，60 秒）。
pub const SOURCE_REFRESH_LEAD_MS: u64 = 60_000;
/// 签名 URL 最长连续使用窗口（毫秒，3600 秒）。
pub const SOURCE_MAX_AGE_MS: u64 = 3_600_000;
/// 桌面端方向键单次快进/快退步长（秒）。
pub const SEEK_STEP_SECONDS: u32 = 5;
/// 方向滞回系数：横向位移需明显大于纵向才锁定进度条。
const HORIZONTAL_HYSTERESIS: f32 = 1.2;

/// 播控有限状态机全部合法状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    /// 空闲态：尚未选定可播放视频。
    Idle,
    /// 正在通过网关解析播放清单。
    Resolving,
    /// 已拿到播放流，正在缓冲首帧或跳转帧。
    Buffering,
    /// 正在播放。
    Playing,
    /// 已暂停。
    Paused,
    /// 拖拽或手势快进/快退预览中。
    Seeking,
    /// 签名临期静默换源中（保持播放进度锚点）。
    RefreshingSource,
    /// 当前分集播放完毕。
    Ended,
    /// 不可自愈的异常失败态（可触发重试）。
    Failed,
}

impl PlaybackState {
    /// 返回面向用户的中文状态文案。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "待播",
            Self::Resolving => "解析播放源…",
            Self::Buffering => "缓冲中…",
            Self::Playing => "播放中",
            Self::Paused => "已暂停",
            Self::Seeking => "拖动定位中",
            Self::RefreshingSource => "无感换源中…",
            Self::Ended => "播放完毕",
            Self::Failed => "播放异常",
        }
    }
}

/// 播控倍速档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlaybackSpeed {
    /// 0.5 倍速。
    S0_5,
    /// 1.0 原速。
    #[default]
    S1_0,
    /// 1.25 倍速。
    S1_25,
    /// 1.5 倍速。
    S1_5,
    /// 2.0 倍速。
    S2_0,
}

impl PlaybackSpeed {
    /// 循环切换下一倍速档位（0.5x -> 1.0x -> 1.25x -> 1.5x -> 2.0x -> 0.5x）。
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::S0_5 => Self::S1_0,
            Self::S1_0 => Self::S1_25,
            Self::S1_25 => Self::S1_5,
            Self::S1_5 => Self::S2_0,
            Self::S2_0 => Self::S0_5,
        }
    }

    /// 返回倍速展示标签。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::S0_5 => "0.5x",
            Self::S1_0 => "1.0x",
            Self::S1_25 => "1.25x",
            Self::S1_5 => "1.5x",
            Self::S2_0 => "2.0x",
        }
    }

    /// 返回倍速数值因子。
    #[must_use]
    pub const fn factor(self) -> f32 {
        match self {
            Self::S0_5 => 0.5,
            Self::S1_0 => 1.0,
            Self::S1_25 => 1.25,
            Self::S1_5 => 1.5,
            Self::S2_0 => 2.0,
        }
    }
}

/// 桌面端播控快捷键输入映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopKey {
    /// 空格键：播放/暂停。
    Space,
    /// 左方向键：快退 5 秒。
    Left,
    /// 右方向键：快进 5 秒。
    Right,
    /// 上方向键：提高音量。
    Up,
    /// 下方向键：降低音量。
    Down,
    /// F 键：切换全屏。
    F,
    /// M 键：静音切换。
    M,
    /// Esc 键：退出全屏。
    Escape,
}

/// 移动端触摸手势锁定方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GestureLock {
    /// 尚未突破触摸容差，处于待定态。
    #[default]
    Undecided,
    /// 横向滑动：进度条预览定位。
    HorizontalSeek,
    /// 左侧纵向滑动：调节亮度。
    LeftBrightness,
    /// 右侧纵向滑动：调节音量。
    RightVolume,
    /// 长按播放区：2 倍速预览。
    LongPressFastForward,
}

/// 手势识别中间预览输出。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureUpdate {
    /// 无有效变更（仍在触摸容差内）。
    None,
    /// 更新横向定位预览时间戳（秒）。
    SeekPreview {
        /// 预览目标秒数。
        target_seconds: u32,
    },
    /// 更新亮度值（0.1 - 1.0）。
    Brightness {
        /// 目标亮度。
        value: f32,
    },
    /// 更新音量值（0.0 - 1.0）。
    Volume {
        /// 目标音量。
        value: f32,
    },
    /// 触发 2 倍速长按快放。
    SpeedPreview {
        /// 临时倍速。
        speed: PlaybackSpeed,
    },
}

/// 手势抬起时的提交动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureCommit {
    /// 提交最终定位秒数。
    SeekCommit(u32),
    /// 结束长按倍速并恢复原速。
    RestoreSpeed(PlaybackSpeed),
}

/// 移动端播放器触摸手势消歧器（10px 容差 + 方向滞回）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchGestureRecognizer {
    lock: GestureLock,
    start_x: f32,
    start_y: f32,
    surface_width: f32,
    surface_height: f32,
    start_position: u32,
    duration_seconds: u32,
    start_brightness: f32,
    start_volume: f32,
    previous_speed: PlaybackSpeed,
    last_seek_target: u32,
}

/// 手势会话启动上下文快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureSessionStart {
    /// 触点起始横坐标。
    pub start_x: f32,
    /// 触点起始纵坐标。
    pub start_y: f32,
    /// 播放器表面宽度（逻辑像素）。
    pub surface_width: f32,
    /// 播放器表面高度（逻辑像素）。
    pub surface_height: f32,
    /// 起手时播放位置（秒）。
    pub start_position: u32,
    /// 视频分集时长（秒）。
    pub duration_seconds: u32,
    /// 起手时亮度（0.1 - 1.0）。
    pub start_brightness: f32,
    /// 起手时音量（0.0 - 1.0）。
    pub start_volume: f32,
    /// 起手前播放倍速。
    pub current_speed: PlaybackSpeed,
}

impl TouchGestureRecognizer {
    /// 开始一次新的手势采样会话。
    #[must_use]
    pub const fn begin(ctx: GestureSessionStart) -> Self {
        Self {
            lock: GestureLock::Undecided,
            start_x: ctx.start_x,
            start_y: ctx.start_y,
            surface_width: if ctx.surface_width > 1.0 {
                ctx.surface_width
            } else {
                1.0
            },
            surface_height: if ctx.surface_height > 1.0 {
                ctx.surface_height
            } else {
                1.0
            },
            start_position: ctx.start_position,
            duration_seconds: ctx.duration_seconds,
            start_brightness: ctx.start_brightness,
            start_volume: ctx.start_volume,
            previous_speed: ctx.current_speed,
            last_seek_target: ctx.start_position,
        }
    }

    /// 返回当前已锁定的手势通道。
    #[must_use]
    pub const fn lock(&self) -> GestureLock {
        self.lock
    }

    /// 处理手指移动坐标并返回手势预览更新。
    pub fn on_move(&mut self, x: f32, y: f32) -> GestureUpdate {
        let dx = x - self.start_x;
        let dy = y - self.start_y;
        if self.lock == GestureLock::Undecided {
            if dx.abs() < GESTURE_SLOP_PX && dy.abs() < GESTURE_SLOP_PX {
                return GestureUpdate::None;
            }
            self.lock = if dx.abs() > dy.abs() * HORIZONTAL_HYSTERESIS {
                GestureLock::HorizontalSeek
            } else if self.start_x < self.surface_width * 0.5 {
                GestureLock::LeftBrightness
            } else {
                GestureLock::RightVolume
            };
        }

        match self.lock {
            GestureLock::Undecided => GestureUpdate::None,
            GestureLock::HorizontalSeek => {
                let ratio = dx / self.surface_width;
                let span = 90.0_f32.max(self.duration_seconds as f32 * 0.5);
                let delta = (ratio * span).round() as i64;
                let target = clamp_seek(self.start_position, delta, self.duration_seconds);
                self.last_seek_target = target;
                GestureUpdate::SeekPreview {
                    target_seconds: target,
                }
            }
            GestureLock::LeftBrightness => {
                let delta = -dy / self.surface_height;
                let value = (self.start_brightness + delta).clamp(0.1, 1.0);
                GestureUpdate::Brightness { value }
            }
            GestureLock::RightVolume => {
                let delta = -dy / self.surface_height;
                let value = (self.start_volume + delta).clamp(0.0, 1.0);
                GestureUpdate::Volume { value }
            }
            GestureLock::LongPressFastForward => GestureUpdate::SpeedPreview {
                speed: PlaybackSpeed::S2_0,
            },
        }
    }

    /// 长按播放区触发 2.0x 临时快放。
    pub fn on_long_press(&mut self) -> GestureUpdate {
        self.lock = GestureLock::LongPressFastForward;
        GestureUpdate::SpeedPreview {
            speed: PlaybackSpeed::S2_0,
        }
    }

    /// 结束当前手势并返回需要提交的动作（如有）。
    #[must_use]
    pub const fn end(self) -> Option<GestureCommit> {
        match self.lock {
            GestureLock::HorizontalSeek => Some(GestureCommit::SeekCommit(self.last_seek_target)),
            GestureLock::LongPressFastForward => {
                Some(GestureCommit::RestoreSpeed(self.previous_speed))
            }
            GestureLock::Undecided | GestureLock::LeftBrightness | GestureLock::RightVolume => None,
        }
    }
}

/// 驱动播控状态机的输入事件。
#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackEvent {
    /// 选定视频或切换分集。
    SelectEpisode {
        /// 目标视频标识。
        video_id: VideoId,
        /// 目标分集集号。
        ep: EpisodeNumber,
        /// 分集总时长（秒）。
        duration_seconds: u32,
        /// 起始续播位置（秒）。
        start_position_seconds: u32,
    },
    /// 播放清单解析成功到达。
    ManifestResolved {
        /// 对应请求序号（用于丢弃旧请求响应）。
        seq: u64,
        /// 解析得到的清单。
        manifest: PlaybackManifest,
    },
    /// 播放清单解析失败到达。
    ManifestFailed {
        /// 对应请求序号（用于丢弃旧请求响应）。
        seq: u64,
        /// RFC 9457 错误详情。
        problem: ProblemDetails,
    },
    /// 首帧或跳转帧解码就绪。
    FirstFrameReady,
    /// 当前流解码失败（若当前为 HEVC 将自动回退 H.264 主路流）。
    DecodeFailed {
        /// 错误描述。
        problem: ProblemDetails,
    },
    /// 切换播放/暂停。
    TogglePlayPause,
    /// 显式暂停。
    Pause,
    /// 显式播放或重播。
    Play,
    /// 开始拖拽进度条。
    SeekBegin,
    /// 更新拖拽中的预览时间戳。
    SeekPreview {
        /// 目标预览位置（秒）。
        target_seconds: u32,
    },
    /// 释放进度条并跳转目标时间。
    SeekCommit {
        /// 目标位置（秒）。
        target_seconds: u32,
    },
    /// 按相对步长快进或快退（如 -5 / +5 秒）。
    SeekBy {
        /// 相对偏移秒数。
        delta_seconds: i32,
    },
    /// 播放时钟推进（推进进度并检测签名过期换源）。
    Tick {
        /// 本周期推进秒数。
        elapsed_seconds: u32,
        /// 当前客户端毫秒时间戳。
        now_ms: u64,
    },
    /// 主动触发静默换源（保持进度锚点）。
    RequestSourceRefresh,
    /// 失败态点击重试（并允许降级至主路流）。
    Retry,
    /// 播完后自动连播下一集。
    AutoAdvanceNext {
        /// 下一集集号。
        next_ep: EpisodeNumber,
        /// 下一集时长（秒）。
        duration_seconds: u32,
    },
    /// 循环切换倍速。
    CycleSpeed,
    /// 指定倍速。
    SetSpeed(PlaybackSpeed),
    /// 静音开关切换。
    ToggleMute,
    /// 调节音量偏移量。
    AdjustVolume(f32),
    /// 调节亮度偏移量。
    AdjustBrightness(f32),
    /// 切换全屏态。
    ToggleFullscreen,
    /// 退出全屏态。
    ExitFullscreen,
    /// 桌面端键盘事件。
    KeyInput(DesktopKey),
}

/// 状态机输出的纯副作用意图指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaybackAction {
    /// 发起播放清单解析请求。
    ResolveManifest {
        /// 单调递增请求序号。
        seq: u64,
        /// 视频标识。
        video_id: VideoId,
        /// 分集集号。
        ep: EpisodeNumber,
    },
    /// 加载指定流地址与起播锚点。
    LoadStream {
        /// 流地址。
        url: String,
        /// 流编码。
        codec: StreamCodec,
        /// 起始位置（秒）。
        position_seconds: u32,
    },
    /// 在当前流内跳转至指定秒数。
    SeekStream {
        /// 目标秒数。
        position_seconds: u32,
    },
    /// 持久化本地观看续播进度。
    SaveProgress {
        /// 视频标识。
        video_id: VideoId,
        /// 分集集号。
        ep: EpisodeNumber,
        /// 当前进度（秒）。
        position_seconds: u32,
        /// 分集时长（秒）。
        duration_seconds: u32,
    },
}

/// 纯函数式播控状态机核心。
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackMachine {
    /// 当前有限状态机状态。
    pub state: PlaybackState,
    /// 当前视频标识。
    pub video_id: Option<VideoId>,
    /// 当前分集集号。
    pub ep: Option<EpisodeNumber>,
    /// 单调递增请求序号（杜绝切集竞态）。
    pub request_seq: u64,
    /// 最近一次生效的播放清单。
    pub manifest: Option<PlaybackManifest>,
    /// 当前正在使用的播放流。
    pub active_stream: Option<StreamSource>,
    /// 是否优先尝试 HEVC 流。
    pub prefer_hevc: bool,
    /// 当前是否实际处于 HEVC 流播放。
    pub using_hevc: bool,
    /// 当前播放位置（秒）。
    pub position_seconds: u32,
    /// 当前分集总时长（秒）。
    pub duration_seconds: u32,
    /// 音量（0.0 - 1.0）。
    pub volume: f32,
    /// 是否静音。
    pub muted: bool,
    /// 亮度（0.1 - 1.0）。
    pub brightness: f32,
    /// 当前倍速。
    pub speed: PlaybackSpeed,
    /// 是否全屏。
    pub fullscreen: bool,
    /// 失败态下的 RFC 9457 错误信息。
    pub error: Option<ProblemDetails>,
    was_playing_before_seek: bool,
}

impl PlaybackMachine {
    /// 构造空闲态播控状态机。
    #[must_use]
    pub const fn new(prefer_hevc: bool) -> Self {
        Self {
            state: PlaybackState::Idle,
            video_id: None,
            ep: None,
            request_seq: 0,
            manifest: None,
            active_stream: None,
            prefer_hevc,
            using_hevc: false,
            position_seconds: 0,
            duration_seconds: 0,
            volume: 1.0,
            muted: false,
            brightness: 1.0,
            speed: PlaybackSpeed::S1_0,
            fullscreen: false,
            error: None,
            was_playing_before_seek: false,
        }
    }

    /// 返回当前流编码标签（尚未就绪时返回默认提示）。
    #[must_use]
    pub fn codec_label(&self) -> &'static str {
        self.active_stream
            .as_ref()
            .map_or("待解析", |s| s.codec.label())
    }

    /// 判断签名是否临近过期或超过最长使用寿命。
    #[must_use]
    pub fn needs_source_refresh(&self, now_ms: u64) -> bool {
        if self.state != PlaybackState::Playing {
            return false;
        }
        let (Some(stream), Some(manifest)) = (&self.active_stream, &self.manifest) else {
            return false;
        };
        let remaining = stream.expires_at_ms.saturating_sub(now_ms);
        let age = now_ms.saturating_sub(manifest.resolved_at_ms);
        remaining <= SOURCE_REFRESH_LEAD_MS || age >= SOURCE_MAX_AGE_MS
    }

    /// 执行一次纯状态转移并返回需要执行的副作用动作列表。
    pub fn transition(&mut self, event: PlaybackEvent) -> Vec<PlaybackAction> {
        match event {
            PlaybackEvent::SelectEpisode {
                video_id,
                ep,
                duration_seconds,
                start_position_seconds,
            } => self.on_select_episode(video_id, ep, duration_seconds, start_position_seconds),
            PlaybackEvent::ManifestResolved { seq, manifest } => {
                self.on_manifest_resolved(seq, manifest)
            }
            PlaybackEvent::ManifestFailed { seq, problem } => self.on_manifest_failed(seq, problem),
            PlaybackEvent::FirstFrameReady => self.on_first_frame_ready(),
            PlaybackEvent::DecodeFailed { problem } => self.on_decode_failed(problem),
            PlaybackEvent::TogglePlayPause => self.on_toggle_play_pause(),
            PlaybackEvent::Pause => self.on_pause(),
            PlaybackEvent::Play => self.on_play(),
            PlaybackEvent::SeekBegin => self.on_seek_begin(),
            PlaybackEvent::SeekPreview { target_seconds } => self.on_seek_preview(target_seconds),
            PlaybackEvent::SeekCommit { target_seconds } => self.on_seek_commit(target_seconds),
            PlaybackEvent::SeekBy { delta_seconds } => self.on_seek_by(delta_seconds),
            PlaybackEvent::Tick {
                elapsed_seconds,
                now_ms,
            } => self.on_tick(elapsed_seconds, now_ms),
            PlaybackEvent::RequestSourceRefresh => self.on_request_source_refresh(),
            PlaybackEvent::Retry => self.on_retry(),
            PlaybackEvent::AutoAdvanceNext {
                next_ep,
                duration_seconds,
            } => self.on_auto_advance_next(next_ep, duration_seconds),
            PlaybackEvent::CycleSpeed => {
                self.speed = self.speed.next();
                Vec::new()
            }
            PlaybackEvent::SetSpeed(speed) => {
                self.speed = speed;
                Vec::new()
            }
            PlaybackEvent::ToggleMute => {
                self.muted = !self.muted;
                Vec::new()
            }
            PlaybackEvent::AdjustVolume(delta) => {
                self.volume = (self.volume + delta).clamp(0.0, 1.0);
                if self.volume > 0.0 {
                    self.muted = false;
                }
                Vec::new()
            }
            PlaybackEvent::AdjustBrightness(delta) => {
                self.brightness = (self.brightness + delta).clamp(0.1, 1.0);
                Vec::new()
            }
            PlaybackEvent::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                Vec::new()
            }
            PlaybackEvent::ExitFullscreen => {
                self.fullscreen = false;
                Vec::new()
            }
            PlaybackEvent::KeyInput(key) => self.on_desktop_key(key),
        }
    }

    fn on_select_episode(
        &mut self,
        video_id: VideoId,
        ep: EpisodeNumber,
        duration_seconds: u32,
        start_position_seconds: u32,
    ) -> Vec<PlaybackAction> {
        self.request_seq = self.request_seq.saturating_add(1);
        let seq = self.request_seq;
        self.video_id = Some(video_id);
        self.ep = Some(ep);
        self.duration_seconds = duration_seconds;
        self.position_seconds = start_position_seconds.min(duration_seconds);
        self.manifest = None;
        self.active_stream = None;
        self.using_hevc = false;
        self.error = None;
        self.state = PlaybackState::Resolving;
        vec![PlaybackAction::ResolveManifest { seq, video_id, ep }]
    }

    fn on_manifest_resolved(
        &mut self,
        seq: u64,
        manifest: PlaybackManifest,
    ) -> Vec<PlaybackAction> {
        if seq != self.request_seq {
            return Vec::new();
        }
        let chosen = manifest.preferred_stream(self.prefer_hevc).clone();
        self.using_hevc = chosen.codec == StreamCodec::HevcFmp4;
        self.active_stream = Some(chosen.clone());
        self.manifest = Some(manifest);
        self.error = None;

        match self.state {
            PlaybackState::Resolving => {
                self.state = PlaybackState::Buffering;
                vec![PlaybackAction::LoadStream {
                    url: chosen.url,
                    codec: chosen.codec,
                    position_seconds: self.position_seconds,
                }]
            }
            PlaybackState::RefreshingSource => {
                self.state = PlaybackState::Playing;
                vec![PlaybackAction::LoadStream {
                    url: chosen.url,
                    codec: chosen.codec,
                    position_seconds: self.position_seconds,
                }]
            }
            PlaybackState::Idle
            | PlaybackState::Buffering
            | PlaybackState::Playing
            | PlaybackState::Paused
            | PlaybackState::Seeking
            | PlaybackState::Ended
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_manifest_failed(&mut self, seq: u64, problem: ProblemDetails) -> Vec<PlaybackAction> {
        if seq != self.request_seq {
            return Vec::new();
        }
        match self.state {
            PlaybackState::Resolving | PlaybackState::RefreshingSource => {
                self.state = PlaybackState::Failed;
                self.error = Some(problem);
            }
            PlaybackState::Idle
            | PlaybackState::Buffering
            | PlaybackState::Playing
            | PlaybackState::Paused
            | PlaybackState::Seeking
            | PlaybackState::Ended
            | PlaybackState::Failed => {}
        }
        Vec::new()
    }

    fn on_first_frame_ready(&mut self) -> Vec<PlaybackAction> {
        if self.state != PlaybackState::Buffering {
            return Vec::new();
        }
        self.state = PlaybackState::Playing;
        self.save_progress_action()
    }

    fn on_decode_failed(&mut self, problem: ProblemDetails) -> Vec<PlaybackAction> {
        if self.using_hevc
            && let Some(manifest) = &self.manifest
        {
            let fallback = manifest.main.clone();
            self.using_hevc = false;
            self.prefer_hevc = false;
            self.active_stream = Some(fallback.clone());
            self.error = None;
            self.state = PlaybackState::Buffering;
            return vec![PlaybackAction::LoadStream {
                url: fallback.url,
                codec: fallback.codec,
                position_seconds: self.position_seconds,
            }];
        }
        self.state = PlaybackState::Failed;
        self.error = Some(problem);
        Vec::new()
    }

    fn on_toggle_play_pause(&mut self) -> Vec<PlaybackAction> {
        match self.state {
            PlaybackState::Playing => self.on_pause(),
            PlaybackState::Paused | PlaybackState::Ended => self.on_play(),
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::Seeking
            | PlaybackState::RefreshingSource
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_pause(&mut self) -> Vec<PlaybackAction> {
        if self.state != PlaybackState::Playing {
            return Vec::new();
        }
        self.state = PlaybackState::Paused;
        self.save_progress_action()
    }

    fn on_play(&mut self) -> Vec<PlaybackAction> {
        match self.state {
            PlaybackState::Paused => {
                self.state = PlaybackState::Playing;
                Vec::new()
            }
            PlaybackState::Ended => {
                self.position_seconds = 0;
                self.state = PlaybackState::Playing;
                let mut actions = vec![PlaybackAction::SeekStream {
                    position_seconds: 0,
                }];
                actions.extend(self.save_progress_action());
                actions
            }
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::Playing
            | PlaybackState::Seeking
            | PlaybackState::RefreshingSource
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_seek_begin(&mut self) -> Vec<PlaybackAction> {
        match self.state {
            PlaybackState::Playing => {
                self.was_playing_before_seek = true;
                self.state = PlaybackState::Seeking;
            }
            PlaybackState::Paused => {
                self.was_playing_before_seek = false;
                self.state = PlaybackState::Seeking;
            }
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::Seeking
            | PlaybackState::RefreshingSource
            | PlaybackState::Ended
            | PlaybackState::Failed => {}
        }
        Vec::new()
    }

    fn on_seek_preview(&mut self, target_seconds: u32) -> Vec<PlaybackAction> {
        if self.state == PlaybackState::Seeking {
            self.position_seconds = target_seconds.min(self.duration_seconds);
        }
        Vec::new()
    }

    fn on_seek_commit(&mut self, target_seconds: u32) -> Vec<PlaybackAction> {
        match self.state {
            PlaybackState::Seeking | PlaybackState::Playing | PlaybackState::Paused => {
                let clamped = target_seconds.min(self.duration_seconds);
                self.position_seconds = clamped;
                self.state = PlaybackState::Buffering;
                let mut actions = vec![PlaybackAction::SeekStream {
                    position_seconds: clamped,
                }];
                actions.extend(self.save_progress_action());
                actions
            }
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::RefreshingSource
            | PlaybackState::Ended
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_seek_by(&mut self, delta_seconds: i32) -> Vec<PlaybackAction> {
        match self.state {
            PlaybackState::Playing | PlaybackState::Paused | PlaybackState::Ended => {
                let clamped = clamp_seek(
                    self.position_seconds,
                    i64::from(delta_seconds),
                    self.duration_seconds,
                );
                self.position_seconds = clamped;
                let mut actions = vec![PlaybackAction::SeekStream {
                    position_seconds: clamped,
                }];
                actions.extend(self.save_progress_action());
                actions
            }
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::Seeking
            | PlaybackState::RefreshingSource
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_tick(&mut self, elapsed_seconds: u32, now_ms: u64) -> Vec<PlaybackAction> {
        if self.state != PlaybackState::Playing {
            return Vec::new();
        }
        let next_pos = self
            .position_seconds
            .saturating_add(elapsed_seconds)
            .min(self.duration_seconds);
        self.position_seconds = next_pos;

        if self.duration_seconds > 0 && next_pos >= self.duration_seconds {
            self.state = PlaybackState::Ended;
            return self.save_progress_action();
        }
        if self.needs_source_refresh(now_ms) {
            return self.on_request_source_refresh();
        }
        Vec::new()
    }

    fn on_request_source_refresh(&mut self) -> Vec<PlaybackAction> {
        let (Some(video_id), Some(ep)) = (self.video_id, self.ep) else {
            return Vec::new();
        };
        match self.state {
            PlaybackState::Playing | PlaybackState::Paused => {
                self.request_seq = self.request_seq.saturating_add(1);
                let seq = self.request_seq;
                self.state = PlaybackState::RefreshingSource;
                vec![PlaybackAction::ResolveManifest { seq, video_id, ep }]
            }
            PlaybackState::Idle
            | PlaybackState::Resolving
            | PlaybackState::Buffering
            | PlaybackState::Seeking
            | PlaybackState::RefreshingSource
            | PlaybackState::Ended
            | PlaybackState::Failed => Vec::new(),
        }
    }

    fn on_retry(&mut self) -> Vec<PlaybackAction> {
        if self.state != PlaybackState::Failed {
            return Vec::new();
        }
        let (Some(video_id), Some(ep)) = (self.video_id, self.ep) else {
            return Vec::new();
        };
        self.request_seq = self.request_seq.saturating_add(1);
        let seq = self.request_seq;
        self.error = None;
        self.state = PlaybackState::Resolving;
        vec![PlaybackAction::ResolveManifest { seq, video_id, ep }]
    }

    fn on_auto_advance_next(
        &mut self,
        next_ep: EpisodeNumber,
        duration_seconds: u32,
    ) -> Vec<PlaybackAction> {
        if self.state != PlaybackState::Ended {
            return Vec::new();
        }
        let Some(video_id) = self.video_id else {
            return Vec::new();
        };
        self.on_select_episode(video_id, next_ep, duration_seconds, 0)
    }

    fn on_desktop_key(&mut self, key: DesktopKey) -> Vec<PlaybackAction> {
        match key {
            DesktopKey::Space => self.on_toggle_play_pause(),
            DesktopKey::Left => self.on_seek_by(-(SEEK_STEP_SECONDS as i32)),
            DesktopKey::Right => self.on_seek_by(SEEK_STEP_SECONDS as i32),
            DesktopKey::Up => self.transition(PlaybackEvent::AdjustVolume(0.1)),
            DesktopKey::Down => self.transition(PlaybackEvent::AdjustVolume(-0.1)),
            DesktopKey::F => self.transition(PlaybackEvent::ToggleFullscreen),
            DesktopKey::M => self.transition(PlaybackEvent::ToggleMute),
            DesktopKey::Escape => self.transition(PlaybackEvent::ExitFullscreen),
        }
    }

    fn save_progress_action(&self) -> Vec<PlaybackAction> {
        let (Some(video_id), Some(ep)) = (self.video_id, self.ep) else {
            return Vec::new();
        };
        vec![PlaybackAction::SaveProgress {
            video_id,
            ep,
            position_seconds: self.position_seconds,
            duration_seconds: self.duration_seconds,
        }]
    }
}

fn clamp_seek(base: u32, delta: i64, duration: u32) -> u32 {
    let raw = i64::from(base).saturating_add(delta);
    let max = i64::from(duration);
    u32::try_from(raw.clamp(0, max)).unwrap_or(0)
}

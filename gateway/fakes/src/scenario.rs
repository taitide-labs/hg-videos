//! 开发与验收剧本定义。

/// 客户端验收可切换的契约剧本。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FakeScenario {
    /// 标准填充数据：覆盖全分类、榜单、多集与 HEVC 双路流。
    #[default]
    Normal,
    /// 空目录状态：用于验收空态插画与引导操作。
    EmptyCatalog,
    /// 极端文本与边界角标：验证长标题截断、大数字格式化与角标防溢出。
    ExtremeText,
    /// 网络不可用：所有远端读契约返回可重试的 RFC 9457 错误。
    Offline,
    /// 无 HEVC 流回退：强制所有分集仅返回 H.264 主路流。
    NoHevcFallback,
    /// 签名临近过期：播放清单有效期极短，用于验证无缝换源流程。
    ExpiringStream,
}

impl FakeScenario {
    /// 返回全部可切换剧本列表。
    #[must_use]
    pub const fn all() -> [Self; 6] {
        [
            Self::Normal,
            Self::EmptyCatalog,
            Self::ExtremeText,
            Self::Offline,
            Self::NoHevcFallback,
            Self::ExpiringStream,
        ]
    }

    /// 返回面向验收人员的中文剧本标签。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "标准填充",
            Self::EmptyCatalog => "空目录",
            Self::ExtremeText => "极端长文",
            Self::Offline => "断网故障",
            Self::NoHevcFallback => "无 HEVC 回退",
            Self::ExpiringStream => "临期换源",
        }
    }
}

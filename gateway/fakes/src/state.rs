//! 契约替身内存状态机。

use std::collections::BTreeMap;

use contracts_catalog::types::VideoId;
use contracts_playback::types::WatchProgress;

use crate::scenario::FakeScenario;
use crate::seeds::{SeedEntry, build_extreme_seeds, build_normal_seeds};

/// 开发态替身可变状态。
pub struct FakeState {
    /// 当前剧本。
    pub scenario: FakeScenario,
    /// 目录种子条目。
    pub entries: Vec<SeedEntry>,
    /// 本地续播进度表（按视频标识索引）。
    pub watch_history: BTreeMap<VideoId, WatchProgress>,
    /// 播放解析单调计数，用于生成区分换源版本的地址。
    pub resolve_seq: u64,
}

impl FakeState {
    /// 按初始剧本构造内存状态。
    #[must_use]
    pub fn new(scenario: FakeScenario) -> Self {
        let mut state = Self {
            scenario,
            entries: Vec::new(),
            watch_history: BTreeMap::new(),
            resolve_seq: 0,
        };
        state.reset_scenario(scenario);
        state
    }

    /// 切换剧本并重建对应目录种子。
    pub fn reset_scenario(&mut self, scenario: FakeScenario) {
        self.scenario = scenario;
        self.entries = match scenario {
            FakeScenario::EmptyCatalog => Vec::new(),
            FakeScenario::ExtremeText => build_extreme_seeds(),
            FakeScenario::Normal
            | FakeScenario::Offline
            | FakeScenario::NoHevcFallback
            | FakeScenario::ExpiringStream => build_normal_seeds(),
        };
    }
}

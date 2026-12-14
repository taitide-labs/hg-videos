//! Realistic Chinese short-drama and comic-drama seed catalog data.

use std::collections::HashMap;

use hg_contracts_catalog::{
    CategoryKind, CommentItem, CommentReply, DramaBadges, DramaCard, DramaDetail, EpisodeSummary,
    HotSearchWord, HotTag, RankEntry, RankKind,
};

/// Complete in-memory catalog dataset for `FakeGateway`.
#[derive(Debug, Clone)]
pub struct FakeCatalog {
    /// Ordered drama entries across ShortDrama and ComicDrama.
    pub dramas: Vec<DramaEntry>,
    /// Precomputed ranking boards.
    pub ranks: HashMap<RankKind, Vec<RankEntry>>,
    /// Hot search keywords.
    pub hot_searches: Vec<HotSearchWord>,
    /// Hot Chinese tags.
    pub hot_tags: Vec<HotTag>,
}

/// Combined drama record with card, detail, and per-episode comments.
#[derive(Debug, Clone)]
pub struct DramaEntry {
    /// Primary category.
    pub category: CategoryKind,
    /// Card read model.
    pub card: DramaCard,
    /// Full detail read model.
    pub detail: DramaDetail,
}

struct DramaSpec {
    id: i64,
    category: CategoryKind,
    title: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    episode_count: u32,
    total_episodes: u32,
    is_finished: bool,
    score: f64,
    play_count: u64,
    badges: (bool, bool, bool),
    author: &'static str,
}

const DRAMA_SPECS: &[DramaSpec] = &[
    DramaSpec {
        id: 101,
        category: CategoryKind::ShortDrama,
        title: "错位千金的十二夜",
        description: "雨夜调包真相浮出水面，真千金携设计手稿强势归来，在豪门暗战中步步反杀。",
        tags: &["都市", "逆袭", "豪门", "霸总"],
        episode_count: 18,
        total_episodes: 24,
        is_finished: false,
        score: 9.5,
        play_count: 42_580_000,
        badges: (true, true, true),
        author: "星河短剧社",
    },
    DramaSpec {
        id: 102,
        category: CategoryKind::ShortDrama,
        title: "长安雾隐录",
        description: "大唐不良人夜探鬼市，连环傀儡案牵出三十年前皇城秘辛。",
        tags: &["古装", "悬疑", "推理", "霸总"],
        episode_count: 24,
        total_episodes: 24,
        is_finished: true,
        score: 9.3,
        play_count: 28_410_000,
        badges: (false, true, true),
        author: "长安影业",
    },
    DramaSpec {
        id: 103,
        category: CategoryKind::ShortDrama,
        title: "云端心动信号",
        description: "空管调度员与试飞员因一次紧急迫降结缘，跨越八千米的双向奔赴。",
        tags: &["都市", "甜宠", "职场"],
        episode_count: 16,
        total_episodes: 20,
        is_finished: false,
        score: 9.1,
        play_count: 16_900_000,
        badges: (true, false, true),
        author: "蓝天工作室",
    },
    DramaSpec {
        id: 104,
        category: CategoryKind::ShortDrama,
        title: "九零小院烟火香",
        description: "国营饭店下岗厨师带着女儿摆摊创业，凭一道绝味红烧肉温暖整条胡同。",
        tags: &["年代", "家庭", "美食", "霸总"],
        episode_count: 20,
        total_episodes: 20,
        is_finished: true,
        score: 9.4,
        play_count: 19_320_000,
        badges: (false, true, false),
        author: "北平故事",
    },
    DramaSpec {
        id: 105,
        category: CategoryKind::ShortDrama,
        title: "回档第七次告白",
        description: "毕业典礼前的无限时间循环，只有解开她的心结才能走向明天。",
        tags: &["校园", "奇幻", "甜宠", "霸总"],
        episode_count: 12,
        total_episodes: 16,
        is_finished: false,
        score: 8.9,
        play_count: 8_420_000,
        badges: (true, true, false),
        author: "风车剧场",
    },
    DramaSpec {
        id: 106,
        category: CategoryKind::ShortDrama,
        title: "深海回声号",
        description: "深潜器失联七十二小时，科考队在海沟底端发现了不属于这个时代的信号。",
        tags: &["科幻", "悬疑", "求生"],
        episode_count: 14,
        total_episodes: 14,
        is_finished: true,
        score: 9.2,
        play_count: 11_750_000,
        badges: (false, false, true),
        author: "极光映像",
    },
    DramaSpec {
        id: 107,
        category: CategoryKind::ShortDrama,
        title: "夫人今天又在拆台",
        description: "契约婚姻的冷面总裁发现，这位看似乖顺的小娇妻竟是匿名做空自己的金融猎手。",
        tags: &["都市", "甜宠", "喜剧", "霸总"],
        episode_count: 22,
        total_episodes: 30,
        is_finished: false,
        score: 8.8,
        play_count: 31_200_000,
        badges: (true, false, true),
        author: "糖果剧工坊",
    },
    DramaSpec {
        id: 108,
        category: CategoryKind::ShortDrama,
        title: "青城剑雪",
        description: "退隐江湖十年的盲眼剑客重出青城山，只为护送故人遗孤走完千里驿道。",
        tags: &["古装", "武侠", "热血", "霸总"],
        episode_count: 18,
        total_episodes: 18,
        is_finished: true,
        score: 9.0,
        play_count: 9_850_000,
        badges: (false, true, false),
        author: "竹林剧社",
    },
    DramaSpec {
        id: 109,
        category: CategoryKind::ShortDrama,
        title: "算法之下的微光",
        description: "外卖骑手联合程序员，揭开困住整座城市通勤者的调度黑盒。",
        tags: &["都市", "职场", "现实"],
        episode_count: 10,
        total_episodes: 12,
        is_finished: false,
        score: 9.6,
        play_count: 22_400_000,
        badges: (true, true, true),
        author: "灯塔影像",
    },
    DramaSpec {
        id: 110,
        category: CategoryKind::ShortDrama,
        title: "孤岛盲盒屋",
        description: "六位陌生人受邀参加海岛推理剧本杀，却发现每一张线索卡都指向真实往事。",
        tags: &["悬疑", "推理", "惊悚", "霸总"],
        episode_count: 16,
        total_episodes: 16,
        is_finished: true,
        score: 8.7,
        play_count: 6_340_000,
        badges: (false, false, false),
        author: "黑猫剧制",
    },
    DramaSpec {
        id: 111,
        category: CategoryKind::ShortDrama,
        title: "重返1998做厂长",
        description: "资深制造工程师意外回到濒临倒闭的机械厂，从一枚精密轴承开始逆天改命。",
        tags: &["重生", "年代", "逆袭", "霸总"],
        episode_count: 25,
        total_episodes: 30,
        is_finished: false,
        score: 9.0,
        play_count: 27_100_000,
        badges: (false, true, true),
        author: "铁锚影视",
    },
    DramaSpec {
        id: 112,
        category: CategoryKind::ShortDrama,
        title: "冬日限定烘焙屋",
        description: "失眠的建筑师每晚十二点准时推开巷口面包店的门，点一份刚出炉的肉桂卷。",
        tags: &["都市", "治愈", "甜宠"],
        episode_count: 12,
        total_episodes: 12,
        is_finished: true,
        score: 8.8,
        play_count: 9_120,
        badges: (true, false, false),
        author: "暖炉剧场",
    },
    DramaSpec {
        id: 113,
        category: CategoryKind::ShortDrama,
        title: "锦衣夜行九重门",
        description: "小捕快阴差阳错顶替锦衣卫百户身份，在波谲云诡的朝堂中险中求生。",
        tags: &["古装", "悬疑", "逆袭", "霸总"],
        episode_count: 20,
        total_episodes: 24,
        is_finished: false,
        score: 8.6,
        play_count: 13_480_000,
        badges: (false, false, true),
        author: "墨染江湖",
    },
    DramaSpec {
        id: 114,
        category: CategoryKind::ShortDrama,
        title: "她的第二人生",
        description: "全职太太在四十岁生日当天递交离婚协议，重新拾起中断十年的法医职业。",
        tags: &["都市", "大女主", "悬疑", "霸总"],
        episode_count: 18,
        total_episodes: 18,
        is_finished: true,
        score: 9.2,
        play_count: 18_760_000,
        badges: (false, true, true),
        author: "白夜工坊",
    },
    DramaSpec {
        id: 115,
        category: CategoryKind::ShortDrama,
        title: "霓虹维修站",
        description: "近未来赛博老街的一家义体维修店，每天夜里都在修理城市遗忘的记忆。",
        tags: &["科幻", "治愈", "都市"],
        episode_count: 10,
        total_episodes: 12,
        is_finished: false,
        score: 9.1,
        play_count: 5_430_000,
        badges: (true, true, false),
        author: "像素霓虹",
    },
    DramaSpec {
        id: 116,
        category: CategoryKind::ShortDrama,
        title: "梨园春深",
        description: "民国名角与留洋记者在战火与戏台之间守护失传百年的昆曲孤本。",
        tags: &["民国", "传奇", "热血"],
        episode_count: 16,
        total_episodes: 16,
        is_finished: true,
        score: 9.4,
        play_count: 7_820_000,
        badges: (false, true, false),
        author: "红墙戏社",
    },
    DramaSpec {
        id: 117,
        category: CategoryKind::ShortDrama,
        title: "青藤高三班",
        description: "重点班垫底的插班生用一张错题本逆袭黑马，与同桌约定奔赴同一座城市。",
        tags: &["校园", "青春", "励志"],
        episode_count: 24,
        total_episodes: 24,
        is_finished: true,
        score: 9.3,
        play_count: 36_120_000,
        badges: (false, true, true),
        author: "蝉鸣时光",
    },
    DramaSpec {
        id: 118,
        category: CategoryKind::ShortDrama,
        title: "星夜快递员",
        description: "只在凌晨派送的神秘快递公司，每一件包裹都能寄给过去遗憾的自己。",
        tags: &["奇幻", "治愈", "都市"],
        episode_count: 14,
        total_episodes: 16,
        is_finished: false,
        score: 8.9,
        play_count: 4_890_000,
        badges: (true, false, false),
        author: "邮差剧组",
    },
    DramaSpec {
        id: 119,
        category: CategoryKind::ShortDrama,
        title: "风起陇西驿",
        description: "边陲小驿站的掌柜看似贪财怕事，实则是隐姓埋名八年的斥候首领。",
        tags: &["古装", "谍战", "热血"],
        episode_count: 22,
        total_episodes: 22,
        is_finished: true,
        score: 9.0,
        play_count: 14_230_000,
        badges: (false, false, true),
        author: "大漠风沙",
    },
    DramaSpec {
        id: 120,
        category: CategoryKind::ShortDrama,
        title: "双面调香师",
        description: "嗅觉超常的调香师用一瓶复刻香水，当众拆穿了剽窃导师心血的商业阴谋。",
        tags: &["都市", "职场", "逆袭"],
        episode_count: 15,
        total_episodes: 20,
        is_finished: false,
        score: 8.7,
        play_count: 6_710_000,
        badges: (false, true, false),
        author: "琥珀制作",
    },
    DramaSpec {
        id: 121,
        category: CategoryKind::ComicDrama,
        title: "万界炼器师",
        description: "废材杂役觉醒上古炉鼎系统，一把破铁锤砸穿九大宗门傲慢规则。",
        tags: &["漫改", "玄幻", "热血", "霸总"],
        episode_count: 30,
        total_episodes: 40,
        is_finished: false,
        score: 9.2,
        play_count: 48_900_000,
        badges: (true, true, true),
        author: "赤焰漫社",
    },
    DramaSpec {
        id: 122,
        category: CategoryKind::ComicDrama,
        title: "山海图鉴异闻录",
        description: "博物馆修复师意外激活残卷，上古异兽化形潜伏都市等待归位。",
        tags: &["漫改", "奇幻", "国风", "霸总"],
        episode_count: 24,
        total_episodes: 24,
        is_finished: true,
        score: 9.5,
        play_count: 33_450_000,
        badges: (false, true, true),
        author: "青丘动画",
    },
    DramaSpec {
        id: 123,
        category: CategoryKind::ComicDrama,
        title: "零号机甲觉醒",
        description: "废土拾荒少年修好一台报废军用机甲，在轨道电梯崩塌前守护最后避难所。",
        tags: &["漫改", "科幻", "热血"],
        episode_count: 18,
        total_episodes: 24,
        is_finished: false,
        score: 9.1,
        play_count: 21_600_000,
        badges: (true, false, true),
        author: "重工二次元",
    },
    DramaSpec {
        id: 124,
        category: CategoryKind::ComicDrama,
        title: "猫猫侦探事务所",
        description: "能听懂猫语的社恐青年，靠楼下橘猫的情报网破获一桩桩离奇失物案。",
        tags: &["漫改", "喜剧", "推理", "霸总"],
        episode_count: 16,
        total_episodes: 16,
        is_finished: true,
        score: 9.0,
        play_count: 12_340_000,
        badges: (false, true, false),
        author: "肉垫绘社",
    },
    DramaSpec {
        id: 125,
        category: CategoryKind::ComicDrama,
        title: "御剑飞行要考证",
        description: "现代修仙管理局上线后，千年老祖被迫从科目一重新考取御剑执照。",
        tags: &["漫改", "仙侠", "喜剧", "霸总"],
        episode_count: 20,
        total_episodes: 24,
        is_finished: false,
        score: 9.4,
        play_count: 39_800_000,
        badges: (true, true, true),
        author: "云巅漫业",
    },
    DramaSpec {
        id: 126,
        category: CategoryKind::ComicDrama,
        title: "时空画廊管理员",
        description: "每幅名画背后都连接着一段平行时空，画廊夜班管理员负责修补错位剧情。",
        tags: &["漫改", "奇幻", "悬疑"],
        episode_count: 14,
        total_episodes: 14,
        is_finished: true,
        score: 8.9,
        play_count: 8_760_000,
        badges: (false, false, true),
        author: "折纸画室",
    },
    DramaSpec {
        id: 127,
        category: CategoryKind::ComicDrama,
        title: "冰原狩猎纪",
        description: "极寒纪元降临，少年凭祖传火种图谱带领部落在冰川裂谷间开辟生路。",
        tags: &["漫改", "求生", "热血", "霸总"],
        episode_count: 22,
        total_episodes: 28,
        is_finished: false,
        score: 8.8,
        play_count: 15_200_000,
        badges: (false, true, false),
        author: "霜狼漫工场",
    },
    DramaSpec {
        id: 128,
        category: CategoryKind::ComicDrama,
        title: "甜品师的魔法契约",
        description: "吃了她做的马卡龙就能看见真实记忆，傲娇魔法师天天蹲点抢购限量甜品。",
        tags: &["漫改", "甜宠", "奇幻", "霸总"],
        episode_count: 16,
        total_episodes: 20,
        is_finished: false,
        score: 8.7,
        play_count: 10_400_000,
        badges: (true, false, false),
        author: "蜜桃泡泡",
    },
    DramaSpec {
        id: 129,
        category: CategoryKind::ComicDrama,
        title: "诡秘图书馆第九层",
        description: "翻开无字天书的瞬间，读者被拖入书页构建的密室规则怪谈。",
        tags: &["漫改", "悬疑", "惊悚"],
        episode_count: 18,
        total_episodes: 18,
        is_finished: true,
        score: 9.2,
        play_count: 24_100_000,
        badges: (false, true, true),
        author: "墨水深渊",
    },
    DramaSpec {
        id: 130,
        category: CategoryKind::ComicDrama,
        title: "重生之我成了剑灵",
        description: "天下第一剑修陨落后灵魂寄宿在生锈木剑里，手把手教导笨蛋小徒弟重登绝巅。",
        tags: &["漫改", "仙侠", "重生", "霸总"],
        episode_count: 28,
        total_episodes: 36,
        is_finished: false,
        score: 9.1,
        play_count: 29_500_000,
        badges: (false, false, true),
        author: "剑鸣社",
    },
    DramaSpec {
        id: 131,
        category: CategoryKind::ComicDrama,
        title: "星际快递大作战",
        description: "破产小飞船承接银河系最刁钻的加急订单，每次跃迁都险象环生又笑料百出。",
        tags: &["漫改", "科幻", "喜剧"],
        episode_count: 12,
        total_episodes: 12,
        is_finished: true,
        score: 8.6,
        play_count: 7_500,
        badges: (false, false, false),
        author: "跃迁引擎",
    },
    DramaSpec {
        id: 132,
        category: CategoryKind::ComicDrama,
        title: "千面灵狐的都市日常",
        description: "修炼千年的九尾狐为攒功德进城当起宠物美容师，却总被隔壁警官怀疑身份。",
        tags: &["漫改", "都市", "甜宠"],
        episode_count: 20,
        total_episodes: 24,
        is_finished: false,
        score: 9.0,
        play_count: 17_800_000,
        badges: (true, true, false),
        author: "狐尾画坊",
    },
    DramaSpec {
        id: 133,
        category: CategoryKind::ComicDrama,
        title: "龙吟九霄",
        description: "少年手持祖龙鳞片闯入试炼秘境，揭开百年前人妖两族盟约破裂的真相。",
        tags: &["漫改", "玄幻", "热血"],
        episode_count: 26,
        total_episodes: 26,
        is_finished: true,
        score: 9.3,
        play_count: 35_600_000,
        badges: (false, true, true),
        author: "苍穹漫制",
    },
    DramaSpec {
        id: 134,
        category: CategoryKind::ComicDrama,
        title: "口袋炼金术士",
        description: "药剂系差生用废料调出满级觉醒药水，一路逆袭炼金锦标赛。",
        tags: &["漫改", "奇幻", "逆袭"],
        episode_count: 16,
        total_episodes: 20,
        is_finished: false,
        score: 8.8,
        play_count: 11_200_000,
        badges: (false, false, false),
        author: "坩埚工坊",
    },
    DramaSpec {
        id: 135,
        category: CategoryKind::ComicDrama,
        title: "暗夜潜行者",
        description: "失忆特工在虚拟都市醒来，必须赶在系统清除前找回最后一段现实坐标。",
        tags: &["漫改", "科幻", "推理"],
        episode_count: 14,
        total_episodes: 14,
        is_finished: true,
        score: 9.1,
        play_count: 14_900_000,
        badges: (false, true, false),
        author: "夜枭动画",
    },
    DramaSpec {
        id: 136,
        category: CategoryKind::ComicDrama,
        title: "长安花神志",
        description: "能与百花共鸣的画师进京赴考，用一支丹青妙笔化解长安十二坊的灾厄。",
        tags: &["漫改", "国风", "治愈"],
        episode_count: 18,
        total_episodes: 20,
        is_finished: false,
        score: 9.4,
        play_count: 20_300_000,
        badges: (true, true, true),
        author: "百花漫社",
    },
];

/// Formats play count matching the upstream contract (`>= 10000` uses one-decimal `w`).
#[must_use]
pub fn format_play_count(play_count: u64) -> String {
    if play_count >= 10_000 {
        format!("{:.1}w", play_count as f64 / 10_000.0)
    } else {
        play_count.to_string()
    }
}

/// Formats episode status label (`全 N 集` or `更新至 N 集`).
#[must_use]
pub fn format_episode_status(episode_count: u32, is_finished: bool) -> String {
    if is_finished {
        format!("全 {episode_count} 集")
    } else {
        format!("更新至 {episode_count} 集")
    }
}

fn build_drama_entry(spec: &DramaSpec, index: usize) -> DramaEntry {
    let raw_cover_url = format!(
        "https://cdn.fake.hg-videos.local/covers/{}.webp.enc",
        spec.id
    );
    let cover_url = format!("http://127.0.0.1:19876/cover/thumb?id={}", spec.id);
    let tags: Vec<String> = spec.tags.iter().map(|t| (*t).to_owned()).collect();
    let badges = DramaBadges {
        is_new: spec.badges.0,
        is_original: spec.badges.1,
        is_hot: spec.badges.2,
    };
    let last_ep_at = 1_797_000_000_i64.saturating_sub(i64::try_from(index).unwrap_or(0) * 7_200);
    let new_at = if badges.is_new { last_ep_at } else { 0 };

    let card = DramaCard {
        id: spec.id,
        title: spec.title.to_owned(),
        description: spec.description.to_owned(),
        cover_url,
        raw_cover_url: raw_cover_url.clone(),
        episode_count: spec.episode_count,
        total_episodes: spec.total_episodes,
        is_finished: spec.is_finished,
        episode_status_label: format_episode_status(spec.episode_count, spec.is_finished),
        score: spec.score,
        tags: tags.clone(),
        play_count: spec.play_count,
        play_count_label: format_play_count(spec.play_count),
        badges,
        last_ep_at,
        new_at,
        author_name: spec.author.to_owned(),
    };

    let episodes = (1..=spec.episode_count)
        .map(|ep_num| EpisodeSummary {
            ep_num,
            title: format!("第 {ep_num} 集 · {}第{ep_num}幕", spec.title),
            duration_secs: 180 + (ep_num % 5) * 45,
            status: 1,
        })
        .collect();

    let detail = DramaDetail {
        id: spec.id,
        title: spec.title.to_owned(),
        description: spec.description.to_owned(),
        cover_url: format!("http://127.0.0.1:19876/cover/full?id={}", spec.id),
        raw_cover_url,
        episode_count: spec.episode_count,
        total_episodes: spec.total_episodes,
        is_finished: spec.is_finished,
        score: spec.score,
        rating_count: Some(1_200 + (spec.play_count / 250)),
        tags,
        badges,
        play_count: spec.play_count,
        like_count: spec.play_count / 90,
        collect_count: spec.play_count / 180,
        comment_count: u64::from(spec.episode_count) * 8,
        author_name: spec.author.to_owned(),
        episodes,
        created_at: "2026-11-18 20:00:00".to_owned(),
    };

    DramaEntry {
        category: spec.category,
        card,
        detail,
    }
}

fn build_rank_board(dramas: &[DramaEntry], kind: RankKind) -> Vec<RankEntry> {
    let mut ordered: Vec<&DramaEntry> = dramas.iter().collect();
    match kind {
        RankKind::Hot => ordered.sort_by_key(|a| std::cmp::Reverse(a.card.play_count)),
        RankKind::Potential => {
            ordered.sort_by(|a, b| {
                b.card
                    .badges
                    .is_new
                    .cmp(&a.card.badges.is_new)
                    .then_with(|| b.card.score.total_cmp(&a.card.score))
                    .then_with(|| a.card.id.cmp(&b.card.id))
            });
        }
        RankKind::Recommend => {
            ordered.sort_by(|a, b| {
                b.card
                    .score
                    .total_cmp(&a.card.score)
                    .then_with(|| b.card.play_count.cmp(&a.card.play_count))
            });
        }
    }

    ordered
        .into_iter()
        .take(20)
        .enumerate()
        .map(|(idx, entry)| {
            let (metric_label, metric_value) = match kind {
                RankKind::Hot => ("热度", entry.card.play_count as f64 / 10_000.0),
                RankKind::Potential => ("潜力指数", entry.card.score * 100.0),
                RankKind::Recommend => ("推荐评分", entry.card.score),
            };
            RankEntry {
                rank: u32::try_from(idx).unwrap_or(0).saturating_add(1),
                card: entry.card.clone(),
                metric_label: metric_label.to_owned(),
                metric_value,
                category_name: entry.category.label().to_owned(),
            }
        })
        .collect()
}

/// Builds the full 36-drama rich catalog.
#[must_use]
pub fn build_rich_catalog() -> FakeCatalog {
    let dramas: Vec<DramaEntry> = DRAMA_SPECS
        .iter()
        .enumerate()
        .map(|(idx, spec)| build_drama_entry(spec, idx))
        .collect();
    build_catalog_from_dramas(dramas)
}

/// Builds a sparse 3-drama catalog for sparse-state verification.
#[must_use]
pub fn build_sparse_catalog() -> FakeCatalog {
    let dramas: Vec<DramaEntry> = DRAMA_SPECS
        .iter()
        .filter(|spec| matches!(spec.id, 101 | 103 | 121))
        .enumerate()
        .map(|(idx, spec)| build_drama_entry(spec, idx))
        .collect();
    build_catalog_from_dramas(dramas)
}

/// Builds an empty catalog for empty-state verification.
#[must_use]
pub fn build_empty_catalog() -> FakeCatalog {
    FakeCatalog {
        dramas: Vec::new(),
        ranks: HashMap::from([
            (RankKind::Hot, Vec::new()),
            (RankKind::Potential, Vec::new()),
            (RankKind::Recommend, Vec::new()),
        ]),
        hot_searches: Vec::new(),
        hot_tags: Vec::new(),
    }
}

fn build_catalog_from_dramas(dramas: Vec<DramaEntry>) -> FakeCatalog {
    let ranks = HashMap::from([
        (RankKind::Hot, build_rank_board(&dramas, RankKind::Hot)),
        (
            RankKind::Potential,
            build_rank_board(&dramas, RankKind::Potential),
        ),
        (
            RankKind::Recommend,
            build_rank_board(&dramas, RankKind::Recommend),
        ),
    ]);

    FakeCatalog {
        dramas,
        ranks,
        hot_searches: build_hot_searches(),
        hot_tags: build_hot_tags(),
    }
}

fn build_hot_searches() -> Vec<HotSearchWord> {
    [
        ("错位千金", 98_500),
        ("长安雾隐", 87_200),
        ("万界炼器", 83_400),
        ("御剑考证", 76_100),
        ("算法微光", 68_900),
        ("山海图鉴", 61_300),
        ("云端心动", 54_800),
        ("青城剑雪", 49_200),
    ]
    .into_iter()
    .map(|(word, heat)| HotSearchWord {
        word: word.to_owned(),
        heat,
    })
    .collect()
}

fn build_hot_tags() -> Vec<HotTag> {
    [
        ("都市", 120_000),
        ("漫改", 112_000),
        ("悬疑", 96_000),
        ("甜宠", 91_000),
        ("热血", 84_500),
        ("奇幻", 79_200),
        ("古装", 74_800),
        ("逆袭", 71_000),
        ("科幻", 66_400),
        ("推理", 59_100),
        ("霸总", 54_000),
        ("治愈", 48_300),
    ]
    .into_iter()
    .map(|(name, heat)| HotTag {
        name: name.to_owned(),
        heat,
    })
    .collect()
}

/// Generates deterministic episode-isolated comments for `(drama_id, ep_num)`.
#[must_use]
pub fn build_episode_comments(drama_id: i64, title: &str, ep_num: u32) -> Vec<CommentItem> {
    let nicknames = [
        "夜雨观星",
        "橘猫不吃鱼",
        "长安客",
        "半杯拿铁",
        "海盐苏打",
        "阿哲看剧",
        "青禾漫迷",
        "晚风吹过",
    ];
    let colors = [
        "accent-blue",
        "accent-amber",
        "accent-emerald",
        "accent-violet",
    ];
    let regions = ["上海", "北京", "浙江", "广东", "四川", "江苏"];

    (0_usize..8)
        .map(|idx| {
            let nickname = nicknames
                .get(idx % nicknames.len())
                .copied()
                .unwrap_or("观众");
            let avatar_color = colors
                .get((idx + usize::try_from(ep_num).unwrap_or(0)) % colors.len())
                .copied()
                .unwrap_or("accent-blue");
            let ip_region = regions
                .get((idx + usize::try_from(drama_id).unwrap_or(0)) % regions.len())
                .copied()
                .unwrap_or("上海");
            let comment_id =
                drama_id * 100_000 + i64::from(ep_num) * 100 + i64::try_from(idx).unwrap_or(0) + 1;
            let replies = if idx == 0 {
                build_comment_replies(drama_id, comment_id)
                    .into_iter()
                    .take(2)
                    .collect()
            } else {
                Vec::new()
            };
            let reply_count = if idx == 0 {
                6
            } else {
                u64::try_from(idx % 3).unwrap_or(0)
            };

            CommentItem {
                id: comment_id,
                nickname: format!("{nickname}_{ep_num}"),
                avatar_color: avatar_color.to_owned(),
                content: format!(
                    "《{title}》第 {ep_num} 集的节奏太稳了，第 {} 条高能细节必须点赞！",
                    idx + 1
                ),
                time_label: format!("{} 分钟前", (idx + 1) * 7),
                like_count: 180_u64.saturating_sub(u64::try_from(idx * 15).unwrap_or(0)),
                is_pinned: idx == 0,
                reply_count,
                ip_region: ip_region.to_owned(),
                replies,
            }
        })
        .collect()
}

/// Generates deterministic nested replies for a comment ID.
#[must_use]
pub fn build_comment_replies(drama_id: i64, comment_id: i64) -> Vec<CommentReply> {
    let ep_hint = (comment_id % 100_000) / 100;
    let authors = [
        "月下独酌",
        "微醺柠檬",
        "星尘旅人",
        "豆沙包",
        "山风清",
        "追剧小分队",
    ];
    let regions = ["广东", "北京", "湖北", "福建", "陕西", "上海"];

    authors
        .iter()
        .enumerate()
        .map(|(idx, name)| CommentReply {
            id: comment_id * 100 + i64::try_from(idx).unwrap_or(0) + 1,
            nickname: (*name).to_owned(),
            avatar_color: "accent-blue".to_owned(),
            content: format!(
                "同感！剧集 #{drama_id} 第 {ep_hint} 集这段伏笔埋得太巧了（回复 #{}）",
                idx + 1
            ),
            time_label: format!("{} 分钟前", idx + 2),
            like_count: 45_u64.saturating_sub(u64::try_from(idx * 5).unwrap_or(0)),
            ip_region: (*regions.get(idx % regions.len()).unwrap_or(&"北京")).to_owned(),
            reply_to_nickname: if idx > 0 {
                authors.get(idx - 1).map(|prev| (*prev).to_owned())
            } else {
                None
            },
        })
        .collect()
}

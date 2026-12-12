//! HG Videos 客户端应用装配根：接入契约替身、响应式双端导航壳层与开发剧本栏。

use std::rc::Rc;

use client_entities::catalog_store::CatalogStore;
use client_pages::detail::{DetailMobileTab, detail_page};
use client_pages::discover::discover_page;
use client_pages::history::history_page;
use client_pages::ranks::ranks_page;
use client_pages::search::search_page;
use client_pages::{BackCallback, GoDiscoverCallback, OpenDetailCallback};
use client_shared::tokens::{DESKTOP_SIDEBAR_WIDTH_PX, is_desktop_layout};
use client_shared::ui::button::nav_button;
use client_shared::ui::chip::filter_chip;
use client_shared::ui::icon::IconKind;
use contracts_catalog::types::{EpisodeNumber, VideoId};
use gateway_fakes::{FakeScenario, StatefulFakeGateway};
use gateway_transports::build_dev_fake_gateway;
use nsh_base::theme;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

#[cfg(test)]
mod tests;

/// 一级导航页签。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavTab {
    Discover,
    Ranks,
    Search,
    History,
}

impl NavTab {
    const fn all() -> [Self; 4] {
        [Self::Discover, Self::Ranks, Self::Search, Self::History]
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Discover => "发现",
            Self::Ranks => "榜单",
            Self::Search => "搜索",
            Self::History => "历史",
        }
    }

    const fn icon(self) -> IconKind {
        match self {
            Self::Discover => IconKind::Discover,
            Self::Ranks => IconKind::Ranks,
            Self::Search => IconKind::Search,
            Self::History => IconKind::History,
        }
    }
}

/// 跨响应式断点持久化的壳层状态。
#[derive(Clone, Copy)]
struct AppShellState {
    store: CatalogStore,
    fake: Stored<StatefulFakeGateway>,
    active_tab: Signal<NavTab>,
    detail_open: Signal<bool>,
    detail_resume_pos: Signal<u32>,
    mobile_detail_tab: Signal<DetailMobileTab>,
    current_scenario: Signal<FakeScenario>,
    reload_nonce: Signal<u64>,
}

impl AppShellState {
    fn select_tab(&self, tab: NavTab) {
        self.detail_open.set(false);
        self.active_tab.set(tab);
        if tab == NavTab::History {
            self.store.load_history();
        }
    }

    fn open_detail(&self, id: VideoId, ep: Option<EpisodeNumber>, pos_secs: u32) {
        self.detail_resume_pos.set(pos_secs);
        self.mobile_detail_tab.set(DetailMobileTab::Episodes);
        self.store.open_detail(id, ep);
        self.detail_open.set(true);
    }

    fn close_detail(&self) {
        self.detail_open.set(false);
        if self.active_tab.get_untracked() == NavTab::History {
            self.store.load_history();
        }
    }

    fn switch_scenario(&self, scenario: FakeScenario) {
        self.fake.with(|f| f.set_scenario(scenario));
        self.current_scenario.set(scenario);
        self.reload_nonce.update(|n| *n = n.saturating_add(1));
        self.store.reload_all();
    }
}

/// 导出供 NSH 宿主挂载的应用模块集合。
#[native_module("hg-videos/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// 应用根组件：负责依赖注入、初始拉取与跨端响应式壳层渲染。
#[component]
pub fn App() -> impl IntoElement {
    let bundle = build_dev_fake_gateway(FakeScenario::Normal);
    let store = CatalogStore::new(bundle.handle);
    store.set_now_secs(1_797_000_000);
    store.load_discover();
    store.load_ranks();
    store.load_search_hot();
    store.load_history();

    let shell = AppShellState {
        store,
        fake: stored(bundle.fake),
        active_tab: signal(NavTab::Discover),
        detail_open: signal(false),
        detail_resume_pos: signal(0_u32),
        mobile_detail_tab: signal(DetailMobileTab::Episodes),
        current_scenario: signal(FakeScenario::Normal),
        reload_nonce: signal(0_u64),
    };

    on_back_press(move || {
        if shell.detail_open.get_untracked() {
            shell.close_detail();
            true
        } else {
            false
        }
    });

    let content = move || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(dynamic(move || {
                let desktop = is_desktop_layout();
                untracked(move || {
                    if desktop {
                        desktop_shell(shell).into_element()
                    } else {
                        mobile_shell(shell).into_element()
                    }
                })
            }))
    };
    app_window().id("main").content(content)
}

fn desktop_shell(shell: AppShellState) -> impl IntoElement {
    view()
        .flex_1()
        .flex_row()
        .min_h(px(0.0))
        .child(desktop_sidebar(shell))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(desktop_scenario_bar(shell))
                .child(page_outlet(shell)),
        )
}

fn desktop_sidebar(shell: AppShellState) -> impl IntoElement {
    let mut sidebar = view()
        .test_id("nav-sidebar")
        .w(px(DESKTOP_SIDEBAR_WIDTH_PX))
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().sidebar_border)
        .p_3()
        .gap_2()
        .child(
            view()
                .px_2()
                .py_2()
                .gap_0p5()
                .child(
                    text("HG Videos")
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().sidebar_foreground),
                )
                .child(
                    text("纯 Rust 原生短漫剧")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        );

    for tab in NavTab::all() {
        sidebar = sidebar.child(nav_button(
            tab.label(),
            tab.icon(),
            move || !shell.detail_open.get() && shell.active_tab.get() == tab,
            move || shell.select_tab(tab),
        ));
    }

    sidebar
}

fn desktop_scenario_bar(shell: AppShellState) -> impl IntoElement {
    let mut bar = view()
        .test_id("scenario-bar")
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(
            text("开发剧本")
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().muted_foreground),
        );

    for scenario in FakeScenario::all() {
        bar = bar.child(filter_chip(
            scenario.label(),
            move || shell.current_scenario.get() == scenario,
            move || shell.switch_scenario(scenario),
        ));
    }

    bar
}

fn mobile_shell(shell: AppShellState) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .pt_safe_area()
        .child(mobile_scenario_bar(shell))
        .child(page_outlet(shell))
        .child(when(
            move || !shell.detail_open.get(),
            move || mobile_bottom_bar(shell),
        ))
}

fn mobile_scenario_bar(shell: AppShellState) -> impl IntoElement {
    let mut row = view()
        .test_id("scenario-bar")
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2();
    for scenario in FakeScenario::all() {
        row = row.child(filter_chip(
            scenario.label(),
            move || shell.current_scenario.get() == scenario,
            move || shell.switch_scenario(scenario),
        ));
    }

    view()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(scroll().horizontal().child(row))
}

fn mobile_bottom_bar(shell: AppShellState) -> impl IntoElement {
    let mut bar = view()
        .test_id("nav-bottom-bar")
        .flex_row()
        .items_center()
        .justify_around()
        .px_2()
        .py_1()
        .pb_safe_area()
        .border_t_1()
        .border_color(move || theme().border)
        .bg(move || theme().card);

    for tab in NavTab::all() {
        bar = bar.child(nav_button(
            tab.label(),
            tab.icon(),
            move || shell.active_tab.get() == tab,
            move || shell.select_tab(tab),
        ));
    }

    bar
}

fn page_outlet(shell: AppShellState) -> impl IntoElement {
    view().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let is_detail = shell.detail_open.get();
        let tab = shell.active_tab.get();
        untracked(move || {
            let on_open: OpenDetailCallback =
                Rc::new(move |id, ep, pos| shell.open_detail(id, ep, pos));
            if is_detail {
                let on_back: BackCallback = Rc::new(move || shell.close_detail());
                return detail_page(
                    shell.store,
                    move || shell.reload_nonce.get(),
                    shell.detail_resume_pos,
                    shell.mobile_detail_tab,
                    on_back,
                )
                .into_element();
            }

            match tab {
                NavTab::Discover => discover_page(shell.store, on_open).into_element(),
                NavTab::Ranks => ranks_page(shell.store, on_open).into_element(),
                NavTab::Search => search_page(shell.store, on_open).into_element(),
                NavTab::History => {
                    let on_go: GoDiscoverCallback =
                        Rc::new(move || shell.select_tab(NavTab::Discover));
                    history_page(shell.store, on_open, on_go).into_element()
                }
            }
        })
    }))
}

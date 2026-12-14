//! Tag-combination inclusion dislike sheet allowing 1..N tag selection from a target drama.

use hg_client_entities::store::LibraryStore;
use hg_client_shared::ui::controls::{ButtonVariant, ControlSize, glass_button};
use hg_client_shared::ui::motion::INSTANT_MS;
use hg_client_shared::ui::surfaces::glass_sheet;
use hg_client_shared::ui::tokens::{RADIUS_MD, current_theme};
use hg_contracts_catalog::DramaCard;
use nsh_core::prelude::*;

/// Renders the Liquid Glass sheet for creating an inclusion-based tag combination dislike filter.
pub fn tag_combo_dislike_sheet(store: LibraryStore) -> impl IntoElement {
    let open = signal(false);
    let selected_tags = signal(Vec::<String>::new());
    let target_signal = store.tag_filter_target;

    effect(move || {
        let has_target = target_signal.with(Option::is_some);
        if has_target {
            selected_tags.set(Vec::new());
            open.set(true);
        } else if open.get_untracked() {
            open.set(false);
        }
    });

    effect(move || {
        if !open.get() && target_signal.with_untracked(Option::is_some) {
            target_signal.set(None);
        }
    });

    let body = dynamic(move || {
        let Some(card) = target_signal.get() else {
            return view().into_element();
        };
        sheet_body(&card, selected_tags, store.clone(), open).into_element()
    });

    glass_sheet(open, "按标签组合屏蔽", body)
}

fn sheet_body(
    card: &DramaCard,
    selected_tags: Signal<Vec<String>>,
    store: LibraryStore,
    open: Signal<bool>,
) -> impl IntoElement {
    let subtitle = format!("来自《{}》，选择 1 个或多个标签：", card.title);
    let has_tags = !card.tags.is_empty();
    let tags_grid = tag_chips_grid(&card.tags, selected_tags);

    let confirm_store = store.clone();
    let cancel_store = store;

    view()
        .w_full()
        .gap_4()
        .child(
            text(subtitle)
                .text_sm()
                .text_color(move || current_theme().muted_foreground),
        )
        .when(has_tags, |v| v.child(tags_grid))
        .when(!has_tags, |v| {
            v.child(
                text("该剧集暂无可用标签")
                    .text_sm()
                    .text_color(move || current_theme().muted_foreground),
            )
        })
        .child(
            text(move || {
                selected_tags.with(|list| {
                    if list.is_empty() {
                        "请选择至少一个标签，将隐藏同时包含所选全部标签的剧集。".to_owned()
                    } else {
                        format!("将隐藏同时包含「{}」的剧集", list.join(" + "))
                    }
                })
            })
            .text_xs()
            .text_color(move || current_theme().muted_foreground),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_end()
                .gap_2()
                .child(glass_button(
                    "取消",
                    ButtonVariant::Ghost,
                    ControlSize::Md,
                    move || {
                        open.set(false);
                        cancel_store.close_tag_filter();
                    },
                ))
                .child(glass_button(
                    "确认屏蔽",
                    ButtonVariant::Primary,
                    ControlSize::Md,
                    move || {
                        let chosen = selected_tags.get();
                        if !chosen.is_empty() {
                            confirm_store.dislike_tag_combo(chosen);
                            open.set(false);
                        }
                    },
                )),
        )
}

fn tag_chips_grid(tags: &[String], selected_tags: Signal<Vec<String>>) -> impl IntoElement {
    let mut row = view().w_full().flex_row().flex_wrap().gap_2();
    for tag in tags {
        let tag_label = tag.clone();
        let tag_for_check = tag.clone();
        let tag_for_fg = tag.clone();
        let tag_for_border = tag.clone();
        let tag_for_toggle = tag.clone();
        let chip_h = if is_desktop() { 32.0 } else { 44.0 };

        row = row.child(
            view()
                .min_h(px(chip_h))
                .px_3()
                .py_1()
                .rounded(px(RADIUS_MD))
                .items_center()
                .justify_center()
                .border_1()
                .transition_colors()
                .duration(INSTANT_MS)
                .ease_out()
                .bg(move || {
                    let active = selected_tags.with(|list| list.contains(&tag_for_check));
                    if active {
                        current_theme().primary
                    } else {
                        current_theme().muted
                    }
                })
                .border_color(move || {
                    let active = selected_tags.with(|list| list.contains(&tag_for_border));
                    if active {
                        current_theme().primary
                    } else {
                        current_theme().border
                    }
                })
                .on_press(move || {
                    toggle_tag(selected_tags, &tag_for_toggle);
                })
                .child(
                    text(tag_label)
                        .text_sm()
                        .font_weight(FontWeight(500))
                        .text_color(move || {
                            let active = selected_tags.with(|list| list.contains(&tag_for_fg));
                            if active {
                                current_theme().primary_foreground
                            } else {
                                current_theme().foreground
                            }
                        }),
                ),
        );
    }
    row
}

fn toggle_tag(selected_tags: Signal<Vec<String>>, tag: &str) {
    selected_tags.update(|list| {
        if let Some(pos) = list.iter().position(|item| item == tag) {
            list.remove(pos);
        } else {
            list.push(tag.to_owned());
        }
    });
}

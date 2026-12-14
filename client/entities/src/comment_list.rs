//! Episode-isolated read-only comment list entity with pinned badges and nested replies.

use hg_client_shared::ui::controls::{ButtonVariant, ControlSize, glass_button};
use hg_client_shared::ui::states::{empty_state_view, error_state_view};
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge, grouped_card};
use hg_client_shared::ui::tokens::{RADIUS_SM, current_theme};
use hg_contracts_catalog::{CommentItem, CommentReply};
use nsh_core::prelude::*;

/// Renders episode-isolated read-only comments with loading, error, empty, and nested reply states.
pub fn comment_list_view(
    ep_num: u32,
    comments: &[CommentItem],
    loading: bool,
    error: Option<&str>,
    on_retry: impl Fn() + 'static,
    on_expand_replies: impl Fn(i64) + Clone + 'static,
) -> impl IntoElement {
    let header_title = format!("第 {ep_num} 集评论");
    let count_label = format!("{} 条", comments.len());

    let body = if loading && comments.is_empty() {
        loading_comments_placeholder().into_element()
    } else if let Some(err_msg) = error {
        error_state_view(err_msg.to_owned(), true, on_retry).into_element()
    } else if comments.is_empty() {
        empty_state_view("本集暂无评论", "切换其他分集或稍后再来看", None, || {}).into_element()
    } else {
        comment_items_column(comments, on_expand_replies).into_element()
    };

    view()
        .w_full()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(header_title)
                        .text_base()
                        .font_weight(FontWeight(600))
                        .text_color(move || current_theme().foreground),
                )
                .child(
                    text(count_label)
                        .text_xs()
                        .font_family("monospace")
                        .text_color(move || current_theme().muted_foreground),
                ),
        )
        .child(body)
}

fn loading_comments_placeholder() -> impl IntoElement {
    let pulse = !reduce_motion();
    let mut col = view().w_full().gap_3();
    for _ in 0..3 {
        col = col.child(
            view()
                .w_full()
                .h(px(72.0))
                .rounded(px(RADIUS_SM))
                .bg(move || current_theme().muted)
                .when(pulse, Styled::animate_pulse),
        );
    }
    col
}

fn comment_items_column(
    comments: &[CommentItem],
    on_expand_replies: impl Fn(i64) + Clone + 'static,
) -> impl IntoElement {
    let mut col = view().w_full().gap_3();
    for item in comments {
        col = col.child(comment_row(item, on_expand_replies.clone()));
    }
    col
}

fn comment_row(item: &CommentItem, on_expand_replies: impl Fn(i64) + 'static) -> impl IntoElement {
    let comment_id = item.id;
    let nickname = item.nickname.clone();
    let content = item.content.clone();
    let meta = format_comment_meta(&item.time_label, &item.ip_region);
    let likes = format!("赞 {}", item.like_count);
    let is_pinned = item.is_pinned;
    let has_more_replies = item.reply_count > item.replies.len() as u64;
    let expand_label = format!("查看全部 {} 条回复", item.reply_count);
    let replies = item.replies.clone();

    grouped_card(
        view()
            .w_full()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text(nickname)
                                    .text_sm()
                                    .font_weight(FontWeight(600))
                                    .text_color(move || current_theme().foreground),
                            )
                            .when(is_pinned, |row| {
                                row.child(glass_badge("置顶", BadgeTone::Hot))
                            }),
                    )
                    .child(
                        text(likes)
                            .text_xs()
                            .font_family("monospace")
                            .text_color(move || current_theme().muted_foreground),
                    ),
            )
            .child(
                text(content)
                    .text_sm()
                    .text_color(move || current_theme().foreground),
            )
            .child(
                text(meta)
                    .text_xs()
                    .text_color(move || current_theme().muted_foreground),
            )
            .when(!replies.is_empty(), |col| col.child(replies_list(&replies)))
            .when(has_more_replies, |col| {
                col.child(view().flex_row().child(glass_button(
                    expand_label,
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    move || on_expand_replies(comment_id),
                )))
            }),
    )
}

fn replies_list(replies: &[CommentReply]) -> impl IntoElement {
    let mut box_col = view()
        .w_full()
        .mt_1()
        .p_3()
        .gap_2()
        .rounded(px(RADIUS_SM))
        .bg(move || current_theme().muted);

    for reply in replies {
        let author = match &reply.reply_to_nickname {
            Some(target) if !target.is_empty() => format!("{} 回复 {}", reply.nickname, target),
            _ => reply.nickname.clone(),
        };
        let content = reply.content.clone();
        let meta = format_comment_meta(&reply.time_label, &reply.ip_region);
        let likes = format!("赞 {}", reply.like_count);

        box_col = box_col.child(
            view()
                .w_full()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text(author)
                                .text_xs()
                                .font_weight(FontWeight(600))
                                .text_color(move || current_theme().foreground),
                        )
                        .child(
                            text(likes)
                                .text_xs()
                                .font_family("monospace")
                                .text_color(move || current_theme().muted_foreground),
                        ),
                )
                .child(
                    text(content)
                        .text_xs()
                        .text_color(move || current_theme().foreground),
                )
                .child(
                    text(meta)
                        .text_xs()
                        .text_color(move || current_theme().muted_foreground),
                ),
        );
    }

    box_col
}

fn format_comment_meta(time_label: &str, ip_region: &str) -> String {
    if ip_region.is_empty() {
        time_label.to_owned()
    } else if time_label.is_empty() {
        format!("IP 属地：{ip_region}")
    } else {
        format!("{time_label} · IP 属地：{ip_region}")
    }
}

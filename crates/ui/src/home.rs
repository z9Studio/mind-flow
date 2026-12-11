//! Home dashboard: start a map, open a file, and jump back into recent maps.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use app_core::RecentFile;
use gpui::component::{Icon, IconName, Sizable as _};
use gpui::prelude::*;
use gpui::{Context, SharedString, Stateful, div, px};
use rust_i18n::t;

use crate::studio::{ACCENT, hex, line, muted, panel, raised, text};
use crate::workspace_view::{ActiveSection, WorkspaceView};

/// Current Unix time in seconds (0 if the clock is before 1970).
pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// "just now", "5 min ago", "3 h ago", "2 d ago".
fn ago(opened: i64) -> String {
    let s = (now_secs() - opened).max(0);
    match s {
        0..=59 => t!("home.just_now").into_owned(),
        60..=3599 => t!("home.min_ago", n = s / 60).into_owned(),
        3600..=86_399 => t!("home.hour_ago", n = s / 3600).into_owned(),
        _ => t!("home.day_ago", n = s / 86_400).into_owned(),
    }
}

fn action_card(
    id: &'static str,
    icon: IconName,
    title: String,
    hint: String,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded_xl()
        .cursor_pointer()
        .border_1()
        .border_color(line())
        .bg(panel())
        .hover(|s| s.border_color(hex(ACCENT)).bg(raised()))
        .child(
            div()
                .size(px(36.0))
                .rounded_lg()
                .flex()
                .items_center()
                .justify_center()
                .bg(hex(ACCENT).opacity(0.18))
                .text_color(hex(ACCENT))
                .child(Icon::new(icon)),
        )
        .child(div().text_color(text()).child(title))
        .child(div().text_xs().text_color(muted()).child(hint))
}

impl WorkspaceView {
    /// Records a file in the recent list (newest first) and persists it.
    pub(crate) fn remember(&mut self, path: &std::path::Path, topics: usize) {
        let title = path.file_stem().map_or_else(
            || t!("map.untitled").into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        self.config.touch_recent(RecentFile {
            path: path.to_string_lossy().into_owned(),
            title,
            topics,
            opened: now_secs(),
        });
        self.save_config_async();
    }

    pub(crate) fn open_recent(&mut self, path: &str, cx: &mut Context<'_, Self>) {
        let path = PathBuf::from(path);
        if !path.exists() {
            // Deleted or moved since it was listed: drop the stale entry instead of failing forever.
            self.config.recent.retain(|r| Path::new(&r.path) != path);
            self.save_config_async();
            cx.notify();
            return;
        }
        if self.map_view.update(cx, |v, cx| v.open_path(path, cx)) {
            self.set_section(ActiveSection::Map, cx);
        }
    }

    pub(crate) fn render_home(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let new = cx.listener(|this, _, _, cx| {
            if this
                .map_view
                .update(cx, super::mindmap_view::MindMapView::new_map)
            {
                this.set_section(ActiveSection::Map, cx);
            }
        });
        let open = cx.listener(|this, _, _, cx| {
            this.map_view
                .update(cx, super::mindmap_view::MindMapView::open);
            this.set_section(ActiveSection::Map, cx);
        });
        let templates: Vec<_> = app_core::TEMPLATES
            .iter()
            .map(|&(id, root, branches)| {
                div()
                    .id(SharedString::from(format!("tpl-{id}")))
                    .flex_1()
                    .p_3()
                    .rounded_xl()
                    .cursor_pointer()
                    .border_1()
                    .border_color(line())
                    .bg(panel())
                    .hover(|s| s.border_color(hex(ACCENT)).bg(raised()))
                    .child(div().text_color(text()).child(root))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted())
                            .child(branches.iter().map(|b| b.0).collect::<Vec<_>>().join(" · ")),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this
                            .map_view
                            .update(cx, |v, cx| v.new_from_template(id, cx))
                        {
                            this.set_section(ActiveSection::Map, cx);
                        }
                    }))
            })
            .collect();
        let rows: Vec<_> = self
            .config
            .recent
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let path = r.path.clone();
                div()
                    .id(("recent", i))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .cursor_pointer()
                    .hover(|s| s.bg(raised()))
                    .child(Icon::new(IconName::Network).small().text_color(hex(ACCENT)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_color(text()).truncate().child(r.title.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted())
                                    .truncate()
                                    .child(SharedString::from(r.path.clone())),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted())
                            .child(t!("home.topics", n = r.topics).into_owned()),
                    )
                    .child(div().text_xs().text_color(muted()).child(ago(r.opened)))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_recent(&path, cx)))
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .p_8()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .text_color(text())
                            .child(t!("home.title").into_owned()),
                    )
                    .child(
                        div()
                            .text_color(muted())
                            .child(t!("home.subtitle").into_owned()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        action_card(
                            "home-new",
                            IconName::Plus,
                            t!("home.new").into_owned(),
                            t!("home.new_hint").into_owned(),
                        )
                        .on_click(new),
                    )
                    .child(
                        action_card(
                            "home-open",
                            IconName::FolderOpen,
                            t!("home.open").into_owned(),
                            t!("home.open_hint").into_owned(),
                        )
                        .on_click(open),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_color(text())
                            .child(t!("home.templates").into_owned()),
                    )
                    .child(div().flex().gap_3().children(templates)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_color(text())
                            .child(t!("home.recent").into_owned()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded_xl()
                            .border_1()
                            .border_color(line())
                            .bg(panel())
                            .p_1()
                            .when(empty, |d| {
                                d.child(
                                    div()
                                        .p_6()
                                        .text_sm()
                                        .text_color(muted())
                                        .child(t!("home.empty").into_owned()),
                                )
                            })
                            .children(rows),
                    ),
            )
    }
}

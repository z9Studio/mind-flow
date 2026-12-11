//! Application chrome around the editor: title bar, view switcher header and workspace sidebar.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Icon, IconName, Sizable as _, TitleBar};
use gpui::prelude::*;
use gpui::{Context, Div, SharedString, Stateful, div, px};
use rust_i18n::t;

use crate::mindmap_view::ViewMode;
use crate::studio::{ACCENT, AMBER, GREEN, bg, hex, line, muted, panel, raised, text};
use crate::workspace_view::{ActiveSection, WorkspaceView};

fn tab(id: &'static str, icon: Icon, label: String, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_1p5()
        .px_3()
        .py_1()
        .rounded_lg()
        .cursor_pointer()
        .text_sm()
        .text_color(if active { text() } else { muted() })
        .when(active, |d| {
            d.bg(hex(ACCENT).opacity(0.18))
                .border_1()
                .border_color(hex(ACCENT).opacity(0.5))
        })
        .when(!active, |d| d.hover(|s| s.bg(text().opacity(0.06))))
        .child(icon.small())
        .child(label)
}

fn nav_item(
    id: impl Into<gpui::ElementId>,
    icon: IconName,
    label: String,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .cursor_pointer()
        .text_sm()
        .text_color(if active { text() } else { muted() })
        .when(active, |d| d.bg(text().opacity(0.08)))
        .hover(|s| s.bg(text().opacity(0.05)))
        .child(Icon::new(icon).small())
        .child(label)
}

/// Small uppercase-ish section label in the sidebar.
fn section_label(label: String) -> Div {
    div()
        .px_3()
        .pt_3()
        .pb_1()
        .text_xs()
        .text_color(muted())
        .child(label)
}

/// A coloured dot followed by a label: the save-state badge and the status-bar items.
fn dot_label(color: gpui::Hsla, label: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(div().size(px(7.0)).rounded_full().bg(color))
        .child(label)
}

impl WorkspaceView {
    pub(crate) fn title_bar(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        TitleBar::new().bg(bg()).border_color(line()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .pr_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_lg()
                        .bg(raised())
                        .border_1()
                        .border_color(line())
                        .text_sm()
                        .text_color(text())
                        .child(Icon::new(IconName::Network).small().text_color(hex(ACCENT)))
                        .child(t!("app.title").into_owned()),
                )
                .child(
                    div()
                        .id("search-box")
                        .flex()
                        .items_center()
                        .gap_2()
                        .w(px(360.0))
                        .px_3()
                        .py_1()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(raised())
                        .border_1()
                        .border_color(line())
                        .text_sm()
                        .text_color(muted())
                        .child(Icon::new(IconName::Search).small())
                        .child(div().flex_1().child(t!("studio.search").into_owned()))
                        .child(div().text_xs().child("Ctrl/Cmd K"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.toggle_palette(window, cx)),
                        ),
                ),
        )
    }

    pub(crate) fn header(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let map = self.map_view.read(cx);
        let (name, dirty, mode) = (map.title(), map.is_dirty(), map.mode());
        let save_badge = if dirty {
            dot_label(hex(AMBER), t!("studio.unsaved").into_owned())
        } else {
            dot_label(hex(GREEN), t!("studio.saved").into_owned())
        };
        let on_map = self.section == ActiveSection::Map;
        let set = |m: ViewMode| {
            cx.listener(move |this, _, _, cx| this.map_view.update(cx, |v, cx| v.set_mode(m, cx)))
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_5()
            .h(px(56.0))
            .flex_none()
            .border_b_1()
            .border_color(line())
            .bg(bg())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().text_color(text()).child(name.clone()))
                            .when(on_map, |d| {
                                d.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_full()
                                        .text_size(px(10.0))
                                        .text_color(muted())
                                        .bg(raised())
                                        .border_1()
                                        .border_color(line())
                                        .child(save_badge),
                                )
                            }),
                    )
                    .child(div().text_xs().text_color(muted()).child(format!(
                        "{} / {} / {name}",
                        t!("studio.workspace"),
                        t!("studio.nav_maps")
                    ))),
            )
            .when(on_map, |d| {
                d.child(
                    div()
                        .flex()
                        .gap_1()
                        .p_1()
                        .rounded_xl()
                        .bg(raised())
                        .border_1()
                        .border_color(line())
                        .child(
                            tab(
                                "tab-canvas",
                                Icon::new(IconName::LayoutDashboard),
                                t!("studio.tab_canvas").into_owned(),
                                mode == ViewMode::Canvas,
                            )
                            .on_click(set(ViewMode::Canvas)),
                        )
                        .child(
                            tab(
                                "tab-outline",
                                Icon::new(IconName::Menu),
                                t!("studio.tab_outline").into_owned(),
                                mode == ViewMode::Outline,
                            )
                            .on_click(set(ViewMode::Outline)),
                        )
                        .child(
                            tab(
                                "tab-split",
                                Icon::new(IconName::PanelLeft),
                                t!("studio.tab_split").into_owned(),
                                mode == ViewMode::Split,
                            )
                            .on_click(set(ViewMode::Split)),
                        )
                        .child(
                            tab(
                                "tab-timeline",
                                crate::studio::asset_icon("calendar-days"),
                                t!("studio.tab_timeline").into_owned(),
                                mode == ViewMode::Timeline,
                            )
                            .on_click(set(ViewMode::Timeline)),
                        )
                        .child(
                            tab(
                                "tab-present",
                                Icon::new(IconName::Play),
                                t!("studio.tab_present").into_owned(),
                                mode == ViewMode::Present,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.map_view
                                        .update(cx, |v, cx| v.start_present(window, cx));
                                },
                            )),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("h-theme")
                            .ghost()
                            .small()
                            .icon(IconName::Sun)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
                    )
                    .child(
                        Button::new("h-open")
                            .ghost()
                            .small()
                            .label(t!("studio.open").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.map_view
                                    .update(cx, super::mindmap_view::MindMapView::open);
                            })),
                    )
                    .child(
                        Button::new("h-save")
                            .ghost()
                            .small()
                            .label(t!("studio.save").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.map_view.update(cx, |v, cx| v.save(false, false, cx));
                            })),
                    )
                    .child(
                        Button::new("h-export")
                            .outline()
                            .small()
                            .label(t!("studio.export").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.map_view.update(cx, |v, cx| v.save(true, true, cx));
                            })),
                    )
                    .child(
                        Button::new("h-present")
                            .primary()
                            .small()
                            .icon(IconName::Play)
                            .label(t!("studio.present").into_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.map_view
                                    .update(cx, |v, cx| v.start_present(window, cx));
                            })),
                    ),
            )
    }

    pub(crate) fn sidebar(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let go = |s: ActiveSection| cx.listener(move |this, _, _, cx| this.set_section(s, cx));
        let hint = |key: &str| {
            div()
                .text_xs()
                .text_color(muted())
                .child(t!(key).into_owned())
        };
        let recent: Vec<(String, String, usize)> = self
            .config
            .recent
            .iter()
            .take(5)
            .map(|r| (r.path.clone(), r.title.clone(), r.topics))
            .collect();
        let tags: Vec<(String, usize)> = self
            .map_view
            .read(cx)
            .editor
            .map()
            .tag_counts()
            .into_iter()
            .take(10)
            .collect();
        let recent_rows: Vec<_> = recent
            .into_iter()
            .map(|(path, title, topics)| {
                let open = path.clone();
                nav_item(
                    SharedString::from(format!("recent-{path}")),
                    IconName::File,
                    title,
                    false,
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_end()
                        .text_xs()
                        .child(topics.to_string()),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_recent(&open, cx)))
            })
            .collect();
        let tag_chips: Vec<_> = tags
            .into_iter()
            .map(|(tag, n)| {
                let pick = tag.clone();
                div()
                    .id(SharedString::from(format!("tag-{tag}")))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded_full()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(hex(ACCENT))
                    .bg(hex(ACCENT).opacity(0.12))
                    .border_1()
                    .border_color(hex(ACCENT).opacity(0.35))
                    .hover(|s| s.bg(hex(ACCENT).opacity(0.22)))
                    .child(format!("#{tag}"))
                    .child(div().text_color(muted()).child(n.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_section(ActiveSection::Map, cx);
                        this.map_view.update(cx, |v, cx| v.select_tag(&pick, cx));
                    }))
            })
            .collect();
        div()
            .w(px(232.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(panel())
            .border_r_1()
            .border_color(line())
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(muted())
                            .child(t!("studio.project").into_owned()),
                    )
                    .child(
                        nav_item(
                            "nav-home",
                            IconName::LayoutDashboard,
                            t!("studio.nav_home").into_owned(),
                            self.section == ActiveSection::Home,
                        )
                        .on_click(go(ActiveSection::Home)),
                    )
                    .child(
                        nav_item(
                            "nav-map",
                            IconName::Network,
                            t!("studio.nav_maps").into_owned(),
                            self.section == ActiveSection::Map,
                        )
                        .on_click(go(ActiveSection::Map)),
                    )
                    .child(
                        nav_item(
                            "nav-notes",
                            IconName::File,
                            t!("studio.nav_notes").into_owned(),
                            self.section == ActiveSection::Notes,
                        )
                        .on_click(go(ActiveSection::Notes)),
                    )
                    .child(
                        nav_item(
                            "nav-settings",
                            IconName::Settings,
                            t!("studio.nav_settings").into_owned(),
                            self.section == ActiveSection::Settings,
                        )
                        .on_click(go(ActiveSection::Settings)),
                    )
                    .child(section_label(t!("studio.recent").into_owned()))
                    .when(recent_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .px_3()
                                .text_xs()
                                .text_color(muted())
                                .child(t!("studio.no_recent").into_owned()),
                        )
                    })
                    .children(recent_rows)
                    .child(section_label(t!("studio.tags").into_owned()))
                    .when(tag_chips.is_empty(), |d| {
                        d.child(
                            div()
                                .px_3()
                                .text_xs()
                                .text_color(muted())
                                .child(t!("studio.no_tags").into_owned()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .px_3()
                            .children(tag_chips),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded_xl()
                    .bg(raised())
                    .border_1()
                    .border_color(line())
                    .child(
                        div()
                            .text_xs()
                            .text_color(text())
                            .child(t!("studio.shortcuts").into_owned()),
                    )
                    .child(hint("studio.sc_child"))
                    .child(hint("studio.sc_sibling"))
                    .child(hint("studio.sc_rename"))
                    .child(hint("studio.sc_fold"))
                    .child(hint("studio.sc_hand"))
                    .child(hint("studio.sc_palette")),
            )
    }

    /// Bottom bar of the editor: topic count, key hint and save state.
    pub(crate) fn status_bar(&self, cx: &mut Context<'_, Self>) -> Option<impl IntoElement> {
        if self.section != ActiveSection::Map {
            return None;
        }
        let map = self.map_view.read(cx);
        let (count, dirty, message) = (map.topic_count(), map.is_dirty(), map.status_text());
        let state = if dirty {
            dot_label(hex(AMBER), t!("studio.unsaved").into_owned())
        } else {
            dot_label(hex(GREEN), t!("studio.saved").into_owned())
        };
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_none()
                .h(px(28.0))
                .px_4()
                .border_t_1()
                .border_color(line())
                .bg(panel())
                .text_size(px(11.0))
                .text_color(muted())
                .child(dot_label(
                    hex(ACCENT),
                    t!("studio.topics", count = count).into_owned(),
                ))
                .child(t!("studio.hint").into_owned())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .children(message)
                        .child(state),
                ),
        )
    }
}

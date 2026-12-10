//! Application chrome around the editor: title bar, view switcher header and workspace sidebar.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Icon, IconName, Sizable as _, TitleBar};
use gpui::prelude::*;
use gpui::{Context, Div, Stateful, div, px};
use rust_i18n::t;

use crate::mindmap_view::ViewMode;
use crate::studio::{ACCENT, bg, hex, line, muted, panel, raised, text};
use crate::workspace_view::{ActiveSection, WorkspaceView};

fn tab(id: &'static str, icon: IconName, label: String, active: bool) -> Stateful<Div> {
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
        .child(Icon::new(icon).small())
        .child(label)
}

fn nav_item(id: &'static str, icon: IconName, label: String, active: bool) -> Stateful<Div> {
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
                            .text_sm()
                            .text_color(text())
                            .child(format!("{name}{}", if dirty { " •" } else { "" })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted())
                            .child(format!("{} / {name}", t!("studio.workspace"))),
                    ),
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
                                IconName::LayoutDashboard,
                                t!("studio.tab_canvas").into_owned(),
                                mode == ViewMode::Canvas,
                            )
                            .on_click(set(ViewMode::Canvas)),
                        )
                        .child(
                            tab(
                                "tab-outline",
                                IconName::Menu,
                                t!("studio.tab_outline").into_owned(),
                                mode == ViewMode::Outline,
                            )
                            .on_click(set(ViewMode::Outline)),
                        )
                        .child(
                            tab(
                                "tab-split",
                                IconName::PanelLeft,
                                t!("studio.tab_split").into_owned(),
                                mode == ViewMode::Split,
                            )
                            .on_click(set(ViewMode::Split)),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("h-present")
                            .ghost()
                            .small()
                            .icon(IconName::Play)
                            .label(t!("studio.present").into_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.map_view
                                    .update(cx, |v, cx| v.start_present(window, cx));
                            })),
                    )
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
                            .primary()
                            .small()
                            .label(t!("studio.export").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.map_view.update(cx, |v, cx| v.save(true, true, cx));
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
        div()
            .w(px(232.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .justify_between()
            .p_3()
            .bg(panel())
            .border_r_1()
            .border_color(line())
            .child(
                div()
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
                    .child(hint("studio.sc_palette")),
            )
    }
}

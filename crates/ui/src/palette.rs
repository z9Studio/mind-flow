//! Command palette (Ctrl/Cmd+K): actions, views, style and a jump-to-topic list, filtered by
//! gpui-component's `Command`.

use app_core::{MindMap, TopicId};
use gpui::component::IconName;
use gpui::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui::prelude::*;
use gpui::{Context, Entity, Window, div, px};
use rust_i18n::t;

use crate::mindmap_commands::MapCmd;
use crate::mindmap_view::ViewMode;
use crate::studio::bg;
use crate::workspace_view::{ActiveSection, WorkspaceView};

/// Cap on topics offered for jumping, so the palette stays instant on huge maps.
const MAX_TOPIC_ITEMS: usize = 400;

#[derive(Clone, Copy)]
pub(crate) enum Cmd {
    View(ViewMode),
    Section(ActiveSection),
    Map(MapCmd),
    ToggleTheme,
    Template(&'static str),
}

type Entry = (Cmd, String, IconName);

fn groups(map: &MindMap) -> Vec<(String, Vec<Entry>)> {
    let m = |c, key: &str, icon| (Cmd::Map(c), t!(key).into_owned(), icon);
    let colors = (0u8..6).map(|i| {
        let key = format!("colors.c{i}");
        let name = t!(&key).into_owned();
        (
            Cmd::Map(MapCmd::Color(i)),
            t!("palette.color", name = name).into_owned(),
            IconName::Palette,
        )
    });
    let priorities = (0u8..4).map(|n| {
        (
            Cmd::Map(MapCmd::Priority(Some(n))),
            t!("palette.priority", n = n).into_owned(),
            IconName::Star,
        )
    });
    let topics = map
        .visible()
        .into_iter()
        .take(MAX_TOPIC_ITEMS)
        .filter_map(|(id, _): (TopicId, usize)| {
            Some((
                Cmd::Map(MapCmd::Goto(id)),
                map.get(id)?.title.clone(),
                IconName::Network,
            ))
        })
        .collect();
    vec![
        (
            t!("palette.actions").into_owned(),
            vec![
                m(MapCmd::AddChild, "palette.add_child", IconName::Plus),
                m(MapCmd::AddSibling, "palette.add_sibling", IconName::Plus),
                m(MapCmd::Delete, "palette.delete", IconName::Delete),
                m(MapCmd::Fold, "palette.fold", IconName::ChevronsUpDown),
                m(MapCmd::Undo, "palette.undo", IconName::Undo2),
                m(MapCmd::Redo, "palette.redo", IconName::Redo2),
            ],
        ),
        (
            t!("palette.view").into_owned(),
            vec![
                (
                    Cmd::View(ViewMode::Canvas),
                    t!("palette.canvas").into_owned(),
                    IconName::LayoutDashboard,
                ),
                (
                    Cmd::View(ViewMode::Outline),
                    t!("palette.outline").into_owned(),
                    IconName::Menu,
                ),
                (
                    Cmd::View(ViewMode::Split),
                    t!("palette.split").into_owned(),
                    IconName::PanelLeft,
                ),
                (
                    Cmd::View(ViewMode::Timeline),
                    t!("palette.timeline").into_owned(),
                    IconName::Menu,
                ),
                m(MapCmd::Present, "palette.present", IconName::Play),
                m(MapCmd::Fit, "palette.fit", IconName::Maximize),
                m(MapCmd::ZoomIn, "palette.zoom_in", IconName::Plus),
                m(MapCmd::ZoomOut, "palette.zoom_out", IconName::Minus),
                (
                    Cmd::Section(ActiveSection::Home),
                    t!("studio.nav_home").into_owned(),
                    IconName::LayoutDashboard,
                ),
                (
                    Cmd::Section(ActiveSection::Map),
                    t!("palette.maps").into_owned(),
                    IconName::Network,
                ),
                (
                    Cmd::Section(ActiveSection::Notes),
                    t!("palette.notes").into_owned(),
                    IconName::File,
                ),
                (
                    Cmd::Section(ActiveSection::Settings),
                    t!("palette.settings").into_owned(),
                    IconName::Settings,
                ),
                (
                    Cmd::Template("blueprint"),
                    t!("palette.template_blueprint").into_owned(),
                    IconName::Network,
                ),
                (
                    Cmd::ToggleTheme,
                    t!("palette.theme").into_owned(),
                    IconName::Sun,
                ),
            ],
        ),
        (
            t!("palette.file").into_owned(),
            vec![
                m(MapCmd::Save, "palette.save", IconName::Folder),
                m(MapCmd::SaveAs, "palette.save_as", IconName::Folder),
                m(MapCmd::Open, "palette.open", IconName::FolderOpen),
                m(MapCmd::Export, "palette.export", IconName::ExternalLink),
            ],
        ),
        (
            t!("palette.style").into_owned(),
            colors
                .chain(priorities)
                .chain([m(
                    MapCmd::Priority(None),
                    "palette.priority_clear",
                    IconName::Star,
                )])
                .collect(),
        ),
        (t!("palette.topics").into_owned(), topics),
    ]
}

impl WorkspaceView {
    pub(crate) fn run_command(
        &mut self,
        cmd: Cmd,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.close_palette(cx);
        match cmd {
            Cmd::View(mode) => {
                self.set_section(ActiveSection::Map, cx);
                self.map_view.update(cx, |m, cx| m.set_mode(mode, cx));
            }
            Cmd::Section(s) => self.set_section(s, cx),
            Cmd::ToggleTheme => self.toggle_theme(cx),
            Cmd::Template(id) => {
                if self
                    .map_view
                    .update(cx, |v, cx| v.new_from_template(id, cx))
                {
                    self.set_section(ActiveSection::Map, cx);
                }
            }
            Cmd::Map(c) => {
                self.set_section(ActiveSection::Map, cx);
                self.map_view.update(cx, |m, cx| m.run(c, window, cx));
            }
        }
    }

    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.palette.take().is_none() {
            let state: Entity<CommandState> = cx.new(|cx| CommandState::new(window, cx));
            state.update(cx, |s, cx| s.focus(window, cx));
            self.palette = Some(state);
        }
        cx.notify();
    }

    pub(crate) fn render_palette(&self, cx: &mut Context<'_, Self>) -> Option<impl IntoElement> {
        let state = self.palette.as_ref()?;
        let data = groups(self.map_view.read(cx).editor.map());
        let layout: Vec<Vec<Cmd>> = data
            .iter()
            .map(|(_, g)| g.iter().map(|e| e.0).collect())
            .collect();
        let this = cx.entity();
        let mut command = Command::new(state).placeholder(t!("palette.placeholder").into_owned());
        for (title, entries) in data {
            let items = entries
                .into_iter()
                .map(|(_, label, icon): Entry| CommandItem::new().label(label).icon(icon));
            command = command.group(CommandGroup::new().label(title).items(items));
        }
        let command = command
            .max_h(px(420.0))
            .on_cancel({
                let this = this.clone();
                move |_, cx| this.update(cx, super::workspace_view::WorkspaceView::close_palette)
            })
            .on_confirm(move |path, window, cx| {
                if let Some(&cmd) = layout.get(path.section).and_then(|g| g.get(path.row)) {
                    this.update(cx, |v, cx| v.run_command(cmd, window, cx));
                }
            });
        Some(
            div()
                .id("palette-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .pt(px(96.0))
                .bg(bg().opacity(0.62))
                .on_click(cx.listener(|this, _, _, cx| this.close_palette(cx)))
                .child(
                    div()
                        .id("palette-card")
                        .w(px(560.0))
                        .h(px(500.0))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(command),
                ),
        )
    }
}

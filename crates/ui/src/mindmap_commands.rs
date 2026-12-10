//! Editor commands addressable from the command palette.

use app_core::TopicId;
use gpui::{Context, Window};

use crate::mindmap_view::{Focus, MindMapView};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapCmd {
    AddChild,
    AddSibling,
    Delete,
    Fold,
    Undo,
    Redo,
    Fit,
    ZoomIn,
    ZoomOut,
    Save,
    SaveAs,
    Open,
    Export,
    Color(u8),
    Priority(Option<u8>),
    Goto(TopicId),
    Present,
}

impl MindMapView {
    /// File name shown in the header; "Untitled" for an unsaved map.
    pub(crate) fn title(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or_else(
            || rust_i18n::t!("map.untitled").into_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    pub fn run(&mut self, cmd: MapCmd, window: &mut Window, cx: &mut Context<'_, Self>) {
        match cmd {
            MapCmd::AddChild => self.add_and_rename(true, cx),
            MapCmd::AddSibling => self.add_and_rename(false, cx),
            MapCmd::Delete => Self::report(self.editor.delete_selected()),
            MapCmd::Fold => Self::report(self.editor.toggle_collapse()),
            MapCmd::Undo => {
                let _ = self.editor.undo();
            }
            MapCmd::Redo => {
                let _ = self.editor.redo();
            }
            MapCmd::Fit => self.fit(cx),
            MapCmd::ZoomIn => self.zoom_by(1.2, window, cx),
            MapCmd::ZoomOut => self.zoom_by(1.0 / 1.2, window, cx),
            MapCmd::Save => self.save(false, false, cx),
            MapCmd::SaveAs => self.save(true, false, cx),
            MapCmd::Open => self.open(cx),
            MapCmd::Export => self.save(true, true, cx),
            MapCmd::Color(c) => Self::report(self.editor.set_color(Some(c))),
            MapCmd::Priority(p) => Self::report(self.editor.set_priority(p)),
            MapCmd::Present => self.start_present(window, cx),
            MapCmd::Goto(id) => {
                self.editor.select(id);
                self.layout();
                self.center_on(id, window, cx);
            }
        }
        if !self.renaming {
            self.want_focus = Focus::Map;
        }
        cx.notify();
    }
}

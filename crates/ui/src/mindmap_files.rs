//! Save, open and export for [`MindMapView`]; file I/O runs on the background executor.

use std::path::{Path, PathBuf};
use std::time::Duration;

use app_core::{Editor, MindMap};
use app_infra::{is_xmind, load_map, save_map};
use gpui::{Context, PathPromptOptions};
use rust_i18n::t;

use crate::mindmap_view::{Focus, MapEvent, MindMapView};

impl MindMapView {
    #[must_use]
    pub(crate) fn is_dirty(&self) -> bool {
        self.saved != Some(self.editor.revision())
    }

    /// Shows `message` in the status bar for a few seconds.
    pub(crate) fn say(&mut self, message: String, cx: &mut Context<'_, Self>) {
        self.status = Some(message.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            // A newer message replaces this one; leave that alone.
            let _ = this.update(cx, |view, cx| {
                if view.status.as_ref() == Some(&message) {
                    view.status = None;
                    // The "press again to discard" warning expires with its message.
                    view.confirm_discard = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Cmd+S writes to the current file; with `ask` (Save As, export, or no file yet) it prompts.
    /// Export always prompts and never changes which file the map belongs to.
    pub(crate) fn save(&mut self, ask: bool, export: bool, cx: &mut Context<'_, Self>) {
        if let (false, Some(path)) = (ask, self.path.clone()) {
            self.write(path, cx);
            return;
        }
        let dir = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let dir = dir.or_else(dirs::document_dir).unwrap_or_default();
        let ext = if export { "xmind" } else { "mindflow" };
        let picked = cx.prompt_for_new_path(&dir, Some(&format!("{}.{ext}", t!("map.untitled"))));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut path))) = picked.await else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension(ext);
            }
            let _ = this.update(cx, |view, cx| view.write(path, cx));
        })
        .detach();
    }

    fn write(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let map = self.editor.map().clone();
        let revision = self.editor.revision();
        cx.spawn(async move |this, cx| {
            let target = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { save_map(&target, &map) })
                .await;
            let _ = this.update(cx, |view, cx| match result {
                Ok(()) => {
                    // An .xmind write is an export: keep the native file (if any) as the save target.
                    let message = if is_xmind(&path) {
                        t!("map.exported")
                    } else {
                        view.saved = Some(revision);
                        view.path = Some(path.clone());
                        let topics = view.editor.map().len();
                        cx.emit(MapEvent::Touched {
                            path: path.clone(),
                            topics,
                        });
                        t!("map.saved")
                    };
                    view.say(message.into_owned(), cx);
                }
                Err(err) => view.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    /// With unsaved changes the first call only warns (returns false); repeating it discards them.
    pub(crate) fn discard_ok(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.is_dirty() && !self.confirm_discard {
            self.confirm_discard = true;
            self.say(t!("map.unsaved_warning").into_owned(), cx);
            return false;
        }
        self.confirm_discard = false;
        true
    }

    /// Replaces the map with a fresh one.
    pub(crate) fn new_map(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if !self.discard_ok(cx) {
            return false;
        }
        let map = MindMap::new(&t!("map.central")).or_else(|_| MindMap::new("Central Topic"));
        if let Ok(map) = map {
            self.replace_map(map, None, cx);
        }
        true
    }

    /// Replaces the map with a built-in template. Returns false when unsaved changes blocked it.
    pub(crate) fn new_from_template(&mut self, id: &str, cx: &mut Context<'_, Self>) -> bool {
        if !self.discard_ok(cx) {
            return false;
        }
        if let Some(map) = app_core::build_template(id) {
            self.replace_map(map, None, cx);
        }
        true
    }

    /// Resets everything derived from the old map (layout cache, inspector, camera).
    fn replace_map(&mut self, map: MindMap, path: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        self.editor = Editor::new(map);
        self.cache = None;
        self.inspector.reset();
        self.fit_pending = true;
        self.want_focus = Focus::Map;
        self.saved = Some(0);
        self.path = path;
        cx.notify();
    }

    /// Opens a file chosen in a dialog.
    pub(crate) fn open(&mut self, cx: &mut Context<'_, Self>) {
        if !self.discard_ok(cx) {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            if let Some(path) = paths.into_iter().next() {
                let _ = this.update(cx, |view, cx| view.load(path, cx));
            }
        })
        .detach();
    }

    /// Opens a known path (recent files). Returns false when unsaved changes blocked it.
    pub(crate) fn open_path(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) -> bool {
        if !self.discard_ok(cx) {
            return false;
        }
        self.load(path, cx);
        true
    }

    fn load(&mut self, path: PathBuf, cx: &mut Context<'_, Self>) {
        let revision = self.editor.revision();
        cx.spawn(async move |this, cx| {
            let source = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { load_map(&source) })
                .await;
            let _ = this.update(cx, |view, cx| view.finish_open(&path, revision, result, cx));
        })
        .detach();
    }

    fn finish_open(
        &mut self,
        path: &Path,
        revision: u64,
        result: Result<MindMap, app_core::CoreError>,
        cx: &mut Context<'_, Self>,
    ) {
        // Edits made while the file was loading would be wiped by replacing the map.
        if result.is_ok() && self.editor.revision() != revision {
            self.say(t!("map.changed_while_opening").into_owned(), cx);
            return;
        }
        match result {
            Ok(map) => {
                let topics = map.len();
                // An imported .xmind has no native file yet, so Cmd+S asks where to save instead of
                // overwriting the original with a lossy export.
                let imported = is_xmind(path);
                self.replace_map(map, (!imported).then(|| path.to_path_buf()), cx);
                let key = if imported {
                    "map.imported"
                } else {
                    "map.opened"
                };
                self.say(t!(key).into_owned(), cx);
                cx.emit(MapEvent::Touched {
                    path: path.to_path_buf(),
                    topics,
                });
            }
            Err(err) => self.say(err.to_string(), cx),
        }
    }
}

//! Drag-and-drop of topics: drag a box onto another topic to make it that topic's last child.

use app_core::TopicId;
use gpui::{Context, MouseButton, MouseMoveEvent, Pixels, Point};

use crate::mindmap_view::{MindMapView, NodeDrag};

/// Pointer travel (px) before a press on a topic counts as a drag instead of a click.
const THRESHOLD: f32 = 5.0;

impl MindMapView {
    pub(crate) fn node_drag_start(&mut self, id: TopicId, p: Point<Pixels>) {
        // The central topic cannot be moved.
        if id == self.editor.map().root() {
            return;
        }
        let at = self.local(p);
        self.node_drag = Some(NodeDrag {
            id,
            from: at,
            cur: at,
            moved: false,
        });
    }

    pub(crate) fn node_drag_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        let Some(mut d) = self.node_drag else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.node_drag = None;
            self.drop_target = None;
            return;
        }
        d.cur = self.local(e.position);
        d.moved |= (d.cur.0 - d.from.0).hypot(d.cur.1 - d.from.1) > THRESHOLD;
        self.node_drag = Some(d);
        if d.moved {
            self.drag = None; // never pan while moving a topic
            self.drop_target = self.topic_at(d.cur, d.id);
            cx.notify();
        }
    }

    pub(crate) fn node_drag_end(&mut self, cx: &mut Context<'_, Self>) {
        self.drag = None;
        let (drag, target) = (self.node_drag.take(), self.drop_target.take());
        let Some(d) = drag.filter(|d| d.moved) else {
            return;
        };
        self.suppress_click = true;
        if let Some(parent) = target {
            self.editor.select(d.id);
            Self::report(self.editor.move_selected_under(parent));
        }
        cx.notify();
    }

    /// The topic under a canvas-local point, ignoring the dragged one.
    fn topic_at(&mut self, p: (f32, f32), skip: TopicId) -> Option<TopicId> {
        let (x, y) = self.vp.to_map(p.0, p.1);
        self.layout()
            .nodes
            .iter()
            .find(|n| n.id != skip && x >= n.x && x <= n.x + n.w && y >= n.y && y <= n.y + n.h)
            .map(|n| n.id)
    }
}

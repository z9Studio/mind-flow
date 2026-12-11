//! Pointer interactions on topics: press/select, drag-and-drop re-parenting/reordering of the
//! whole selection, and shift-drag marquee selection.

use std::collections::HashSet;

use app_core::layout::{BADGE_ROW, V_GAP};
use app_core::{DropAt, TopicId};
use gpui::{Context, Modifiers, MouseButton, MouseMoveEvent, Pixels, Point};

use crate::mindmap_view::{MindMapView, NodeDrag};

/// Pointer travel (px) before a press on a topic counts as a drag instead of a click.
const THRESHOLD: f32 = 5.0;

/// Fraction of a box's height (top/bottom) that means "before"/"after" instead of "into".
const EDGE_BAND: f32 = 0.28;

/// Rubber-band selection rectangle in canvas-local pixels.
#[derive(Clone, Copy)]
pub(crate) struct Marquee {
    pub(crate) from: (f32, f32),
    pub(crate) cur: (f32, f32),
}

/// What is being carried while a drag is in progress.
pub(crate) struct Lift {
    /// Selected topics without a selected ancestor: the ones that actually move.
    pub(crate) tops: Vec<TopicId>,
    /// `tops` plus all their descendants: everything that follows the pointer.
    pub(crate) all: HashSet<TopicId>,
    /// Pointer travel since the press, in map units.
    pub(crate) offset: (f32, f32),
}

/// Drop target for a pointer at `r` (0 = top edge, 1 = bottom edge) of a non-root box.
fn band(r: f32, id: TopicId) -> DropAt {
    if r < EDGE_BAND {
        DropAt::Before(id)
    } else if r > 1.0 - EDGE_BAND {
        DropAt::After(id)
    } else {
        DropAt::Into(id)
    }
}

impl MindMapView {
    /// A press on a topic: modifiers edit the selection, a plain press selects it unless it is
    /// already part of a group (so the group can be dragged); then a drag may begin.
    pub(crate) fn node_press(&mut self, id: TopicId, m: Modifiers, p: Point<Pixels>) {
        self.suppress_click = false;
        self.toggled = m.shift || m.platform || m.control;
        if self.toggled {
            self.editor.toggle_select(id);
        } else if !self.editor.is_selected(id) {
            self.editor.select(id);
        }
        // The central topic cannot be moved.
        if id == self.editor.map().root() || !self.editor.is_selected(id) {
            return;
        }
        let at = self.local(p);
        self.node_drag = Some(NodeDrag {
            from: at,
            cur: at,
            moved: false,
        });
    }

    /// The topics carried by the drag in progress, once it has passed the click threshold.
    pub(crate) fn lift(&self) -> Option<Lift> {
        let d = self.node_drag.filter(|d| d.moved)?;
        let map = self.editor.map();
        let tops = map.top_level(&self.editor.selection());
        let mut all = HashSet::new();
        let mut stack = tops.clone();
        while let Some(id) = stack.pop() {
            if all.insert(id) {
                stack.extend(map.get(id).map_or(&[][..], |t| &t.children[..]));
            }
        }
        let z = self.vp.zoom;
        Some(Lift {
            tops,
            all,
            offset: ((d.cur.0 - d.from.0) / z, (d.cur.1 - d.from.1) / z),
        })
    }

    pub(crate) fn node_drag_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        let Some(mut d) = self.node_drag else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.cancel_drag();
            return;
        }
        d.cur = self.local(e.position);
        d.moved |= (d.cur.0 - d.from.0).hypot(d.cur.1 - d.from.1) > THRESHOLD;
        self.node_drag = Some(d);
        if d.moved {
            self.drag = None; // never pan while moving topics
            let carried = self.lift().map_or_else(HashSet::new, |l| l.all);
            self.drop = self.drop_at(d.cur, &carried);
            cx.notify();
        }
    }

    pub(crate) fn cancel_drag(&mut self) {
        self.node_drag = None;
        self.drop = None;
    }

    pub(crate) fn node_drag_end(&mut self, cx: &mut Context<'_, Self>) {
        self.drag = None;
        self.marquee = None;
        let (drag, at) = (self.node_drag.take(), self.drop.take());
        if !drag.is_some_and(|d| d.moved) {
            return;
        }
        self.suppress_click = true;
        if let Some(at) = at {
            Self::report(self.editor.drop_selection(at));
        }
        cx.notify();
    }

    /// Where a drop at canvas-local `p` would land, ignoring the carried topics: the middle of a
    /// box nests, its top/bottom band (and the gap to the next one) places beside it.
    fn drop_at(&mut self, p: (f32, f32), carried: &HashSet<TopicId>) -> Option<DropAt> {
        let (x, y) = self.vp.to_map(p.0, p.1);
        let lay = self.layout();
        let map = self.editor.map();
        let n = lay.nodes.iter().find(|n| {
            let below = if map.has_badges(n.id) {
                BADGE_ROW
            } else {
                V_GAP / 2.0
            };
            !carried.contains(&n.id)
                && x >= n.x
                && x <= n.x + n.w
                && y >= n.y - V_GAP / 2.0
                && y <= n.y + n.h + below
        })?;
        if n.depth == 0 {
            return Some(DropAt::Into(n.id));
        }
        Some(band((y - n.y) / n.h, n.id))
    }

    pub(crate) fn marquee_start(&mut self, p: Point<Pixels>) {
        let at = self.local(p);
        self.marquee = Some(Marquee { from: at, cur: at });
    }

    /// Grows the rubber band and selects every topic it touches.
    pub(crate) fn marquee_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        let Some(mut m) = self.marquee else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.marquee = None;
            return;
        }
        m.cur = self.local(e.position);
        self.marquee = Some(m);
        let (x0, x1) = (m.from.0.min(m.cur.0), m.from.0.max(m.cur.0));
        let (y0, y1) = (m.from.1.min(m.cur.1), m.from.1.max(m.cur.1));
        let (mx0, my0) = self.vp.to_map(x0, y0);
        let (mx1, my1) = self.vp.to_map(x1, y1);
        let lay = self.layout();
        let hit: Vec<TopicId> = lay
            .nodes
            .iter()
            .filter(|n| n.x <= mx1 && n.x + n.w >= mx0 && n.y <= my1 && n.y + n.h >= my0)
            .map(|n| n.id)
            .collect();
        if !hit.is_empty() {
            self.editor.select_many(&hit);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_band_splits_a_box_into_before_into_after() {
        assert_eq!(band(-0.2, 7), DropAt::Before(7));
        assert_eq!(band(0.1, 7), DropAt::Before(7));
        assert_eq!(band(0.5, 7), DropAt::Into(7));
        assert_eq!(band(0.9, 7), DropAt::After(7));
        assert_eq!(band(1.3, 7), DropAt::After(7));
    }
}

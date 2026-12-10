//! Balanced tree layout: the central topic sits in the middle, branches fan out to both sides.

use std::collections::HashMap;

use crate::{MindMap, TopicId};

pub const NODE_HEIGHT: f32 = 36.0;
pub const ROOT_HEIGHT: f32 = 56.0;
/// Central topic with a subtitle line and/or a completion ring.
pub const ROOT_TALL: f32 = 104.0;
pub const H_GAP: f32 = 56.0;
pub const V_GAP: f32 = 12.0;
pub const BADGE_ROW: f32 = 24.0;
/// Extra vertical room above and below a boundary's subtree.
pub const BOUNDARY_INSET: f32 = 16.0;
pub const PADDING: f32 = 80.0;

/// Position and size of one topic, in map coordinates (origin top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeBox {
    pub id: TopicId,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub depth: usize,
    /// Index of the top-level branch this topic belongs to (0 for the central topic).
    pub branch: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub nodes: Vec<NodeBox>,
    /// `(parent, child)` pairs between shown topics.
    pub edges: Vec<(TopicId, TopicId)>,
    pub width: f32,
    pub height: f32,
}

/// Bounding box `(id, x, y, w, h)` of every shown topic marked as a boundary, with its subtree.
#[must_use]
pub fn boundary_rects(map: &MindMap, lay: &Layout) -> Vec<(TopicId, f32, f32, f32, f32)> {
    let at: std::collections::HashMap<TopicId, &NodeBox> =
        lay.nodes.iter().map(|n| (n.id, n)).collect();
    let mut out = Vec::new();
    for n in lay
        .nodes
        .iter()
        .filter(|n| map.get(n.id).is_some_and(|t| t.boundary))
    {
        let (mut x0, mut y0, mut x1, mut y1) = (n.x, n.y, n.x + n.w, n.y + n.h);
        let mut stack = vec![n.id];
        while let Some(id) = stack.pop() {
            if let Some(b) = at.get(&id) {
                x0 = x0.min(b.x);
                y0 = y0.min(b.y);
                x1 = x1.max(b.x + b.w);
                y1 = y1.max(b.y + b.h + if map.has_badges(id) { BADGE_ROW } else { 0.0 });
                stack.extend(map.get(id).map_or(&[][..], |t| &t.children[..]));
            }
        }
        out.push((n.id, x0, y0, x1 - x0, y1 - y0));
    }
    out
}

/// shortcut: width is a character-count estimate, not measured text; switch to real
/// text measurement when the canvas renderer measures glyphs.
#[must_use]
pub fn node_width(title: &str) -> f32 {
    // Wide (CJK) glyphs take about twice the room of Latin ones.
    let text: f32 = title
        .chars()
        .map(|c| if c as u32 >= 0x2E80 { 14.0 } else { 7.4 })
        .sum();
    (text + 36.0).clamp(84.0, 340.0)
}

fn shown(map: &MindMap, id: TopicId) -> &[TopicId] {
    match map.get(id) {
        Some(t) if !t.collapsed => &t.children,
        _ => &[],
    }
}

/// Lays out the subtrees under `roots` on one side of the centre. `dir` is +1 (right) or -1
/// (left); `anchor` is the x of the edge nearest the centre for the first column. Returns the
/// boxes with y relative to the side's own vertical centre.
/// Iterative (no recursion) so a very deep imported map cannot overflow the stack.
#[allow(clippy::many_single_char_names)]
fn side(map: &MindMap, roots: &[(TopicId, usize)], dir: f32, anchor: f32, out: &mut Layout) {
    // Pre-order of every shown topic on this side; children always follow their parent.
    let mut order: Vec<(TopicId, usize, usize)> = Vec::new(); // (id, depth, branch)
    let mut stack: Vec<(TopicId, usize, usize)> =
        roots.iter().rev().map(|&(id, b)| (id, 1, b)).collect();
    while let Some((id, depth, branch)) = stack.pop() {
        order.push((id, depth, branch));
        stack.extend(shown(map, id).iter().rev().map(|&c| (c, depth + 1, branch)));
    }

    // A boundary needs breathing room so its dashed outline clears neighbouring topics' chips.
    let inset = |id: TopicId| {
        if map.get(id).is_some_and(|t| t.boundary) {
            BOUNDARY_INSET
        } else {
            0.0
        }
    };
    let slot = |id: TopicId| NODE_HEIGHT + if map.has_badges(id) { BADGE_ROW } else { 0.0 };
    let mut band: HashMap<TopicId, f32> = HashMap::new();
    for &(id, _, _) in order.iter().rev() {
        let kids = shown(map, id);
        let total: f32 = kids
            .iter()
            .map(|k| band.get(k).copied().unwrap_or(NODE_HEIGHT))
            .sum();
        let gaps = V_GAP * kids.len().saturating_sub(1) as f32;
        band.insert(id, (total + gaps + 2.0 * inset(id)).max(slot(id)));
    }
    let side_height: f32 = roots
        .iter()
        .map(|&(id, _)| band.get(&id).copied().unwrap_or(NODE_HEIGHT))
        .sum::<f32>()
        + V_GAP * roots.len().saturating_sub(1) as f32;

    let mut top: HashMap<TopicId, f32> = HashMap::new();
    let mut edge: HashMap<TopicId, f32> = HashMap::new();
    let mut cursor = -side_height / 2.0;
    for &(id, _) in roots {
        top.insert(id, cursor);
        edge.insert(id, anchor);
        cursor += band.get(&id).copied().unwrap_or(NODE_HEIGHT) + V_GAP;
    }
    for &(id, depth, branch) in &order {
        let (Some(t), Some(&a), Some(&y0), Some(&b)) =
            (map.get(id), edge.get(&id), top.get(&id), band.get(&id))
        else {
            continue;
        };
        let w = node_width(&t.title);
        let x = if dir > 0.0 { a } else { a - w };
        out.nodes.push(NodeBox {
            id,
            x,
            // Leaves sit at the top of their slot so the chip row hangs below; parents centre.
            y: y0
                + if shown(map, id).is_empty() {
                    0.0
                } else {
                    (b - NODE_HEIGHT) / 2.0
                },
            w,
            h: NODE_HEIGHT,
            depth,
            branch,
        });
        let child_edge = if dir > 0.0 { x + w + H_GAP } else { x - H_GAP };
        let mut c = y0 + inset(id);
        for &k in shown(map, id) {
            top.insert(k, c);
            edge.insert(k, child_edge);
            c += band.get(&k).copied().unwrap_or(NODE_HEIGHT) + V_GAP;
        }
    }
}

/// Places the central topic at the origin, alternates top-level branches right/left, then shifts
/// everything so the whole map starts at `PADDING`.
#[must_use]
pub fn layout(map: &MindMap) -> Layout {
    let mut out = Layout::default();
    let Some(root) = map.get(map.root()) else {
        return out;
    };
    let tall = !root.note.trim().is_empty() || map.completion_percent().is_some();
    let root_w = (node_width(&root.title) * 1.3).max(if tall { 260.0 } else { 0.0 });
    let root_h = if tall { ROOT_TALL } else { ROOT_HEIGHT };
    out.nodes.push(NodeBox {
        id: root.id,
        x: -root_w / 2.0,
        y: -root_h / 2.0,
        w: root_w,
        h: root_h,
        depth: 0,
        branch: 0,
    });

    let top_level = shown(map, root.id);
    let right_count = top_level.len().div_ceil(2);
    let branches: Vec<(TopicId, usize)> = top_level.iter().copied().zip(0..).collect();
    let (right, left) = branches.split_at(right_count);
    side(map, right, 1.0, root_w / 2.0 + H_GAP, &mut out);
    side(map, left, -1.0, -root_w / 2.0 - H_GAP, &mut out);
    for &(id, _) in &branches {
        out.edges.push((root.id, id));
    }
    for n in &out.nodes {
        if let Some(t) = map.get(n.id) {
            out.edges.extend(
                shown(map, n.id)
                    .iter()
                    .filter(|_| n.depth > 0)
                    .map(|&k| (t.id, k)),
            );
        }
    }

    let (min_x, min_y) = out.nodes.iter().fold((f32::MAX, f32::MAX), |(mx, my), n| {
        (mx.min(n.x), my.min(n.y))
    });
    let (max_x, max_y) = out.nodes.iter().fold((f32::MIN, f32::MIN), |(mx, my), n| {
        (mx.max(n.x + n.w), my.max(n.y + n.h))
    });
    for n in &mut out.nodes {
        n.x += PADDING - min_x;
        n.y += PADDING - min_y;
    }
    out.width = max_x - min_x + 2.0 * PADDING;
    out.height = max_y - min_y + 2.0 * PADDING;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(l: &Layout, id: TopicId) -> NodeBox {
        l.nodes
            .iter()
            .copied()
            .find(|n| n.id == id)
            .unwrap_or(NodeBox {
                id,
                x: -1.0,
                y: -1.0,
                w: 0.0,
                h: 0.0,
                depth: 0,
                branch: 0,
            })
    }

    fn map_with(children: usize) -> (MindMap, Vec<TopicId>) {
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let ids = (0..children)
            .map(|i| map.add_child(0, &format!("B{i}")).unwrap_or_default())
            .collect();
        (map, ids)
    }

    #[test]
    fn test_branches_alternate_sides_around_a_centred_root() {
        let (map, ids) = map_with(4);
        let lay = layout(&map);
        let root = boxed(&lay, 0);
        let right: Vec<_> = ids[..2].iter().map(|&i| boxed(&lay, i)).collect();
        let left: Vec<_> = ids[2..].iter().map(|&i| boxed(&lay, i)).collect();
        assert!(right.iter().all(|n| n.x >= root.x + root.w + H_GAP - 0.01));
        assert!(left.iter().all(|n| n.x + n.w <= root.x - H_GAP + 0.01));
        let mid = |side: &[NodeBox]| (side[0].y + side[1].y + NODE_HEIGHT) / 2.0;
        let root_mid = root.y + root.h / 2.0;
        assert!((mid(&right) - root_mid).abs() < 0.01 && (mid(&left) - root_mid).abs() < 0.01);
    }

    #[test]
    fn test_no_two_topics_overlap_and_everything_is_inside_the_padding() {
        let (mut map, ids) = map_with(5);
        for &b in &ids {
            map.add_child(b, "x").ok();
            map.add_child(b, "y").ok();
        }
        let lay = layout(&map);
        for (i, a) in lay.nodes.iter().enumerate() {
            assert!(a.x >= PADDING - 0.01 && a.y >= PADDING - 0.01);
            assert!(a.x + a.w <= lay.width + 0.01 && a.y + a.h <= lay.height + 0.01);
            for b in &lay.nodes[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
        assert_eq!(lay.edges.len(), lay.nodes.len() - 1);
    }

    #[test]
    fn test_branch_index_follows_top_level_child_and_collapsed_children_are_hidden() {
        let (mut map, ids) = map_with(2);
        let leaf = map.add_child(ids[1], "leaf").unwrap_or_default();
        assert_eq!(boxed(&layout(&map), leaf).branch, 1);
        map.toggle_collapsed(ids[1]).ok();
        assert_eq!(layout(&map).nodes.len(), 3);
    }

    #[test]
    fn test_deep_chain_does_not_overflow_stack() {
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let mut cur = 0;
        for _ in 0..20_000 {
            cur = map.add_child(cur, "n").unwrap_or(cur);
        }
        assert_eq!(layout(&map).nodes.len(), 20_001);
    }
}

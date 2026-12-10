//! Left-to-right tree layout: pure geometry for the topics a viewer shows.

use std::collections::HashMap;

use crate::{MindMap, TopicId};

pub const NODE_HEIGHT: f32 = 36.0;
pub const H_GAP: f32 = 56.0;
pub const V_GAP: f32 = 12.0;
pub const PADDING: f32 = 40.0;

/// Position and size of one topic, in map coordinates (origin top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeBox {
    pub id: TopicId,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub nodes: Vec<NodeBox>,
    /// `(parent, child)` pairs between shown topics.
    pub edges: Vec<(TopicId, TopicId)>,
    pub width: f32,
    pub height: f32,
}

/// shortcut: width is a character-count estimate, not measured text; switch to real
/// text measurement when the canvas renderer lands.
#[must_use]
pub fn node_width(title: &str) -> f32 {
    (title.chars().count() as f32 * 8.0 + 32.0).clamp(80.0, 320.0)
}

/// Lays out every visible topic: columns by depth, parents centred on their children.
/// Iterative (no recursion) so a very deep imported map cannot overflow the stack.
#[must_use]
pub fn layout(map: &MindMap) -> Layout {
    let order = map.visible();
    let shown = |id: TopicId| -> &[TopicId] {
        match map.get(id) {
            Some(t) if !t.collapsed => &t.children,
            _ => &[],
        }
    };

    // Children come after their parent in `order`, so a reverse pass sees children first.
    let mut band: HashMap<TopicId, f32> = HashMap::new();
    for &(id, _) in order.iter().rev() {
        let kids = shown(id);
        let total: f32 = kids
            .iter()
            .map(|k| band.get(k).copied().unwrap_or(NODE_HEIGHT))
            .sum();
        let gaps = V_GAP * kids.len().saturating_sub(1) as f32;
        band.insert(id, (total + gaps).max(NODE_HEIGHT));
    }

    let mut out = Layout::default();
    let mut top = HashMap::from([(map.root(), PADDING)]);
    let mut left = HashMap::from([(map.root(), PADDING)]);
    for &(id, _) in &order {
        let (Some(t), Some(&x), Some(&y0), Some(&b)) =
            (map.get(id), left.get(&id), top.get(&id), band.get(&id))
        else {
            continue;
        };
        let w = node_width(&t.title);
        out.nodes.push(NodeBox {
            id,
            x,
            y: y0 + (b - NODE_HEIGHT) / 2.0,
            w,
            h: NODE_HEIGHT,
        });
        out.width = out.width.max(x + w + PADDING);
        let mut cursor = y0;
        for &k in shown(id) {
            top.insert(k, cursor);
            left.insert(k, x + w + H_GAP);
            cursor += band.get(&k).copied().unwrap_or(NODE_HEIGHT) + V_GAP;
            out.edges.push((id, k));
        }
    }
    out.height = band.get(&map.root()).copied().unwrap_or(NODE_HEIGHT) + 2.0 * PADDING;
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
            })
    }

    #[test]
    fn test_parent_is_centred_between_children_and_right_of_root() {
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let first = map.add_child(0, "A").unwrap_or_default();
        let second = map.add_child(0, "B").unwrap_or_default();
        let lay = layout(&map);
        let root = boxed(&lay, 0);
        let (top, bottom) = (boxed(&lay, first), boxed(&lay, second));
        assert!(top.x >= root.x + root.w + H_GAP - 0.01 && top.y < bottom.y);
        assert!((root.y + root.h / 2.0 - (top.y + bottom.y + NODE_HEIGHT) / 2.0).abs() < 0.01);
        assert_eq!(lay.edges, vec![(0, first), (0, second)]);
    }

    #[test]
    fn test_collapsed_children_are_not_laid_out() {
        let mut m = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let a = m.add_child(0, "A").unwrap_or_default();
        m.add_child(a, "A1").ok();
        m.toggle_collapsed(a).ok();
        assert_eq!(layout(&m).nodes.len(), 2);
    }

    #[test]
    fn test_deep_chain_does_not_overflow_stack() {
        let mut m = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let mut cur = 0;
        for _ in 0..20_000 {
            cur = m.add_child(cur, "n").unwrap_or(cur);
        }
        assert_eq!(layout(&m).nodes.len(), 20_001);
    }
}

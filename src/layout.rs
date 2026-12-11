//! Split-pane tree.

use crate::render::R;

#[derive(Clone, Debug)]
pub enum Node {
    Leaf(u64),
    Split { vertical: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

pub struct DividerInfo {
    pub path: Vec<u8>,
    pub area: R,
    pub vertical: bool,
    pub hit: R,
    pub line: R,
}

impl Node {
    pub fn leaves(&self, out: &mut Vec<u64>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { a, b, .. } => {
                a.leaves(out);
                b.leaves(out);
            }
        }
    }

    pub fn contains(&self, id: u64) -> bool {
        let mut v = Vec::new();
        self.leaves(&mut v);
        v.contains(&id)
    }

    /// Remove a leaf. Returns the new subtree (None if empty).
    pub fn remove(self, id: u64) -> Option<Node> {
        match self {
            Node::Leaf(x) => {
                if x == id {
                    None
                } else {
                    Some(Node::Leaf(x))
                }
            }
            Node::Split { vertical, ratio, a, b } => {
                let na = a.remove(id);
                let nb = b.remove(id);
                match (na, nb) {
                    (Some(a), Some(b)) => Some(Node::Split { vertical, ratio, a: Box::new(a), b: Box::new(b) }),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                }
            }
        }
    }

    /// Split the leaf `target`, putting `new_id` after it.
    pub fn split(self, target: u64, new_id: u64, vertical: bool) -> Node {
        match self {
            Node::Leaf(x) if x == target => Node::Split {
                vertical,
                ratio: 0.5,
                a: Box::new(Node::Leaf(x)),
                b: Box::new(Node::Leaf(new_id)),
            },
            Node::Leaf(x) => Node::Leaf(x),
            Node::Split { vertical: v, ratio, a, b } => Node::Split {
                vertical: v,
                ratio,
                a: Box::new(a.split(target, new_id, vertical)),
                b: Box::new(b.split(target, new_id, vertical)),
            },
        }
    }

    pub fn layout(&self, r: R, gap: f32, path: &mut Vec<u8>, panes: &mut Vec<(u64, R)>, divs: &mut Vec<DividerInfo>) {
        match self {
            Node::Leaf(id) => panes.push((*id, r)),
            Node::Split { vertical, ratio, a, b } => {
                if *vertical {
                    let x = (r.l + r.w() * ratio).round();
                    let ra = R::new(r.l, r.t, x - gap / 2.0, r.b);
                    let rb = R::new(x + gap / 2.0, r.t, r.r, r.b);
                    divs.push(DividerInfo {
                        path: path.clone(),
                        area: r,
                        vertical: true,
                        hit: R::new(x - 4.0, r.t, x + 4.0, r.b),
                        line: R::new(x - 0.5, r.t, x + 0.5, r.b),
                    });
                    path.push(0);
                    a.layout(ra, gap, path, panes, divs);
                    path.pop();
                    path.push(1);
                    b.layout(rb, gap, path, panes, divs);
                    path.pop();
                } else {
                    let y = (r.t + r.h() * ratio).round();
                    let ra = R::new(r.l, r.t, r.r, y - gap / 2.0);
                    let rb = R::new(r.l, y + gap / 2.0, r.r, r.b);
                    divs.push(DividerInfo {
                        path: path.clone(),
                        area: r,
                        vertical: false,
                        hit: R::new(r.l, y - 4.0, r.r, y + 4.0),
                        line: R::new(r.l, y - 0.5, r.r, y + 0.5),
                    });
                    path.push(0);
                    a.layout(ra, gap, path, panes, divs);
                    path.pop();
                    path.push(1);
                    b.layout(rb, gap, path, panes, divs);
                    path.pop();
                }
            }
        }
    }

    pub fn set_ratio(&mut self, path: &[u8], value: f32) {
        match self {
            Node::Leaf(_) => {}
            Node::Split { ratio, a, b, .. } => {
                if path.is_empty() {
                    *ratio = value.clamp(0.1, 0.9);
                } else if path[0] == 0 {
                    a.set_ratio(&path[1..], value);
                } else {
                    b.set_ratio(&path[1..], value);
                }
            }
        }
    }

    /// Adjust the nearest ancestor split of `id` with the given orientation.
    pub fn nudge(&mut self, id: u64, vertical: bool, delta: f32) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Split { vertical: v, ratio, a, b } => {
                let in_a = a.contains(id);
                let in_b = b.contains(id);
                if in_a && a.nudge(id, vertical, delta) {
                    return true;
                }
                if in_b && b.nudge(id, vertical, delta) {
                    return true;
                }
                if (in_a || in_b) && *v == vertical {
                    *ratio = (*ratio + delta).clamp(0.1, 0.9);
                    return true;
                }
                false
            }
        }
    }
}

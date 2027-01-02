//! Bounds clipping and hit-testing against the DevTools element tree.
use super::Tree;
use crate::plugins::dev_tools::elements::highlight::Bounds;
use std::collections::{HashMap, HashSet};

impl Tree {
    /// The visible bounds of `id`, clipped by any clipping ancestor containers (such as
    /// scrollable lists). Returns `None` if `id` has no bounds or is clipped out of sight.
    pub(in super::super) fn clipped(
        &self,
        id: &str,
        bounds: &HashMap<u64, Bounds>,
    ) -> Option<Bounds> {
        let mut rect = *bounds.get(&id.parse::<u64>().ok()?)?;
        let around = self.parents();
        let mut seen = HashSet::from([id]);
        let mut cur = around.get(id).copied();
        while let Some(parent_id) = cur {
            if !seen.insert(parent_id) {
                break;
            }
            if let Some(parent) = self.elements.get(parent_id)
                && parent.clips()
                && let Some(&parent_rect) =
                    parent_id.parse::<u64>().ok().and_then(|n| bounds.get(&n))
            {
                rect = intersect(rect, parent_rect)?;
            }
            if self.roots.iter().any(|root| root == parent_id) {
                break;
            }
            cur = around.get(parent_id).copied();
        }
        Some(rect)
    }

    /// The innermost element at a point, of those on top. Children inside clipping containers
    /// (such as scrollable lists) are clipped to their container so scrolled items cannot be
    /// picked through headers or outside the viewport.
    pub(in super::super) fn at(
        &self,
        at: [f32; 2],
        bounds: &HashMap<u64, Bounds>,
    ) -> Option<String> {
        let mut seen = HashSet::new();
        let mut roots = self.roots.iter().rev();
        roots.find_map(|root| self.hit(root, at, bounds, None, &mut seen))
    }

    fn hit<'a>(
        &'a self,
        id: &'a str,
        at: [f32; 2],
        bounds: &HashMap<u64, Bounds>,
        clip: Option<Bounds>,
        seen: &mut HashSet<&'a str>,
    ) -> Option<String> {
        let element = self.elements.get(id).filter(|_| seen.insert(id))?;
        let own = id.parse().ok().and_then(|id| bounds.get(&id)).copied();
        let visible = match (own, clip) {
            (Some(rect), Some(limit)) => intersect(rect, limit),
            (Some(rect), None) => Some(rect),
            (None, _) => None,
        };
        let child_clip = if element.clips() {
            match (own, visible) {
                (Some(_), Some(rect)) if contains(rect, at) => Some(rect),
                (Some(_), _) => return None,
                (None, _) => clip,
            }
        } else {
            clip
        };
        let mut inner = element.children.iter().rev();
        let inner = inner.find_map(|child| self.hit(child, at, bounds, child_clip, seen));
        inner.or_else(|| {
            visible
                .filter(|&rect| contains(rect, at) && element.pickable())
                .map(|_| id.to_owned())
        })
    }
}

/// Whether `at` lies inside `[x, y, width, height]`.
fn contains([x, y, width, height]: Bounds, at: [f32; 2]) -> bool {
    (x..x + width).contains(&at[0]) && (y..y + height).contains(&at[1])
}

/// The non-empty overlap of two `[x, y, width, height]` rectangles.
fn intersect(a: Bounds, b: Bounds) -> Option<Bounds> {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
}

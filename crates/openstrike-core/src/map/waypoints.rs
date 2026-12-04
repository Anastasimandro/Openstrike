// Copyright (c) 2026 OpenStrike Project
// waypoints.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Waypoint graph and allocation-free A* (port of `legacy-c/src/map/waypoints.c`).
//!
//! The C search kept its work area in a file-scope `static`, so it could not
//! be re-entered. Here the work area is [`AStarWork`], owned by the caller and
//! created once; [`Graph::find_path`] allocates nothing and writes the path
//! into the caller's slice.
//!
//! Call A* only when the target changes, never every tick (`AGENTS.md` §4).

// Accessors stay plain functions: whether they are `const` is not part of the
// `M-4` contract and the answer differs between nightlies.
#![allow(clippy::missing_const_for_fn)]

use crate::fixed::Full;
use crate::math::{sqrt, Vec3};

/// Maximum number of waypoints in a map (`WP_MAX_NODES`).
pub const WP_MAX_NODES: usize = 256;

/// Maximum number of connections of one waypoint (`WP_MAX_CONNECTIONS`).
pub const WP_MAX_CONNECTIONS: usize = 8;

/// One node of the navigation graph (`WaypointNode`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaypointNode {
    /// World-space position of the node (Hammer units).
    pub pos: Vec3,
    /// Neighbour indices; only the first [`WaypointNode::conn_count`] are used.
    pub conn: [u16; WP_MAX_CONNECTIONS],
    /// Number of valid entries in [`WaypointNode::conn`].
    pub conn_count: u8,
}

impl WaypointNode {
    /// The connections in use, in file order.
    #[inline]
    #[must_use]
    pub fn connections(&self) -> &[u16] {
        self.conn
            .get(..usize::from(self.conn_count))
            .unwrap_or(&[])
    }
}

/// The navigation graph stored inside a [`Map`](super::Map).
///
/// Nodes keep their file order: A* resolves ties by scanning indices
/// ascending, exactly as the C version did, or the golden paths differ.
#[derive(Clone, Debug)]
pub struct Graph {
    nodes: [WaypointNode; WP_MAX_NODES],
    count: u16,
}

impl Graph {
    /// Creates an empty graph.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: [WaypointNode::default(); WP_MAX_NODES],
            count: 0,
        }
    }

    /// Number of nodes in the graph.
    #[inline]
    #[must_use]
    pub fn count(&self) -> u16 {
        self.count
    }

    /// `true` when the graph has no node.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// All nodes, in file order.
    #[inline]
    #[must_use]
    pub fn nodes(&self) -> &[WaypointNode] {
        self.nodes
            .get(..usize::from(self.count))
            .unwrap_or(&[])
    }

    /// Node at `index`, or `None` when it does not exist.
    #[inline]
    #[must_use]
    pub fn node(&self, index: u16) -> Option<&WaypointNode> {
        if index >= self.count {
            return None;
        }
        self.nodes.get(usize::from(index))
    }

    /// Appends one node, or returns [`Full`] at [`WP_MAX_NODES`].
    ///
    /// The loader validates the connection targets after the whole graph is
    /// known, because a node may connect to a node declared later.
    pub fn push_node(&mut self, node: WaypointNode) -> Result<(), Full> {
        let index = usize::from(self.count);
        let Some(slot) = self.nodes.get_mut(index) else {
            return Err(Full);
        };
        *slot = node;
        self.count = self.count.saturating_add(1);
        Ok(())
    }

    /// Index of the node closest to `pos`, or `None` when the graph is empty
    /// (`wp_mas_cercano`).
    ///
    /// O(n) on squared distance; ties keep the lowest index, as in C. Call it
    /// when a bot spawns or teleports, never every tick.
    #[must_use]
    pub fn nearest(&self, pos: Vec3) -> Option<u16> {
        let mut best: Option<(usize, f32)> = None;
        for (index, node) in self.nodes().iter().enumerate() {
            let dx = pos.x - node.pos.x;
            let dy = pos.y - node.pos.y;
            let dz = pos.z - node.pos.z;
            // FMA would round differently from the C baseline (`04` §6).
            #[allow(clippy::suboptimal_flops)]
            let distance_sq = dx * dx + dy * dy + dz * dz;
            match best {
                Some((_, best_sq)) if distance_sq >= best_sq => {}
                _ => best = Some((index, distance_sq)),
            }
        }
        best.and_then(|(index, _)| u16::try_from(index).ok())
    }

    /// A* from `from` to `to` (`wp_buscar_camino`).
    ///
    /// Writes the node indices of the path into `out`, start and goal
    /// included, and returns how many were written. Returns `0` when there is
    /// no path, when an index is out of range or when `out` is empty.
    ///
    /// The path is truncated to `out.len()` nodes from the start when the
    /// slice is shorter than the path, matching the C `max_len` behaviour.
    /// `work` is caller-owned so the search is re-entrant.
    #[must_use]
    pub fn find_path(
        &self,
        work: &mut AStarWork,
        from: u16,
        to: u16,
        out: &mut [u16],
    ) -> usize {
        let node_count = self.nodes().len();
        let start = usize::from(from);
        let goal = usize::from(to);
        if node_count == 0 || out.is_empty() || start >= node_count || goal >= node_count {
            return 0;
        }
        if start == goal {
            out[0] = from;
            return 1;
        }

        work.reset(node_count);
        work.cost[start] = 0.0;
        work.estimate[start] = self.distance(start, goal);
        work.open[start] = true;
        let mut open_count = 1_usize;

        while open_count > 0 {
            // Lowest estimate of the open set; a linear scan over at most 256
            // nodes, like the C version. Ties keep the lowest index.
            let mut current: Option<usize> = None;
            let mut best = f32::MAX;
            for (index, estimate) in work.estimate.iter().enumerate().take(node_count) {
                if work.open[index] && *estimate < best {
                    best = *estimate;
                    current = Some(index);
                }
            }
            let Some(current) = current else {
                break;
            };

            if current == goal {
                return work.retrace(current, out);
            }

            work.open[current] = false;
            work.closed[current] = true;
            open_count -= 1;

            let Some(node) = self.nodes().get(current) else {
                break;
            };
            for &target in node.connections() {
                let neighbour = usize::from(target);
                if neighbour >= node_count || work.closed[neighbour] {
                    continue;
                }
                let candidate = work.cost[current] + self.distance(current, neighbour);
                if work.open[neighbour] {
                    if candidate >= work.cost[neighbour] {
                        // This path is not better; the first one found stays.
                        continue;
                    }
                } else {
                    work.open[neighbour] = true;
                    open_count += 1;
                }
                work.parent[neighbour] = current;
                work.cost[neighbour] = candidate;
                work.estimate[neighbour] = candidate + self.distance(neighbour, goal);
            }
        }

        // No path.
        0
    }

    /// `true` when every connection is listed in both directions.
    #[must_use]
    pub fn is_symmetric(&self) -> bool {
        self.first_asymmetric().is_none()
    }

    /// First connection that is not mirrored, if any (`sistemas/03` §5).
    #[must_use]
    pub fn first_asymmetric(&self) -> Option<(u16, u16)> {
        for (index, node) in self.nodes().iter().enumerate() {
            let Ok(current) = u16::try_from(index) else {
                continue;
            };
            for &target in node.connections() {
                let mirrored = self
                    .node(target)
                    .is_some_and(|neighbour| neighbour.connections().contains(&current));
                if !mirrored {
                    return Some((current, target));
                }
            }
        }
        None
    }

    /// Euclidean distance between two nodes, with the C order of operations.
    // FMA would round differently from the C baseline (`04` §6).
    #[allow(clippy::suboptimal_flops)]
    fn distance(&self, from: usize, to: usize) -> f32 {
        let nodes = self.nodes();
        let (Some(from), Some(to)) = (nodes.get(from), nodes.get(to)) else {
            // Both indices are validated by `find_path` before the search
            // starts; this fallback only keeps the function panic-free
            // (`04_REFERENCIA_C99.md` §5).
            return 0.0;
        };
        let dx = to.pos.x - from.pos.x;
        let dy = to.pos.y - from.pos.y;
        let dz = to.pos.z - from.pos.z;
        sqrt(dx * dx + dy * dy + dz * dz)
    }
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

/// Caller-owned work area of [`Graph::find_path`].
///
/// The C version used a `static` array, which made the search non-reentrant.
/// Create one per pathfinder (bot) and reuse it: nothing here allocates.
#[derive(Clone, Debug)]
pub struct AStarWork {
    cost: [f32; WP_MAX_NODES],
    estimate: [f32; WP_MAX_NODES],
    parent: [usize; WP_MAX_NODES],
    open: [bool; WP_MAX_NODES],
    closed: [bool; WP_MAX_NODES],
    scratch: [u16; WP_MAX_NODES],
}

impl AStarWork {
    /// Sentinel for "no parent" in [`AStarWork::parent`].
    const NO_PARENT: usize = usize::MAX;

    /// Creates a work area with no node visited.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cost: [f32::MAX; WP_MAX_NODES],
            estimate: [f32::MAX; WP_MAX_NODES],
            parent: [Self::NO_PARENT; WP_MAX_NODES],
            open: [false; WP_MAX_NODES],
            closed: [false; WP_MAX_NODES],
            scratch: [0; WP_MAX_NODES],
        }
    }

    /// Clears the state of the first `nodes` entries.
    fn reset(&mut self, nodes: usize) {
        let end = nodes.min(WP_MAX_NODES);
        for index in 0..end {
            if let (Some(cost), Some(estimate), Some(parent)) = (
                self.cost.get_mut(index),
                self.estimate.get_mut(index),
                self.parent.get_mut(index),
            ) {
                *cost = f32::MAX;
                *estimate = f32::MAX;
                *parent = Self::NO_PARENT;
            }
            if let (Some(open), Some(closed)) =
                (self.open.get_mut(index), self.closed.get_mut(index))
            {
                *open = false;
                *closed = false;
            }
        }
    }

    /// Walks the parents from `goal` and writes the reversed path into `out`.
    fn retrace(&mut self, goal: usize, out: &mut [u16]) -> usize {
        let mut length = 0_usize;
        let mut node = Some(goal);
        while let Some(current) = node {
            if length >= WP_MAX_NODES {
                break;
            }
            let Some(slot) = self.scratch.get_mut(length) else {
                break;
            };
            *slot = u16::try_from(current).unwrap_or(u16::MAX);
            length += 1;
            let parent = self.parent.get(current).copied().unwrap_or(Self::NO_PARENT);
            node = if parent == Self::NO_PARENT || parent >= WP_MAX_NODES {
                None
            } else {
                Some(parent)
            };
        }

        let written = length.min(out.len());
        for (index, slot) in out.iter_mut().enumerate().take(written) {
            *slot = self.scratch[length - 1 - index];
        }
        written
    }
}

impl Default for AStarWork {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(x: f32, z: f32, connections: &[u16]) -> WaypointNode {
        let mut created = WaypointNode {
            pos: Vec3::new(x, 36.0, z),
            ..WaypointNode::default()
        };
        for (slot, &target) in connections.iter().enumerate() {
            if let Some(connection) = created.conn.get_mut(slot) {
                *connection = target;
                created.conn_count = created.conn_count.saturating_add(1);
            }
        }
        created
    }

    fn line_graph() -> Graph {
        // 0 - 1 - 2 - 3 in a straight line, 100 units apart.
        let mut graph = Graph::new();
        let _ = graph.push_node(node(0.0, 0.0, &[1]));
        let _ = graph.push_node(node(100.0, 0.0, &[0, 2]));
        let _ = graph.push_node(node(200.0, 0.0, &[1, 3]));
        let _ = graph.push_node(node(300.0, 0.0, &[2]));
        graph
    }

    #[test]
    fn nearest_keeps_the_lowest_index_on_a_tie() {
        let graph = line_graph();
        assert_eq!(graph.nearest(Vec3::new(0.0, 36.0, 0.0)), Some(0));
        assert_eq!(graph.nearest(Vec3::new(150.0, 36.0, 0.0)), Some(1));
        assert_eq!(graph.nearest(Vec3::new(1000.0, 36.0, 0.0)), Some(3));
        assert_eq!(Graph::new().nearest(Vec3::ZERO), None);
    }

    #[test]
    fn find_path_walks_the_line() {
        let graph = line_graph();
        let mut work = AStarWork::new();
        let mut path = [0_u16; WP_MAX_NODES];
        assert_eq!(graph.find_path(&mut work, 0, 3, &mut path), 4);
        assert_eq!(&path[..4], &[0, 1, 2, 3]);
        // Re-entrant: the same work area serves a second search.
        assert_eq!(graph.find_path(&mut work, 3, 0, &mut path), 4);
        assert_eq!(&path[..4], &[3, 2, 1, 0]);
    }

    #[test]
    fn find_path_edge_cases() {
        let graph = line_graph();
        let mut work = AStarWork::new();
        let mut path = [0_u16; 8];
        // Same node: one-element path.
        assert_eq!(graph.find_path(&mut work, 2, 2, &mut path), 1);
        assert_eq!(path[0], 2);
        // Out of range and empty output.
        assert_eq!(graph.find_path(&mut work, 0, 9, &mut path), 0);
        assert_eq!(graph.find_path(&mut work, 0, 1, &mut []), 0);
        // Truncation keeps the nodes from the start.
        let mut short = [0_u16; 2];
        assert_eq!(graph.find_path(&mut work, 0, 3, &mut short), 2);
        assert_eq!(short, [0, 1]);
    }

    #[test]
    fn disconnected_nodes_have_no_path() {
        let mut graph = Graph::new();
        let _ = graph.push_node(node(0.0, 0.0, &[]));
        let _ = graph.push_node(node(100.0, 0.0, &[]));
        let mut work = AStarWork::new();
        let mut path = [0_u16; 4];
        assert_eq!(graph.find_path(&mut work, 0, 1, &mut path), 0);
    }

    #[test]
    fn symmetric_graph_is_detected() {
        assert!(line_graph().is_symmetric());
        let mut graph = line_graph();
        // Remove the back edge 1 -> 0: node 0 now points at a node that does
        // not point back.
        graph.nodes[0].conn_count = 1;
        graph.nodes[1].conn[0] = 2;
        graph.nodes[1].conn_count = 1;
        assert_eq!(graph.first_asymmetric(), Some((0, 1)));
        assert!(!graph.is_symmetric());
    }

    #[test]
    fn graph_stops_at_its_capacity() {
        let mut graph = Graph::new();
        for _ in 0..WP_MAX_NODES {
            assert!(graph.push_node(WaypointNode::default()).is_ok());
        }
        assert_eq!(usize::from(graph.count()), WP_MAX_NODES);
        assert_eq!(graph.push_node(WaypointNode::default()), Err(Full));
    }
}

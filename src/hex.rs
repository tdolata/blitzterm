use serde::{Deserialize, Serialize};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

/// Odd-q vertical offset coordinates (flat-top hexes, odd columns shifted down).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hex {
    pub col: i32,
    pub row: i32,
}

/// Cube coordinates for exact hex math (distance, line drawing, rings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cube {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Hex {
    pub const fn new(col: i32, row: i32) -> Self {
        Self { col, row }
    }

    pub fn to_cube(self) -> Cube {
        let x = self.col;
        let z = self.row - (self.col - (self.col & 1)) / 2;
        let y = -x - z;
        Cube { x, y, z }
    }

    pub fn from_cube(c: Cube) -> Self {
        let col = c.x;
        let row = c.z + (c.x - (c.x & 1)) / 2;
        Self { col, row }
    }

    pub fn distance(self, other: Hex) -> i32 {
        let a = self.to_cube();
        let b = other.to_cube();
        ((a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs()) / 2
    }

    /// Returns the 6 adjacent hexes in odd-q offset coordinates.
    pub fn neighbors(self) -> [Hex; 6] {
        let parity = self.col & 1;
        let offsets = if parity == 0 {
            // Even column
            [(1, -1), (1, 0), (0, 1), (-1, 0), (-1, -1), (0, -1)]
        } else {
            // Odd column
            [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (0, -1)]
        };
        [
            Hex::new(self.col + offsets[0].0, self.row + offsets[0].1),
            Hex::new(self.col + offsets[1].0, self.row + offsets[1].1),
            Hex::new(self.col + offsets[2].0, self.row + offsets[2].1),
            Hex::new(self.col + offsets[3].0, self.row + offsets[3].1),
            Hex::new(self.col + offsets[4].0, self.row + offsets[4].1),
            Hex::new(self.col + offsets[5].0, self.row + offsets[5].1),
        ]
    }

    /// Returns all hexes in a straight line from `self` to `target` (inclusive).
    pub fn line_to(self, target: Hex) -> Vec<Hex> {
        let n = self.distance(target);
        if n == 0 {
            return vec![self];
        }
        let a = self.to_cube();
        let b = target.to_cube();
        // Tiny nudge to avoid ambiguous edge rounding
        let ax = a.x as f64 + 1e-6;
        let ay = a.y as f64 + 1e-6;
        let az = a.z as f64 - 2e-6;
        let bx = b.x as f64 + 1e-6;
        let by = b.y as f64 + 1e-6;
        let bz = b.z as f64 - 2e-6;

        let mut results = Vec::with_capacity((n + 1) as usize);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let fx = ax + (bx - ax) * t;
            let fy = ay + (by - ay) * t;
            let fz = az + (bz - az) * t;
            results.push(Hex::from_cube(cube_round(fx, fy, fz)));
        }
        results
    }

    /// Returns all hexes within `radius` distance (inclusive) that satisfy `in_bounds`.
    pub fn hexes_in_range<F>(self, radius: i32, in_bounds: F) -> Vec<Hex>
    where
        F: Fn(Hex) -> bool,
    {
        let center = self.to_cube();
        let mut out = Vec::new();
        for dx in -radius..=radius {
            let min_dy = (-radius).max(-dx - radius);
            let max_dy = radius.min(-dx + radius);
            for dy in min_dy..=max_dy {
                let dz = -dx - dy;
                let h = Hex::from_cube(Cube {
                    x: center.x + dx,
                    y: center.y + dy,
                    z: center.z + dz,
                });
                if in_bounds(h) {
                    out.push(h);
                }
            }
        }
        out
    }
}

fn cube_round(fx: f64, fy: f64, fz: f64) -> Cube {
    let mut rx = fx.round();
    let mut ry = fy.round();
    let mut rz = fz.round();

    let x_diff = (rx - fx).abs();
    let y_diff = (ry - fy).abs();
    let z_diff = (rz - fz).abs();

    if x_diff > y_diff && x_diff > z_diff {
        rx = -ry - rz;
    } else if y_diff > z_diff {
        ry = -rx - rz;
    } else {
        rz = -rx - ry;
    }

    Cube {
        x: rx as i32,
        y: ry as i32,
        z: rz as i32,
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct PathNode {
    cost: i32,
    hex: Hex,
}

impl Ord for PathNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.cmp(&self.cost)
    }
}

impl PartialOrd for PathNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Computes all reachable hexes from `start` within `budget` movement points.
/// - `move_cost(hex)` returns `Some(cost)` if passable, `None` if impassable.
/// - `is_zoc(hex)` returns true if entering `hex` triggers enemy Zone of Control (stops movement).
/// - `can_stop(hex)` returns true if the unit is allowed to end its move on `hex` (not occupied by friendly unit).
pub fn reachable_hexes<MC, ZOC, CS>(
    start: Hex,
    budget: i32,
    in_bounds: impl Fn(Hex) -> bool,
    move_cost: MC,
    is_zoc: ZOC,
    can_stop: CS,
) -> HashMap<Hex, i32>
where
    MC: Fn(Hex) -> Option<i32>,
    ZOC: Fn(Hex) -> bool,
    CS: Fn(Hex) -> bool,
{
    let mut best_cost: HashMap<Hex, i32> = HashMap::new();
    let mut heap = BinaryHeap::new();
    let mut stopped_by_zoc: HashSet<Hex> = HashSet::new();

    best_cost.insert(start, 0);
    heap.push(PathNode { cost: 0, hex: start });

    while let Some(PathNode { cost, hex }) = heap.pop() {
        if cost > *best_cost.get(&hex).unwrap_or(&i32::MAX) {
            continue;
        }
        // If we entered an enemy ZoC (and it's not our starting hex), we cannot move further from it
        if hex != start && stopped_by_zoc.contains(&hex) {
            continue;
        }

        for next in hex.neighbors() {
            if !in_bounds(next) {
                continue;
            }
            let Some(step_cost) = move_cost(next) else {
                continue;
            };
            let next_cost = cost + step_cost;
            if next_cost > budget {
                continue;
            }
            if next_cost < *best_cost.get(&next).unwrap_or(&i32::MAX) {
                best_cost.insert(next, next_cost);
                if is_zoc(next) {
                    stopped_by_zoc.insert(next);
                } else {
                    stopped_by_zoc.remove(&next);
                }
                heap.push(PathNode {
                    cost: next_cost,
                    hex: next,
                });
            }
        }
    }

    best_cost.remove(&start);
    best_cost.retain(|h, _| can_stop(*h));
    best_cost
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distance_and_neighbors() {
        let a = Hex::new(3, 3);
        for n in a.neighbors() {
            assert_eq!(a.distance(n), 1);
            assert_eq!(n.distance(a), 1);
        }
        assert_eq!(Hex::new(0, 0).distance(Hex::new(2, 0)), 2);
        assert_eq!(Hex::new(0, 0).distance(Hex::new(0, 3)), 3);
    }

    #[test]
    fn test_line_to() {
        let line = Hex::new(0, 0).line_to(Hex::new(3, 1));
        assert_eq!(line.first(), Some(&Hex::new(0, 0)));
        assert_eq!(line.last(), Some(&Hex::new(3, 1)));
        assert_eq!(line.len(), 4);
    }
}

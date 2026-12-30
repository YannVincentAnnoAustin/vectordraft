//! Where each corner of an outline goes, as far as that is known: forwards and up.

use kurbo::Vec2;

use super::super::anatomy::at;
use crate::shape::Line;

#[derive(Clone, Debug)]
pub(super) struct Goals(Vec<Option<Vec2>>);

impl Goals {
    pub fn new(count: usize) -> Self {
        Self(vec![None; count])
    }

    pub fn get(&self, k: usize) -> Option<Vec2> {
        self.0.get(k).copied().flatten()
    }

    pub fn put(&mut self, k: usize, v: Vec2) {
        let n = self.0.len().max(1);
        if let Some(t) = self.0.get_mut(k % n) {
            *t = Some(v);
        }
    }

    /// What was known first stays.
    pub fn offer(&mut self, k: usize, v: Vec2) {
        if self.get(k % self.0.len().max(1)).is_none() {
            self.put(k, v);
        }
    }

    /// Point `k` of `line` goes with the known ones before and behind it, by how near it is to each.
    pub fn between(&self, line: &Line, k: usize) -> Vec2 {
        let n = self.0.len().max(1);
        let look = |step: usize| {
            let (mut far, mut i) = (0.0, k);
            for _ in 0..n {
                let next = (i + step) % n;
                far += at(line, i).distance(at(line, next));
                i = next;
                if let Some(v) = self.get(i) {
                    return (far, v);
                }
            }
            (far, Vec2::ZERO)
        };
        let ((a, v), (b, w)) = (look(n - 1), look(1));
        v.lerp(w, a / (a + b).max(1e-9))
    }

    /// The way each point goes on the page, where forwards is `ahead` to the right.
    pub fn placed(&self, ahead: f64) -> Vec<Vec2> {
        self.0.iter().map(|v| v.unwrap_or_default()).map(|v| Vec2::new(ahead * v.x, -v.y)).collect()
    }
}

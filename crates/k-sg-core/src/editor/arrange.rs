//! Line up shapes and give them equal gaps.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrange {
    Left,
    Center,
    Right,
    /// Equal gaps from left to right.
    Horizontal,
    Top,
    Middle,
    Bottom,
    /// Equal gaps from top to bottom.
    Vertical,
}
impl Arrange {
    /// One row for each axis, as the inspector shows them.
    pub const ALL: [Self; 8] = [
        Self::Left,
        Self::Center,
        Self::Right,
        Self::Horizontal,
        Self::Top,
        Self::Middle,
        Self::Bottom,
        Self::Vertical,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Align left",
            Self::Center => "Align center",
            Self::Right => "Align right",
            Self::Horizontal => "Distribute horizontally",
            Self::Top => "Align top",
            Self::Middle => "Align middle",
            Self::Bottom => "Align bottom",
            Self::Vertical => "Distribute vertically",
        }
    }
    pub fn distributes(self) -> bool {
        matches!(self, Self::Horizontal | Self::Vertical)
    }
    fn upright(self) -> bool {
        matches!(
            self,
            Self::Top | Self::Middle | Self::Bottom | Self::Vertical
        )
    }
}
/// New starts for lengths on a line. The first and the last keep their place.
/// Between lengths that overlap, the centers have equal distances instead, since
/// negative gaps could change the order.
fn spread(spans: &[(f64, f64)]) -> Vec<f64> {
    let center = |k: usize| (spans[k].0 + spans[k].1) * 0.5;
    let size = |k: usize| spans[k].1 - spans[k].0;
    let mut order: Vec<_> = (0..spans.len()).collect();
    order.sort_by(|&a, &b| center(a).total_cmp(&center(b)));
    let mut starts: Vec<_> = spans.iter().map(|s| s.0).collect();
    let (Some(&first), Some(&last)) = (order.first(), order.last()) else {
        return starts;
    };
    let steps = (order.len() - 1) as f64;
    let sizes: f64 = order.iter().map(|&k| size(k)).sum();
    let gap = (spans[last].1 - spans[first].0 - sizes) / steps;
    let mut at = spans[first].0;
    for (n, &k) in order.iter().enumerate() {
        starts[k] = if gap < 0. {
            let t = n as f64 / steps;
            center(first) + (center(last) - center(first)) * t - size(k) * 0.5
        } else {
            at
        };
        at += size(k) + gap
    }
    starts
}
impl Editor {
    /// What an alignment moves as one: groups that are selected as a whole, and
    /// single shapes. Inside of an entered group these are its members.
    fn arranged(&self) -> Vec<(Vec<Id>, Rect)> {
        let selected: HashSet<_> = self.selected().iter().copied().collect();
        let mut filled: HashMap<Id, bool> = HashMap::new();
        let mut units: Vec<(Option<Id>, Vec<Id>)> = Vec::new();
        for &id in self.selected() {
            let mut chain = self.chain(id);
            if let Some(k) = chain.iter().position(|&g| Some(g) == self.scope()) {
                chain.truncate(k)
            }
            let group = chain.into_iter().rev().find(|&g| {
                *filled
                    .entry(g)
                    .or_insert_with(|| self.members(g).iter().all(|m| selected.contains(m)))
            });
            match units.iter_mut().find(|u| group.is_some() && u.0 == group) {
                Some(unit) => unit.1.push(id),
                None => units.push((group, vec![id])),
            }
        }
        units
            .into_iter()
            .filter_map(|(_, ids)| self.bounds_of(&ids).map(|r| (ids, r)))
            .collect()
    }
    /// Several units line up within their common box, a single one in its frame.
    fn arrange_in(&self, units: &[(Vec<Id>, Rect)]) -> Option<Rect> {
        match units {
            [] => None,
            [(ids, _)] => Some(self.eval(self.item(ids[0]).parent?).rect),
            _ => units.iter().map(|u| u.1).reduce(|a, b| a.union(b)),
        }
    }
    /// How many things would line up. A single one aligns to its frame, and three
    /// can be distributed. None if there is nothing to align to.
    pub fn arrangeable(&self) -> Option<usize> {
        let units = self.arranged();
        self.arrange_in(&units).map(|_| units.len())
    }
    pub fn arrange(&mut self, how: Arrange) -> Result<(), &'static str> {
        self.cancel();
        let units = self.arranged();
        if how.distributes() && units.len() < 3 {
            return Err("等間隔に並べるには、図形を3つ以上選択してください");
        }
        let area = self
            .arrange_in(&units)
            .ok_or("図形を2つ以上選択するか、フレームの中の図形を選択してください")?;
        let axis = |r: Rect| {
            if how.upright() {
                (r.y0, r.y1)
            } else {
                (r.x0, r.x1)
            }
        };
        let spans: Vec<_> = units.iter().map(|u| axis(u.1)).collect();
        let (start, end) = axis(area);
        let starts = match how {
            Arrange::Horizontal | Arrange::Vertical => spread(&spans),
            _ => spans
                .iter()
                .map(|(a, b)| match how {
                    Arrange::Left | Arrange::Top => start,
                    Arrange::Right | Arrange::Bottom => end - (b - a),
                    _ => (start + end - (b - a)) * 0.5,
                })
                .collect(),
        };
        if starts
            .iter()
            .zip(&spans)
            .all(|(s, u)| (s - u.0).abs() < 1e-6)
        {
            return Err("すでにそろっています");
        }
        self.clear_anchors();
        let before = self.state.clone();
        for (((ids, _), span), start) in units.iter().zip(&spans).zip(starts) {
            let by = if how.upright() {
                Vec2::new(0., start - span.0)
            } else {
                Vec2::new(start - span.0, 0.)
            };
            for &id in ids {
                let item = self.edit(id);
                item.rect = item.rect + by
            }
            self.move_copies(&before.doc, ids, Affine::translate(by))
        }
        let rev = self.state.rev;
        self.commit(before);
        self.rebuild();
        if self.state.rev == rev {
            return Err("図形どうしの関係があるため、動かせません");
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_equal_and_ends_stay() {
        // Not in order, with different lengths.
        let new = spread(&[(0., 10.), (70., 100.), (12., 32.)]);
        assert_eq!(new, [0., 70., 30.]);
        // Overlapping lengths keep their order, and a second time changes nothing.
        let sizes = [100., 1., 1., 100.];
        let spans: Vec<_> = [0., 60., 62., 20.]
            .iter()
            .zip(sizes)
            .map(|(&a, s)| (a, a + s))
            .collect();
        let new = spread(&spans);
        assert_eq!((new[0], new[3]), (0., 20.));
        assert!(new[1] < new[2]);
        let next: Vec<_> = new.iter().zip(sizes).map(|(&a, s)| (a, a + s)).collect();
        let again = spread(&next);
        assert!(new.iter().zip(again).all(|(a, b)| (a - b).abs() < 1e-9));
    }
}

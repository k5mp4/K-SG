//! Where the panels beside the canvas are. This belongs to the user and not to a
//! document, so it has a file of its own.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelKind {
    /// Settings of the active tool.
    Tool,
    /// Numbers that only this kind of shape has.
    Shape,
    Effects,
    /// Operations between the areas of several shapes.
    Pathfinder,
    Relations,
    Symmetry,
}
impl PanelKind {
    pub const ALL: [Self; 6] = [
        Self::Tool,
        Self::Shape,
        Self::Effects,
        Self::Pathfinder,
        Self::Relations,
        Self::Symmetry,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Tool => "Tool",
            Self::Shape => "Shape",
            Self::Effects => "Effects",
            Self::Pathfinder => "Pathfinder",
            Self::Relations => "Relations",
            Self::Symmetry => "Symmetry",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelSide {
    Left,
    Right,
}
/// Where a panel is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PanelPlace {
    /// A new column, next to the canvas or next to the side of the window.
    Column { side: PanelSide, inner: bool },
    /// Above or below another panel.
    Beside { other: PanelKind, below: bool },
    /// Over the canvas, from its corner in pixels.
    Float { x: f64, y: f64 },
}
/// When a panel is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelShow {
    /// Once the selection has something to show there.
    #[default]
    Auto,
    Open,
    Closed,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingPanel {
    pub panel: PanelKind,
    pub x: f64,
    pub y: f64,
}
/// Every panel is in one place, also while it is not shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelLayout {
    #[serde(rename = "ksg_panels")]
    version: u32,
    /// Columns from the side of the window to the canvas, each from top to bottom.
    #[serde(default)]
    left: Vec<Vec<PanelKind>>,
    #[serde(default)]
    right: Vec<Vec<PanelKind>>,
    /// The last one is in front.
    #[serde(default)]
    floating: Vec<FloatingPanel>,
    #[serde(default)]
    folded: Vec<PanelKind>,
    #[serde(default)]
    open: Vec<PanelKind>,
    #[serde(default)]
    closed: Vec<PanelKind>,
}
impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            version: 1,
            left: vec![],
            right: vec![PanelKind::ALL.to_vec()],
            floating: vec![],
            folded: vec![],
            open: vec![],
            closed: vec![],
        }
    }
}
fn put(list: &mut Vec<PanelKind>, kind: PanelKind, on: bool) {
    list.retain(|&k| k != kind);
    if on {
        list.push(kind)
    }
}
impl PanelLayout {
    pub fn encode(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn decode(data: &str) -> Result<Self, String> {
        let mut layout: Self =
            serde_json::from_str(data).map_err(|_| "パネルの配置のファイルではありません")?;
        if layout.version != 1 {
            return Err("パネルの配置のファイルのデータが正しくありません".into());
        }
        layout.repair();
        Ok(layout)
    }
    /// Give every panel exactly one place. A file from before a panel existed
    /// does not mention it.
    fn repair(&mut self) {
        let mut seen: Vec<PanelKind> = vec![];
        let mut first = |k: PanelKind| {
            let new = !seen.contains(&k);
            if new {
                seen.push(k)
            }
            new
        };
        for column in self.left.iter_mut().chain(&mut self.right) {
            column.retain(|&k| first(k))
        }
        self.floating
            .retain(|f| f.x.is_finite() && f.y.is_finite() && first(f.panel));
        let lost: Vec<_> = PanelKind::ALL.into_iter().filter(|&k| first(k)).collect();
        if !lost.is_empty() {
            match self.right.first_mut() {
                Some(column) => column.extend(lost),
                None => self.right.push(lost),
            }
        }
        for list in [&mut self.folded, &mut self.open, &mut self.closed] {
            let all = std::mem::take(list);
            for k in all {
                put(list, k, true)
            }
        }
        self.open.retain(|k| !self.closed.contains(k));
        self.sweep()
    }
    fn sweep(&mut self) {
        for columns in [&mut self.left, &mut self.right] {
            columns.retain(|c| !c.is_empty())
        }
    }
    /// Columns from the side of the window to the canvas.
    pub fn columns(&self, side: PanelSide) -> &[Vec<PanelKind>] {
        match side {
            PanelSide::Left => &self.left,
            PanelSide::Right => &self.right,
        }
    }
    pub fn floating(&self) -> &[FloatingPanel] {
        &self.floating
    }
    /// Move a panel. Beside itself it stays where it is.
    pub fn place(&mut self, kind: PanelKind, to: PanelPlace) {
        if matches!(to, PanelPlace::Beside { other, .. } if other == kind) {
            return;
        }
        for column in self.left.iter_mut().chain(&mut self.right) {
            column.retain(|&k| k != kind)
        }
        self.floating.retain(|f| f.panel != kind);
        match to {
            PanelPlace::Column { side, inner } => {
                let columns = match side {
                    PanelSide::Left => &mut self.left,
                    PanelSide::Right => &mut self.right,
                };
                let at = if inner { columns.len() } else { 0 };
                columns.insert(at, vec![kind])
            }
            PanelPlace::Beside { other, below } => {
                let mut columns = self.left.iter_mut().chain(&mut self.right);
                let found = columns.find_map(|c| {
                    let k = c.iter().position(|&k| k == other)?;
                    Some((c, k))
                });
                match found {
                    Some((column, k)) => column.insert(k + usize::from(below), kind),
                    // Nothing can be stacked on a panel over the canvas.
                    None => self.right.push(vec![kind]),
                }
            }
            PanelPlace::Float { x, y } => self.floating.push(FloatingPanel { panel: kind, x, y }),
        }
        self.sweep()
    }
    /// Whether all panels are where they are at first.
    pub fn is_usual(&self) -> bool {
        let usual = Self::default();
        (&self.left, &self.right, &self.floating) == (&usual.left, &usual.right, &usual.floating)
    }
    /// Bring all panels back. What is shown or folded stays.
    pub fn reset(&mut self) {
        let usual = Self::default();
        self.left = usual.left;
        self.right = usual.right;
        self.floating = usual.floating
    }
    pub fn folded(&self, kind: PanelKind) -> bool {
        self.folded.contains(&kind)
    }
    pub fn fold(&mut self, kind: PanelKind, on: bool) {
        put(&mut self.folded, kind, on)
    }
    pub fn show(&self, kind: PanelKind) -> PanelShow {
        if self.open.contains(&kind) {
            PanelShow::Open
        } else if self.closed.contains(&kind) {
            PanelShow::Closed
        } else {
            PanelShow::Auto
        }
    }
    pub fn set_show(&mut self, kind: PanelKind, show: PanelShow) {
        put(&mut self.open, kind, show == PanelShow::Open);
        put(&mut self.closed, kind, show == PanelShow::Closed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PanelKind::*;

    fn count(l: &PanelLayout) -> usize {
        let docked = l.left.iter().chain(&l.right).flatten().count();
        docked + l.floating.len()
    }

    #[test]
    fn panels_move_between_columns_and_float() {
        let mut l = PanelLayout::default();
        assert!(l.is_usual());
        let column = |side, inner| PanelPlace::Column { side, inner };
        l.place(Effects, column(PanelSide::Left, true));
        assert_eq!(l.columns(PanelSide::Left), [vec![Effects]]);
        assert_eq!(
            l.columns(PanelSide::Right),
            [vec![Tool, Shape, Pathfinder, Relations, Symmetry]],
            "the others close the gap"
        );
        // A column next to the canvas is the last one, on both sides.
        l.place(Shape, column(PanelSide::Right, true));
        l.place(Relations, column(PanelSide::Right, false));
        assert_eq!(
            l.columns(PanelSide::Right),
            [
                vec![Relations],
                vec![Tool, Pathfinder, Symmetry],
                vec![Shape]
            ]
        );
        let beside = |other, below| PanelPlace::Beside { other, below };
        l.place(Tool, beside(Effects, false));
        l.place(Shape, beside(Effects, true));
        assert_eq!(l.columns(PanelSide::Left), [vec![Tool, Effects, Shape]]);
        assert_eq!(
            l.columns(PanelSide::Right),
            [vec![Relations], vec![Pathfinder, Symmetry]],
            "an empty column is gone"
        );
        l.place(Tool, beside(Tool, true));
        assert_eq!(l.columns(PanelSide::Left), [vec![Tool, Effects, Shape]]);

        l.place(Effects, PanelPlace::Float { x: 40., y: 60. });
        l.place(Tool, PanelPlace::Float { x: 10., y: 20. });
        l.place(Effects, PanelPlace::Float { x: 45., y: 65. });
        let floating: Vec<_> = l.floating().iter().map(|f| (f.panel, f.x)).collect();
        assert_eq!(
            floating,
            [(Tool, 10.), (Effects, 45.)],
            "moved to the front"
        );
        assert_eq!(count(&l), PanelKind::ALL.len());
        l.fold(Shape, true);
        l.reset();
        assert!(l.is_usual() && l.folded(Shape));
    }
    #[test]
    fn a_panel_is_open_closed_or_follows_the_selection() {
        let mut l = PanelLayout::default();
        for show in [PanelShow::Open, PanelShow::Closed, PanelShow::Auto] {
            l.set_show(Effects, show);
            assert_eq!(l.show(Effects), show);
            assert_eq!(l.show(Shape), PanelShow::Auto);
        }
    }
    #[test]
    fn the_layout_survives_in_a_file_and_damage_is_repaired() {
        let mut l = PanelLayout::default();
        l.place(
            Effects,
            PanelPlace::Column {
                side: PanelSide::Left,
                inner: true,
            },
        );
        l.place(Shape, PanelPlace::Float { x: 12.5, y: 8. });
        l.fold(Tool, true);
        l.set_show(Relations, PanelShow::Closed);
        assert_eq!(PanelLayout::decode(&l.encode().unwrap()).unwrap(), l);

        // Missing panels go to the usual column, and none is in two places.
        let old = r#"{"ksg_panels":1,"left":[["Effects"],[]],"right":[["Effects","Tool"]]}"#;
        let l = PanelLayout::decode(old).unwrap();
        assert_eq!(l.columns(PanelSide::Left), [vec![Effects]]);
        assert_eq!(
            l.columns(PanelSide::Right),
            [vec![Tool, Shape, Pathfinder, Relations, Symmetry]]
        );
        let empty = PanelLayout::decode(r#"{"ksg_panels":1}"#).unwrap();
        assert!(empty.is_usual());
        for bad in ["", "{}", r#"{"ksg_panels":2}"#, r#"{"ksg_brushes":1}"#] {
            assert!(PanelLayout::decode(bad).is_err(), "{bad}");
        }
    }
}

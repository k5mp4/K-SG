//! Work on single curves and anchors: how full a curve is, what an anchor keeps,
//! smoother joints, opening a contour, and inspections on request.
use super::*;
use crate::anchors::Kinds;
use std::collections::BTreeSet;

const PATH_FIRST: &str = "先にパスを1つ選択してください";
const TOO_COMPLEX: &str = "形が複雑すぎて、変更できません";

/// The last inspection, with the revision that it looked at.
pub(super) struct Inspection {
    rev: u64,
    id: Id,
    report: Report,
}
/// Handles of these anchors were edited by hand. A calculated one gives way, and
/// one that was pulled apart is a corner now.
pub(super) fn loosen(kinds: &mut Kinds, path: &BezPath, anchors: impl Iterator<Item = usize>) {
    let mut seen = BTreeSet::new();
    for k in anchors {
        let both = !seen.insert(k);
        if let Some(kind) = kinds.get_mut(&k) {
            if *kind == AnchorKind::Auto {
                *kind = AnchorKind::Smooth
            }
            if both && !anchors::straight(path, k) {
                *kind = AnchorKind::Corner
            }
        }
    }
}
/// Anchors at both ends of a curve.
fn span_ends(path: &BezPath, i: usize) -> [usize; 2] {
    let (first, last, joined) = curve::contour(path.elements(), i);
    [i - 1, if joined && i == last { first } else { i }]
}
/// Curves with both ends among these anchors.
fn spans_between(path: &BezPath, anchors: &[usize]) -> Vec<usize> {
    (1..path.elements().len())
        .filter(|&i| {
            Tunni::read(path, i).is_some() && span_ends(path, i).iter().all(|k| anchors.contains(k))
        })
        .collect()
}
/// Whether an anchor lies beside a closing line without an element.
fn beside_closing_line(path: &BezPath, anchors: &[usize]) -> bool {
    let el = path.elements();
    anchors.iter().any(|&k| {
        let (first, last, joined) = curve::contour(el, k);
        !joined && matches!(el.get(last + 1), Some(PathEl::ClosePath)) && (k == first || k == last)
    })
}

impl Editor {
    /// Store an outline whose anchors were renumbered, with notes that already
    /// belong to the new numbers.
    pub(super) fn restructure(
        &mut self,
        id: Id,
        path: &BezPath,
        locks: BTreeSet<usize>,
        kinds: Kinds,
    ) -> bool {
        let mut path = path.clone();
        smooth::constrain(&mut path, &locks);
        let old = std::mem::take(&mut self.edit(id).anchor_kinds);
        let stored = self.store_curve(id, &path, locks);
        self.edit(id).anchor_kinds = if stored { kinds } else { old };
        stored
    }
    /// The same, for an outline that has most of its anchors in another order.
    pub(super) fn reorder(&mut self, id: Id, path: &BezPath) -> bool {
        let old = &self.eval(id).path;
        let item = self.item(id);
        let track = Track::new(old, path);
        let locks = track.locks(&item.g2_locks, path);
        let kinds = track.kinds(&item.anchor_kinds, path);
        self.restructure(id, path, locks, kinds)
    }
    /// Start each step of a drag from the original handles, because the kinds of
    /// the anchors compare with them.
    pub(super) fn rewind(&mut self, id: Id, before: &Document) {
        let original = &before.items[self.index.slots[&id]];
        if !original.anchor_kinds.is_empty() {
            *self.edit(id) = (**original).clone();
            self.index.update(&self.state.doc, id)
        }
    }
    fn finish_edit(&mut self, before: State) {
        self.commit(before);
        self.index.refresh_effects(&self.state.doc)
    }

    // Kinds of anchors

    pub fn anchor_kind(&self, index: usize) -> Option<AnchorKind> {
        let item = self.item(self.curve_id()?);
        item.anchor_kinds.get(&index).copied()
    }
    /// Selected anchors with lines on both sides, or those of selected handles.
    fn kind_anchors(&self) -> Vec<usize> {
        if !self.points.is_empty() {
            return self.selected_junctions().iter().map(|j| j.index).collect();
        }
        let Some(id) = self.curve_id() else {
            return vec![];
        };
        let path = &self.eval(id).path;
        let anchors = self.grips.iter();
        let anchors: BTreeSet<_> = anchors
            .filter_map(|&t| curve::handle_anchor(path, t))
            .collect();
        let joints = junctions(path);
        let both = joints.iter().map(|j| j.index);
        both.filter(|k| anchors.contains(k)).collect()
    }
    /// The kind that all selected anchors share. None inside if it was never
    /// chosen or differs.
    pub fn selected_kind(&self) -> Option<Option<AnchorKind>> {
        let chosen = self.kind_anchors();
        let first = self.anchor_kind(*chosen.first()?);
        let same = chosen.iter().all(|&k| self.anchor_kind(k) == first);
        Some(first.filter(|_| same))
    }
    pub fn set_anchor_kind(&mut self, kind: AnchorKind) -> Result<(), &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or(PATH_FIRST)?;
        let mut chosen = self.kind_anchors();
        if chosen.is_empty() {
            return Err("両側に線がある点を選択してください");
        }
        self.refresh_symmetry();
        let twins: Vec<_> = chosen.iter().flat_map(|&k| self.twin_anchors(k)).collect();
        chosen.extend(twins);
        let before = self.state.clone();
        let mut path = self.eval(id).path.clone();
        let mut places: Vec<_> = (0..path.elements().len()).collect();
        if kind != AnchorKind::Corner && beside_closing_line(&path, &chosen) {
            // A closing line needs an element before it can bend.
            (path, places) = anchors::close_explicitly(&path)
        }
        let item = self.item(id);
        let mut locks: BTreeSet<_> = item.g2_locks.iter().map(|&k| places[k]).collect();
        let old = item.anchor_kinds.iter();
        let mut kinds: Kinds = old.map(|(&k, &v)| (places[k], v)).collect();
        for k in chosen.iter().map(|&k| places[k]) {
            kinds.insert(k, kind);
            if kind == AnchorKind::Corner {
                locks.remove(&k);
            } else {
                anchors::grow(&mut path, k)
            }
        }
        let source = path.clone();
        anchors::settle(&source, &mut path, &kinds, &locks);
        if !self.restructure(id, &path, locks, kinds) {
            return Err(TOO_COMPLEX);
        }
        for k in &mut self.points {
            *k = places[*k]
        }
        // An added closing line only gives new numbers to later elements.
        if self.points.is_empty() {
            for t in &mut self.grips {
                if let CurveTarget::Control(k, _) = t {
                    *k = places[*k]
                }
            }
        } else {
            self.grips.clear()
        }
        self.link(id, &before.doc, None);
        self.finish_edit(before);
        Ok(())
    }

    // Tension

    pub fn tunni(&self, index: usize) -> Option<Tunni> {
        Tunni::read(&self.eval(self.curve_id()?).path, index)
    }
    /// The one curve that the selection is about: both of its ends, or a handle.
    pub fn tension_target(&self) -> Option<usize> {
        let path = &self.eval(self.curve_id()?).path;
        if let Some(&CurveTarget::Control(i, _)) = self.grips.first() {
            let same = |t: &CurveTarget| matches!(t, CurveTarget::Control(k, _) if *k == i);
            let one = self.grips.iter().all(same);
            return Tunni::read(path, i).filter(|_| one).map(|t| t.index);
        }
        match spans_between(path, &self.points)[..] {
            [i] if self.points.len() <= 2 => Some(i),
            _ => None,
        }
    }
    /// Take hold of the line between the handles of a curve.
    pub fn press_tunni(&mut self, p: Point, index: usize) -> bool {
        self.cancel();
        let Some(id) = self.curve_id().filter(|_| self.tunni(index).is_some()) else {
            return false;
        };
        let before = self.state.clone();
        let path = self.eval(id).path.clone();
        let mut ends = span_ends(&path, index).to_vec();
        ends.sort_unstable();
        ends.dedup();
        let points = std::mem::replace(&mut self.points, ends);
        let grips = std::mem::take(&mut self.grips);
        self.begin(p, Gesture::Tunni(index), before);
        if let Some(d) = &mut self.drag {
            d.previous_points = points;
            d.previous_grips = grips
        }
        true
    }
    /// The curve whose line is being dragged.
    pub fn pulling_tunni(&self) -> Option<usize> {
        match self.drag.as_ref()?.mode {
            Gesture::Tunni(index) => Some(index),
            _ => None,
        }
    }
    /// Store curves that got other handle lengths.
    fn stretch_spans(&mut self, id: Id, before: &Document, path: &BezPath, spans: &[usize]) {
        let ends: BTreeSet<_> = spans.iter().flat_map(|&i| span_ends(path, i)).collect();
        loosen(&mut self.edit(id).anchor_kinds, path, ends.into_iter());
        let locks = self.item(id).g2_locks.clone();
        self.replace_with_locks(id, path, locks);
        let both = |&i: &usize| {
            [
                CurveTarget::Control(i, false),
                CurveTarget::Control(i, true),
            ]
        };
        let controls: Vec<_> = spans.iter().flat_map(both).collect();
        self.link(id, before, Some(Lead::Controls(&controls)));
        if self.derived(id) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    /// Go back to the start of a gesture and store what it makes of one curve.
    fn retension(
        &mut self,
        before: &Document,
        index: usize,
        new: impl FnOnce(&BezPath, Tunni) -> BezPath,
    ) {
        let Some(id) = self.curve_id() else { return };
        *self.edit(id) = (*before.items[self.index.slots[&id]]).clone();
        self.index.update(&self.state.doc, id);
        let path = self.eval(id).path.clone();
        let result = match Tunni::read(&path, index) {
            Some(t) => new(&path, t),
            None => return,
        };
        if result != path {
            self.stretch_spans(id, before, &result, &[index])
        } else {
            self.link(id, before, None);
            if self.derived(id) {
                self.index.refresh_effects(&self.state.doc)
            }
        }
    }
    pub(super) fn drag_tunni(&mut self, before: &Document, index: usize, delta: Vec2) {
        self.retension(before, index, |path, t| {
            if delta == Vec2::ZERO {
                path.clone()
            } else {
                t.pull(path, delta)
            }
        })
    }
    /// Set one side from its value at the start of the gesture.
    pub(super) fn change_tension(
        &mut self,
        before: &Document,
        side: usize,
        new: impl Fn(f64) -> f64,
    ) {
        let Some(index) = self.tension_target() else {
            return;
        };
        self.retension(before, index, |path, t| {
            let old = t.tensions().unwrap_or(t.lengths())[side];
            let value = new(old);
            if (value - old).abs() < 1e-9 {
                path.clone()
            } else {
                t.set(path, side, value)
            }
        })
    }
    /// Give both handles the same tension, on one curve or on all selected ones.
    pub fn balance(&mut self, index: Option<usize>) -> Result<(), &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or(PATH_FIRST)?;
        let mut path = self.eval(id).path.clone();
        let spans = match index.or_else(|| self.tension_target()) {
            Some(i) => vec![i],
            None => spans_between(&path, &self.points),
        };
        if spans.is_empty() {
            return Err("曲線をクリックするか、曲線の両端の点を選択してください");
        }
        self.refresh_symmetry();
        let before = self.state.clone();
        for &i in &spans {
            if let Some(t) = Tunni::read(&path, i) {
                let [a, b] = t.tensions().unwrap_or(t.lengths());
                if (a - b).abs() > 1e-6 * a.max(b) {
                    path = t.balance(&path)
                }
            }
        }
        if path == self.eval(id).path {
            return Err("左右の張りはすでにそろっています");
        }
        self.stretch_spans(id, &before.doc, &path, &spans);
        self.finish_edit(before);
        Ok(())
    }

    // Smooth joints

    /// Move the selected anchors, or all of them, to where the curvature matches.
    pub fn harmonize(&mut self) -> Result<usize, &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or(PATH_FIRST)?;
        let mut path = self.eval(id).path.clone();
        self.refresh_symmetry();
        let mut chosen: BTreeSet<usize> = if self.points.is_empty() {
            junctions(&path).iter().map(|j| j.index).collect()
        } else {
            self.points.iter().copied().collect()
        };
        let twins: Vec<_> = chosen.iter().flat_map(|&k| self.twin_anchors(k)).collect();
        chosen.extend(twins);
        let locks = self.item(id).g2_locks.clone();
        let mut moved = Vec::new();
        for &k in chosen.difference(&locks) {
            if anchors::harmonize(&mut path, k).is_some() {
                moved.push(k)
            }
        }
        if moved.is_empty() {
            return Err(
                "動かせる接続点がありません   ·   角、直線の端、曲がる向きが変わる点は変更しません",
            );
        }
        let before = self.state.clone();
        for k in &moved {
            // The lengths follow from the curvature now.
            if let Some(kind) = self.edit(id).anchor_kinds.get_mut(k) {
                *kind = AnchorKind::Smooth
            }
        }
        if !self.replace_with_locks(id, &path, locks) {
            self.state = before;
            return Err(TOO_COMPLEX);
        }
        self.link(id, &before.doc, None);
        self.finish_edit(before);
        Ok(moved.len())
    }

    // Opening

    /// Cut the contour at the selected anchor. The fill stays, closed by a line.
    pub fn open_path(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or(PATH_FIRST)?;
        let [k] = self.points[..] else {
            return Err("切り開く点を1つ選択してください");
        };
        if !self.item(id).serifs.is_empty() {
            return Err("先に Serif を Expand してください");
        }
        let (path, first) =
            path_tools::open_at(&self.eval(id).path, k).ok_or("このパスはすでに開いています")?;
        self.refresh_symmetry();
        let before = self.state.clone();
        if !self.reorder(id, &path) {
            return Err(TOO_COMPLEX);
        }
        self.link(id, &before.doc, None);
        self.points = vec![first];
        self.grips.clear();
        self.finish_edit(before);
        Ok(())
    }

    // Inspection

    /// Look over the outline of the edited path once. The result stays until the
    /// shape changes.
    pub fn inspect(&mut self) -> Result<&Report, &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or(PATH_FIRST)?;
        let e = self.eval(id);
        let report = diagnose::inspect(&e.path, &self.item(id).kept, e.rect);
        let rev = self.state.rev;
        Ok(&self
            .inspection
            .insert(Inspection { rev, id, report })
            .report)
    }
    pub fn close_report(&mut self) {
        self.inspection = None
    }
    /// The last inspection of the edited path. None inside if the shape has
    /// changed since then.
    pub fn report(&self) -> Option<Option<&Report>> {
        let i = self.inspection.as_ref()?;
        (self.curve_id() == Some(i.id)).then(|| {
            let fresh = i.rev == self.state.rev && !self.dragging();
            fresh.then_some(&i.report)
        })
    }
    fn problem(&self, k: usize) -> Result<(Id, Problem), &'static str> {
        let report = self.report().flatten();
        let p = report.and_then(|r| r.problems.get(k)).cloned();
        self.curve_id()
            .zip(p)
            .ok_or("図形が変わっています   ·   もう一度 Inspect を押してください")
    }
    /// Remove one problem, and look again.
    pub fn fix_problem(&mut self, k: usize) -> Result<(), &'static str> {
        self.cancel();
        let (id, problem) = self.problem(k)?;
        let old = &self.eval(id).path;
        let path = diagnose::fix(old, &problem).ok_or(
            "この場所は自動で直せません   ·   点を動かすか、Keep で一覧から外してください",
        )?;
        if !self.item(id).serifs.is_empty() && path.elements().len() != old.elements().len() {
            return Err("先に Serif を Expand してください");
        }
        let before = self.state.clone();
        self.clear_anchors();
        if !self.reorder(id, &path) {
            return Err(TOO_COMPLEX);
        }
        self.finish_edit(before);
        self.inspect().map(|_| ())
    }
    /// Accept a problem, or report it again. The choice is saved.
    pub fn keep_problem(&mut self, k: usize) -> Result<(), &'static str> {
        self.cancel();
        let (id, problem) = self.problem(k)?;
        let before = self.state.clone();
        let rect = self.eval(id).rect;
        let world = crate::deform::unit(rect);
        let kind = problem.kind;
        let kept = &mut self.edit(id).kept;
        if problem.kept {
            let near = 0.02 * rect.width().max(rect.height());
            kept.retain(|o| o.kind != kind || (world * o.at).distance(problem.at) >= near)
        } else {
            let at = world.inverse() * problem.at;
            kept.push(diagnose::Kept { kind, at })
        }
        self.finish_edit(before);
        self.inspect().map(|_| ())
    }

    // Numbers under edited points

    fn numbered(&mut self, change: impl Fn(&mut Item) -> bool) -> Result<(), &'static str> {
        self.cancel();
        let before = self.state.clone();
        let mut changed = false;
        for id in self.state.selection.clone() {
            if self.item(id).recipe.is_some() {
                changed |= change(self.edit(id))
            }
        }
        if !changed {
            self.state = before;
            return Err("点を編集した基本シェイプを選択してください");
        }
        self.clear_anchors();
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Take back all edits of points.
    pub fn reset_edits(&mut self) -> Result<(), &'static str> {
        self.numbered(Item::drop_edits)
    }
    /// Forget the edits whose corner does not exist now.
    pub fn discard_edits(&mut self) -> Result<(), &'static str> {
        self.numbered(|i| {
            i.drop_waiting();
            true
        })
    }
    /// Keep the outline and forget the numbers.
    pub fn make_path(&mut self) -> Result<(), &'static str> {
        self.numbered(|i| {
            i.recipe = None;
            true
        })
    }
}

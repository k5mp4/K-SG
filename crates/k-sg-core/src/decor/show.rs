//! From the settings to everything that is painted beside a path.
use super::*;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

/// One painted area of an ornament.
#[derive(Clone, Debug)]
pub struct Piece {
    pub path: BezPath,
    pub color: u32,
    pub alpha: f64,
    pub layer: usize,
    /// The copy of a brush that it belongs to.
    pub slot: Option<u32>,
    /// 0 for the original, and one number for every place that symmetry adds.
    pub twin: usize,
}
/// Where one copy of a brush is.
#[derive(Clone, Debug)]
pub struct Spot {
    pub layer: usize,
    pub slot: u32,
    pub twin: usize,
    /// From the path to the canvas: x along the path, y to its right.
    pub frame: Affine,
    /// The anchor point of the artwork.
    pub anchor: Point,
    /// From artwork of size 1 around its anchor point to the frame.
    pub(crate) local: Affine,
    /// The corner of the artwork farthest from the anchor point.
    pub tip: Point,
    pub bounds: Rect,
    /// Hidden copies can still be found and shown again.
    pub hidden: bool,
    pub edited: bool,
}
/// Areas of one color that do not touch each other, painted at once.
#[derive(Clone, Debug)]
pub struct Batch {
    pub path: BezPath,
    pub bounds: Rect,
    pub color: u32,
    pub alpha: f64,
    /// A centered line instead of an area.
    pub line: Option<f64>,
    /// The number of areas.
    pub count: usize,
}
impl Batch {
    /// What the batch covers.
    pub(crate) fn area(&self) -> BezPath {
        match self.line {
            None => self.path.clone(),
            Some(width) => {
                let mut item = Item::new(Kind::Ellipse, Rect::ZERO, 0);
                (item.stroke, item.width) = (Some(0), width);
                stroke_outline(&item, &self.path)
            }
        }
    }
}
#[derive(Default)]
pub struct Decorated {
    pub pieces: Vec<Piece>,
    pub spots: Vec<Spot>,
    pub(crate) bounds: Option<Rect>,
    /// Where symmetry shows everything again.
    pub(crate) twins: Vec<Affine>,
    batches: OnceLock<Vec<Arc<Batch>>>,
}
/// Results of one item that are still up to date.
struct Known {
    item: Arc<Item>,
    offset: Vec2,
    draft: bool,
    brushes: Vec<Arc<Brush>>,
    result: Arc<Decorated>,
}
/// Prepared artwork and results, kept between evaluations.
#[derive(Default)]
pub(crate) struct Shown {
    pub masters: Masters,
    known: HashMap<Id, Known>,
}
impl Shown {
    pub fn result(
        &mut self,
        item: &Arc<Item>,
        path: &BezPath,
        offset: Vec2,
        brushes: &Brushes,
        draft: bool,
    ) -> Option<Arc<Decorated>> {
        let decor = item.decor.as_ref()?;
        let mut used = Default::default();
        decor.brushes(&mut used);
        let used: Vec<_> = used
            .iter()
            .filter_map(|id| brushes.get(id))
            .cloned()
            .collect();
        if let Some(k) = self.known.get(&item.id)
            && Arc::ptr_eq(&k.item, item)
            && k.offset == offset
            && k.draft == draft
            && k.brushes.len() == used.len()
            && k.brushes.iter().zip(&used).all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return Some(k.result.clone());
        }
        let mut stage = Stage {
            brushes,
            masters: &mut self.masters,
            draft,
        };
        let result = Arc::new(stage.show(item, path, item.rect + offset));
        self.known.insert(
            item.id,
            Known {
                item: item.clone(),
                offset,
                draft,
                brushes: used,
                result: result.clone(),
            },
        );
        Some(result)
    }
    pub fn drafts(&self) -> impl Iterator<Item = Id> {
        self.known
            .iter()
            .filter(|(_, k)| k.draft)
            .map(|(&id, _)| id)
    }
    pub fn tidy(&mut self, keep: impl Fn(Id) -> bool) {
        self.known.retain(|&id, _| keep(id));
        self.masters.tidy()
    }
}

/// What an evaluation needs besides the item.
pub(crate) struct Stage<'a> {
    pub brushes: &'a Brushes,
    pub masters: &'a mut Masters,
    /// Fewer details while something moves.
    pub draft: bool,
}
/// Lines run out like the tip of a pen.
fn taper(u: f64, ends: [f64; 2]) -> f64 {
    let run = |x: f64, long: f64| {
        if long <= 0. || x >= long {
            1.
        } else {
            (FRAC_PI_2 * x.max(0.) / long).sin()
        }
    };
    run(u, ends[0]) * run(1. - u, ends[1])
}
impl WidthLine {
    /// Distances of both edges from the path, left and right.
    pub(crate) fn edges(&self, u: f64) -> [f64; 2] {
        let half = self.width * 0.5 * taper(u, self.taper);
        let left = self.shape.at(u);
        let right = self.right.as_ref().map_or(left, |r| r.at(u));
        [half * left, half * right]
    }
}
/// Points of a profile as arc lengths.
fn breaks(from: f64, to: f64, taper: [f64; 2], ramps: &[&Ramp]) -> Vec<f64> {
    let mut all = vec![taper[0], 1. - taper[1]];
    all.extend(ramps.iter().flat_map(|r| &r.stops).map(|s| s.t));
    all.retain(|t| *t > 1e-6 && *t < 1. - 1e-6);
    all.into_iter().map(|t| from + (to - from) * t).collect()
}
impl Stage<'_> {
    fn tolerance(&self, width: f64) -> f64 {
        let fine = (width * 0.004).clamp(0.002, 0.03);
        if self.draft { fine * 5. } else { fine }
    }
    pub fn show(&mut self, item: &Item, path: &BezPath, rect: Rect) -> Decorated {
        let mut out = Decorated::default();
        let Some(decor) = &item.decor else { return out };
        let rails = Rail::all(path, decor.mirrored);
        for (k, layer) in decor.layers.iter().enumerate().filter(|(_, l)| !l.hidden) {
            if let Make::Symmetry(s) = &layer.make {
                let maps = s.maps(unit(rect) * s.at);
                let old = out.twins.clone();
                for m in maps {
                    out.twins.push(m);
                    out.twins.extend(old.iter().map(|o| m * *o))
                }
                out.twins.truncate(1023);
                continue;
            }
            self.layer(item, decor, &rails, k, layer, &mut out)
        }
        // Every layer with all its reflections lies below the next one.
        if !out.twins.is_empty() {
            let base = std::mem::take(&mut out.pieces);
            let mut start = 0;
            while start < base.len() && out.pieces.len() < Decorated::MANY {
                let layer = base[start].layer;
                let end = base[start..]
                    .iter()
                    .position(|p| p.layer != layer)
                    .map_or(base.len(), |n| start + n);
                out.pieces.extend_from_slice(&base[start..end]);
                for (t, m) in out.twins.iter().enumerate() {
                    out.pieces.extend(base[start..end].iter().map(|p| Piece {
                        path: *m * &p.path,
                        twin: t + 1,
                        ..p.clone()
                    }))
                }
                start = end
            }
            let base = out.spots.clone();
            for (t, m) in out.twins.iter().enumerate() {
                out.spots.extend(base.iter().map(|s| Spot {
                    twin: t + 1,
                    frame: *m * s.frame,
                    anchor: *m * s.anchor,
                    tip: *m * s.tip,
                    bounds: m.transform_rect_bbox(s.bounds),
                    ..s.clone()
                }))
            }
        }
        out.pieces.retain(|p| p.path.is_finite());
        let boxes = out.pieces.iter().map(|p| p.path.bounding_box());
        out.bounds = boxes.reduce(|a, b| a.union(b));
        out
    }
    fn layer(
        &mut self,
        item: &Item,
        decor: &Decor,
        rails: &[Rail],
        k: usize,
        layer: &DecorLayer,
        out: &mut Decorated,
    ) {
        let ink = layer.color.unwrap_or(item.ink());
        let mut add = |path: BezPath, color: u32, alpha: f64, slot: Option<u32>| {
            let alpha = alpha * layer.alpha;
            if path.elements().len() > 1 && alpha > 0. && out.pieces.len() < Decorated::MANY {
                out.pieces.push(Piece {
                    path,
                    color,
                    alpha,
                    layer: k,
                    slot,
                    twin: 0,
                })
            }
        };
        match &layer.make {
            Make::Symmetry(_) => (),
            Make::Width(l) => {
                for rail in rails {
                    let [from, to] = l.range.map(|v| v * rail.length());
                    let size = (to - from).max(1e-12);
                    let mut ramps = vec![&l.shape];
                    ramps.extend(&l.right);
                    let line = Ribbon {
                        rail,
                        from,
                        to,
                        edges: &|s| {
                            let [a, b] = l.edges((s - from) / size);
                            [-a, b]
                        },
                        breaks: breaks(from, to, l.taper, &ramps),
                        round: l.round,
                        tolerance: self.tolerance(l.width),
                        draft: self.draft,
                    };
                    add(solid(line.path(), self.draft), ink, 1., None)
                }
            }
            Make::Offset(l) => {
                for rail in rails {
                    let [from, to] = l.range.map(|v| v * rail.length());
                    let size = (to - from).max(1e-12);
                    for j in 0..l.count {
                        for &right in l.side.sides(j) {
                            // Alternating lines lie at the same distances.
                            let row = if l.side == BrushSide::Alternate {
                                j / 2
                            } else {
                                j
                            };
                            let away = l.distance * f64::from(row + 1);
                            let away = if right { away } else { -away };
                            let half = l.width * l.ratio.powi(j as i32) * 0.5;
                            let line = Ribbon {
                                rail,
                                from,
                                to,
                                edges: &|s| {
                                    let u = (s - from) / size;
                                    let c = away * l.shape.at(u);
                                    let w = half * l.weight.at(u) * taper(u, l.taper);
                                    [c - w, c + w]
                                },
                                breaks: breaks(from, to, l.taper, &[&l.shape, &l.weight]),
                                round: false,
                                tolerance: self.tolerance(l.width),
                                draft: self.draft,
                            };
                            add(solid(line.path(), self.draft), ink, 1., None)
                        }
                    }
                }
            }
            Make::Spiral(l) => {
                for rail in rails.iter().filter(|r| !r.closed()) {
                    for (end, e) in l.ends.iter().enumerate().filter(|(_, e)| e.on) {
                        let path = l.curl(rail, end == 1, e, self);
                        add(path, ink, 1., None)
                    }
                }
            }
            Make::Brush(b) => {
                let Some(brush) = self.brushes.get(&b.brush) else {
                    return;
                };
                let common = self.masters.brush(brush);
                let mut elements = 0;
                for slot in b.slots(rails) {
                    let rail = &rails[slot.rail];
                    let u = b.part(rail, slot.s);
                    let edit = b.edits.get(&slot.number);
                    let own = edit
                        .and_then(|e| e.shape.as_ref())
                        .map(|p| self.masters.part(p, brush));
                    let master = own.as_ref().unwrap_or(&common);
                    let local = b.local(&slot, u, edit);
                    let frame = b.frame(rail, &slot);
                    let to = frame * local;
                    let mut bounds: Option<Rect> = None;
                    let hidden = edit.is_some_and(|e| e.hidden);
                    for ink in &master.inks {
                        let path = if b.mode.bends() {
                            let tolerance = self.tolerance(b.size * 0.4);
                            b.warp(rail, &slot, local, master.bounds, &ink.path, tolerance)
                        } else {
                            to * &ink.path
                        };
                        let r = path.bounding_box();
                        bounds = Some(bounds.map_or(r, |b| b.union(r)));
                        elements += path.elements().len();
                        if hidden || elements > Decorated::ELEMENTS {
                            continue;
                        }
                        let color = edit.and_then(|e| e.color).unwrap_or(if b.colors {
                            ink.color
                        } else {
                            layer.color.unwrap_or(item.ink())
                        });
                        add(path, color, ink.alpha * b.alpha(u), Some(slot.number))
                    }
                    let Some(bounds) = bounds.filter(|b| b.is_finite()) else {
                        continue;
                    };
                    let far = |p: &Point| p.to_vec2().hypot2();
                    let tip = corners(master.bounds)
                        .into_iter()
                        .max_by(|a, b| far(a).total_cmp(&far(b)));
                    out.spots.push(Spot {
                        layer: k,
                        slot: slot.number,
                        twin: 0,
                        frame,
                        anchor: to * Point::ORIGIN,
                        local,
                        tip: to * tip.unwrap_or_default(),
                        bounds,
                        hidden,
                        edited: edit.is_some(),
                    })
                }
            }
            Make::Branch(b) => {
                let child = &b.child;
                let base = child
                    .kind
                    .path_with_corners(child.rect, &child.corner_overrides);
                let path = child.deformed(&base, child.rect).map_or(base, |d| d.path);
                let Some(root) = Rail::all(&path, false)
                    .first()
                    .map(|r| r.sample(0.).position)
                else {
                    return;
                };
                let mut own: Option<Vec<Piece>> = None;
                for rail in rails {
                    for j in 0..b.count {
                        let part = if b.count > 1 {
                            f64::from(j) / f64::from(b.count - 1)
                        } else {
                            0.
                        };
                        let u = b.at + (b.end - b.at) * part;
                        if own.is_none() || b.inherit {
                            let wide = b.inherit.then(|| parent_width(item, decor, u) / b.size);
                            own = Some(self.child(child, &path, wide))
                        }
                        let c = rail.sample(u * rail.length());
                        for &right in b.side.sides(j) {
                            let to = b.place(&c, right) * Affine::translate(-root.to_vec2());
                            for p in own.iter().flatten() {
                                let color = if b.colors { p.color } else { ink };
                                add(to * &p.path, color, p.alpha, None)
                            }
                        }
                    }
                }
            }
        }
    }
    /// Everything of a branch, in its own coordinates.
    fn child(&mut self, child: &Arc<Item>, path: &BezPath, width: Option<f64>) -> Vec<Piece> {
        let mut item = Item::clone(child);
        if let Some(width) = width
            && let Some(decor) = &mut item.decor
        {
            for layer in &mut decor.layers {
                if let Make::Width(l) = &mut layer.make {
                    l.width = width / l.shape.at(0.).max(0.05);
                    l.taper[0] = 0.
                }
            }
        }
        let bare = item.decor.as_ref().is_some_and(|d| d.bare);
        let shown = self.show(&item, path, item.rect);
        let mut out = Vec::new();
        for m in std::iter::once(Affine::IDENTITY).chain(shown.twins.iter().copied()) {
            let mut add = |area: BezPath, color, alpha| {
                out.push(Piece {
                    path: m * area,
                    color,
                    alpha,
                    layer: 0,
                    slot: None,
                    twin: 0,
                })
            };
            if let Some(color) = item.fill.filter(|_| !bare) {
                add(path.clone(), color, item.appearance.fill_alpha)
            }
            if let Some(color) = item.stroke.filter(|_| !bare && item.width > 0.) {
                let area = if self.draft {
                    stroke_outline(&item, path)
                } else {
                    stroke_shape(&item, path)
                };
                add(area, color, item.appearance.stroke_alpha)
            }
        }
        out.extend(shown.pieces);
        out
    }
}
/// The width of the main line at a part of the path.
fn parent_width(item: &Item, decor: &Decor, u: f64) -> f64 {
    let line = decor.layers.iter().find_map(|l| match &l.make {
        Make::Width(w) if !l.hidden => Some(w),
        _ => None,
    });
    match line {
        Some(l) => {
            let part = (u - l.range[0]) / (l.range[1] - l.range[0]).max(1e-9);
            let [a, b] = l.edges(part.clamp(0., 1.));
            (a + b).max(1e-3)
        }
        None => item.width.max(1e-3),
    }
}
impl Branch {
    /// From the branch with its start at 0 to its place.
    pub(crate) fn place(&self, c: &CurveSample, right: bool) -> Affine {
        let flip = if right { -1. } else { 1. };
        let (x, y) = if self.tangent {
            (c.tangent, c.normal * flip)
        } else {
            (Vec2::new(1., 0.), Vec2::new(0., flip))
        };
        let p = c.position;
        Affine::new([x.x, x.y, y.x, y.y, p.x, p.y])
            * Affine::rotate(-self.angle.to_radians())
            * Affine::scale(self.size)
    }
}
impl Spiral {
    /// The middle of a curl from the end of a path, as a function of the angle.
    pub(crate) fn center(
        rail: &Rail,
        end: bool,
        e: &SpiralEnd,
    ) -> (f64, impl Fn(f64) -> (Point, Vec2)) {
        let c = rail.sample(if end { rail.length() } else { 0. });
        let sign = if end { 1. } else { -1. };
        let way = c.tangent * sign;
        // Seen in the direction in which the curl leaves the path.
        let side = c.normal * sign * if e.flip { -1. } else { 1. };
        let start = Affine::new([way.x, way.y, side.x, side.y, 0., 0.])
            * Affine::rotate(e.turn.to_radians());
        let total = e.turns * TAU;
        let (r, b) = (e.radius, e.radius * e.decay / total);
        // The bend grows evenly, so the curl never crosses itself.
        let primitive = move |t: f64| {
            let (sin, cos) = t.sin_cos();
            let a = r - b * t;
            Vec2::new(a * sin - b * cos, -a * cos - b * sin)
        };
        let from = c.position;
        (total, move |t: f64| {
            let turn = |v: Vec2| (start * v.to_point()).to_vec2();
            let p = primitive(t) - primitive(0.);
            (
                from + turn(p),
                turn(Vec2::from_angle(t)) * (r - b * t).max(r * 1e-3),
            )
        })
    }
    fn curl(&self, rail: &Rail, end: bool, e: &SpiralEnd, stage: &Stage) -> BezPath {
        let (total, at) = Self::center(rail, end, e);
        let tolerance = stage.tolerance(self.width).max(e.radius * 1e-5);
        let mut path = BezPath::new();
        let (from, way) = at(0.);
        // Reach under the path a little, so that no gap shows.
        let under = self.width * 0.1;
        path.move_to(from - way.normalize() * under);
        if under > 0. {
            path.line_to(from)
        }
        let steps = (e.turns * 4.).ceil().max(1.);
        for k in 0..steps as usize {
            let (a, long) = (total * k as f64 / steps, total / steps);
            path.extend(trace(
                &|t| at(a + long * t).0,
                &|t| at(a + long * t).1 * long,
                tolerance,
                0,
            ))
        }
        let Some(center) = Rail::all(&path, false).into_iter().next() else {
            return BezPath::new();
        };
        let whole = center.length();
        let thin = self.taper;
        let half = |s: f64| {
            let u = (s / whole).clamp(0., 1.);
            self.width * 0.5 * (1. - thin * u).max(0.)
        };
        let line = Ribbon {
            rail: &center,
            from: 0.,
            to: whole,
            edges: &|s| [-half(s), half(s)],
            breaks: vec![],
            round: false,
            tolerance,
            draft: stage.draft,
        };
        let mut out = line.path();
        let ball = self.width * self.ball * 0.5;
        if ball > 0. {
            let tip = center.sample(whole).position;
            let mut dot = Kind::Ellipse.path(Rect::from_center_size(tip, (ball * 2., ball * 2.)));
            if dot.area() * out.area() < 0. {
                dot = dot.reverse_subpaths()
            }
            out.extend(dot)
        }
        solid(out, stage.draft)
    }
}
impl Decorated {
    /// The most areas and elements of one item.
    pub(crate) const MANY: usize = 60_000;
    const ELEMENTS: usize = 400_000;

    pub fn batches(&self) -> &[Arc<Batch>] {
        self.batches.get_or_init(|| {
            let areas = self.pieces.iter();
            batches(areas.map(|p| (&p.path, p.color, p.alpha)))
        })
    }
    /// The same with every area changed.
    pub(crate) fn clipped(&self, by: impl Fn(&BezPath) -> BezPath) -> Self {
        let pieces: Vec<_> = self
            .pieces
            .iter()
            .map(|p| Piece {
                path: by(&p.path),
                ..p.clone()
            })
            .filter(|p| !p.path.is_empty())
            .collect();
        let boxes = pieces.iter().map(|p| p.path.bounding_box());
        Self {
            bounds: boxes.reduce(|a, b| a.union(b)),
            pieces,
            spots: self.spots.clone(),
            twins: self.twins.clone(),
            batches: OnceLock::new(),
        }
    }
}
/// Collect areas in as few paths as possible without changing the picture.
pub(crate) fn batches<'a>(areas: impl Iterator<Item = (&'a BezPath, u32, f64)>) -> Vec<Arc<Batch>> {
    // More would be slow to paint at once.
    const FULL: usize = 6000;
    struct Open {
        batch: Batch,
        boxes: Vec<Rect>,
    }
    let mut out: Vec<Open> = Vec::new();
    // Batches from here on have the current color.
    let mut run = 0;
    for (path, color, alpha) in areas {
        let r = path.bounding_box();
        let same = |b: &Batch| b.color == color && b.alpha == alpha;
        if out.last().is_none_or(|o| !same(&o.batch)) {
            run = out.len()
        }
        let long = path.elements().len();
        let apart = |o: &Open| {
            let far = o.batch.bounds.intersect(r).is_zero_area();
            o.batch.path.elements().len() + long <= FULL
                && (far
                    || o.boxes
                        .iter()
                        .all(|b| b.x1 <= r.x0 || b.x0 >= r.x1 || b.y1 <= r.y0 || b.y0 >= r.y1))
        };
        // The order of opaque areas in one color does not matter.
        let first = if alpha >= 1. {
            run.max(out.len().saturating_sub(8))
        } else {
            run.max(out.len().saturating_sub(1))
        };
        if let Some(o) = out[first..].iter_mut().find(|o| apart(o)) {
            o.batch.path.extend(path.iter());
            o.batch.bounds = o.batch.bounds.union(r);
            o.batch.count += 1;
            o.boxes.push(r);
            continue;
        }
        out.push(Open {
            batch: Batch {
                path: path.clone(),
                bounds: r,
                color,
                alpha,
                line: None,
                count: 1,
            },
            boxes: vec![r],
        })
    }
    out.into_iter().map(|o| Arc::new(o.batch)).collect()
}

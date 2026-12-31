//! Browser adapters for the editor. Document mutations stay in Editor.
use super::*;
use std::cell::Cell;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// The crossing around which the pivot tool turns.
    static CENTER: Cell<Option<Point>> = const { Cell::new(None) };
    /// The artwork of a review scene as it was opened.
    static ORIGINAL: RefCell<Document> = RefCell::default();
    static GRID: RefCell<Option<VariationGrid>> = const { RefCell::new(None) };
    /// Where the page has its panels.
    static LAYOUT: RefCell<PanelLayout> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|v| {
        v.resize(len, 0);
        v.as_mut_ptr()
    })
}

fn color(c: u32) -> String {
    format!("#{c:06x}")
}
pub fn point(p: Point) -> [f64; 2] {
    [p.x, p.y]
}

pub fn paths(e: &Editor) -> Vec<Value> {
    let related = e.relations_by_shape();
    let tags = e.doc().relation_tags();
    e.doc().items().map(|i|{
        let id=i.id;
        let ev=e.eval(id);
        let a=i.appearance;
        let sides:Vec<_>=ev.sides().iter().map(|s|json!([s.area.to_svg(),color(s.color(i.fill.unwrap_or_default()))])).collect();
        let ties:Vec<_>=related.get(&id).into_iter().flatten().map(|t|{
            let on=t.items().any(|id|e.selected().contains(&id));
            let state=if e.clashing().contains(&t.id) {"clash"} else if t.strength==Strength::Off {"off"} else {""};
            let tag=tags[&t.id];
            json!([t.id,tag.symbol(t.kind),tag.name(t.kind),t.members(),on,state,tag.hue])
        }).collect();
        json!({
            "ties":ties,
            "id":id,"name":i.name,"kind":i.kind.name(),"text":i.text().is_some(),"parent":i.parent,"group":i.group,
            "hidden":e.hidden(id),"selected":e.selected().contains(&id),
            "rect":rect(ev.rect),"clip":e.clip(id).map(rect),"mask":e.is_mask(id),
            "d":ev.outline().to_svg(),"source":ev.is_deformed().then(||ev.path.to_svg()),
            "fill":i.fill.map(color),"stroke":i.stroke.map(color),"width":i.width,
            "fillArea":ev.fill_area.as_ref().map(BezPath::to_svg),
            "strokeArea":ev.stroke_area.as_ref().map(BezPath::to_svg),
            "alpha":a.fill_alpha,"lineAlpha":a.stroke_alpha,"sides":sides,
            "cap":format!("{:?}",a.cap),"join":format!("{:?}",a.join),"align":format!("{:?}",a.align)
        })
    }).collect()
}

/// A line of the layers, like `12` or `g7` for a group.
fn line(e: &Editor, v: &Value) -> Option<Layer> {
    let text = v.as_str()?;
    if let Some(group) = text.strip_prefix('g') {
        let id = group.parse().ok()?;
        return e
            .doc()
            .groups()
            .contains_key(&id)
            .then_some(Layer::Group(id));
    }
    let id = text.parse().ok()?;
    let known = e.doc().items().any(|i| i.id == id);
    known.then_some(Layer::Item(id))
}
fn lines(e: &Editor, v: &Value) -> Vec<Layer> {
    let all = v.as_array().into_iter().flatten();
    all.filter_map(|v| line(e, v)).collect()
}
fn line_name(l: Layer) -> String {
    match l {
        Layer::Item(id) => id.to_string(),
        Layer::Group(id) => format!("g{id}"),
    }
}
/// Shapes of dragged lines.
fn held(e: &Editor, v: &Value) -> Vec<Id> {
    let all = lines(e, v).into_iter();
    all.flat_map(|l| e.layer_items(l)).collect()
}

// Numeric inputs and scrubbing use the same field definitions.
pub type Number = (Field, &'static str, &'static str, f64, f64);
pub fn numbers(e: &Editor) -> Vec<Number> {
    let Some(id) = e.primary() else {
        return letters::numbers(e);
    };
    let i = e.item(id);
    let mut out = Vec::new();
    let mut add = |section, label, f, value, step| out.push((f, section, label, value, step));
    if e.selected().len() == 1 {
        let r = i.rect;
        for (label, f, v) in [
            ("X", Field::X, r.x0),
            ("Y", Field::Y, r.y0),
            ("W", Field::W, r.width()),
            ("H", Field::H, r.height()),
        ] {
            add("Transform", label, f, v, 1.);
        }
        match *i.made_from().0 {
            Kind::Radial(s) => {
                for (label, f, v, step) in [
                    ("Count", Field::Count, s.count as f64, 0.2),
                    ("Rotate", Field::Rotation, s.rotation, 1.),
                    ("Outer", Field::Outer, s.outer, 0.01),
                    ("Inner", Field::Inner, s.inner, 0.01),
                    ("Round", Field::Round, s.roundness, 0.01),
                    ("Twist", Field::Twist, s.twist, 0.01),
                    ("Tip", Field::Tip, s.outer_tension, 0.01),
                    ("Valley", Field::Valley, s.inner_tension, 0.01),
                ] {
                    add("Radial", label, f, v, step);
                }
                if let Some(k) = e.radial_corner() {
                    add(
                        "Radial",
                        "Corner",
                        Field::CornerRound(k),
                        i.corner_overrides.get(&k).copied().unwrap_or(s.roundness),
                        0.01,
                    );
                }
            }
            Kind::Rectangle { radius } => {
                add("Rectangle", "Radius", Field::Radius, radius, 1.);
                for (k, label) in ["Top L", "Top R", "Btm R", "Btm L"].into_iter().enumerate() {
                    let round = k as u32;
                    add(
                        "Rectangle",
                        label,
                        Field::CornerRound(round),
                        i.made_from().1.get(&round).copied().unwrap_or(radius),
                        1.,
                    );
                }
            }
            Kind::Path(_) => {
                if let Some(v) = i.corner_radius() {
                    add("Corners", "Radius", Field::Radius, v, 1.)
                }
            }
            Kind::Superellipse(power) => add("Squircle", "Power", Field::Power, power, 0.1),
            _ => (),
        }
        if let Some(t) = e.tension_target().and_then(|k| e.tunni(k)) {
            let step = if t.tensions().is_some() { 0.01 } else { 1. };
            let [a, b] = t.tensions().unwrap_or_else(|| t.lengths());
            let names = if t.tensions().is_some() {
                ["Tension A", "Tension B"]
            } else {
                ["Length A", "Length B"]
            };
            add("Curve", names[0], Field::Tension(0), a, step);
            add("Curve", names[1], Field::Tension(1), b, step);
        }
        if let Some((angle, length)) = e.handle_value() {
            add("Handle", "Angle", Field::HandleAngle, angle, 1.);
            add("Handle", "Length", Field::HandleLength, length, 1.);
        }
        if let Some(axis) = e.symmetry_axis() {
            if axis.kind == SymmetryKind::Mirror {
                add(
                    "Symmetry",
                    "Axis angle",
                    Field::AxisAngle,
                    axis.angle(),
                    0.5,
                );
            }
            if axis.kind == SymmetryKind::Radial {
                add(
                    "Symmetry",
                    "Count",
                    Field::SymmetryCount,
                    axis.count as f64,
                    0.2,
                );
            }
        }
    }
    if let Some(v) = CENTER.get().and_then(|c| e.angle_at(c)) {
        add("Pivot rotate", "Angle", Field::Turn, v, 1.);
    }
    if let Some(n) = e.point_count() {
        add("Points", "Count", Field::Points, n as f64, 0.2);
    }
    if let Some((_, m)) = e.selected_metaball() {
        add("Metaball", "Reach", Field::Reach, m.reach, 1.);
        add("Metaball", "Soften", Field::Soften, m.soften, 1.);
        add("Metaball", "Smooth", Field::Smooth, m.smooth, 0.01);
    }
    if let Some((_, m)) = e.selected_morph() {
        add("Blend", "Weight", Field::BlendWeight, m.weight, 0.01);
    }
    for t in e.selected_relations() {
        if let Some((name, v)) = t.kind.measure().zip(e.relation_value(t.id)) {
            add("Relations", name, Field::Relation(t.id), v, 1.);
        }
    }
    for (name, f) in [
        ("Left", Field::WidthLeft),
        ("Right", Field::WidthRight),
        ("Position", Field::WidthPos),
    ] {
        if let Some(v) = e.width_field_value(f) {
            add("Width", name, f, v, 0.01);
        }
    }
    if let Some(s) = e.picked_serif() {
        for end in 0..2 {
            let flare = s.ends[end];
            let extra = if flare.radius > 0. || flare.wrap > 0. {
                if flare.mode == CurlMode::Circle {
                    &SerifParam::CURL[..6]
                } else {
                    &SerifParam::CURL[..]
                }
            } else if flare.thickness > 0. {
                &[SerifParam::Width][..]
            } else {
                &[]
            };
            for &param in SerifParam::END.iter().chain(extra) {
                add(
                    ["A", "B"][end],
                    param.name(),
                    Field::Serif(end, param),
                    s.get(end, param),
                    0.01,
                );
            }
        }
        let swell = SerifParam::Swell;
        add(
            "Serif",
            swell.name(),
            Field::Serif(0, swell),
            s.get(0, swell),
            0.01,
        );
    }
    if let Some(sk) = i.skeleton() {
        add(
            "Skeleton",
            "Vertical",
            Field::SkeletonVertical,
            sk.vertical,
            0.2,
        );
        add(
            "Skeleton",
            "Horizontal",
            Field::SkeletonHorizontal,
            sk.horizontal,
            0.2,
        );
        add("Skeleton", "Harai", Field::SkeletonHarai, sk.harai, 0.01);
        add("Skeleton", "Hane", Field::SkeletonHane, sk.hane, 0.01);
        add("Skeleton", "Uroko", Field::SkeletonUroko, sk.uroko, 0.01);
    }
    if !i.kind.frame() {
        add("Effects", "Min width", Field::MinWidth, i.min_width, 0.2);
    }
    for (index, d) in e.effect_list().unwrap_or_default().iter().enumerate() {
        for (p, v) in d.effect.numbers() {
            add(
                "Effect",
                p.name(),
                Field::Effect(index, p),
                v,
                if p.relative() { 0.01 } else { 1. },
            );
        }
    }
    add(
        "Fill",
        "Opacity",
        Field::Opacity(Channel::Fill),
        i.appearance.fill_alpha,
        0.01,
    );
    add("Stroke", "Width", Field::Width, i.width, 0.5);
    add(
        "Stroke",
        "Opacity",
        Field::Opacity(Channel::Stroke),
        i.appearance.stroke_alpha,
        0.01,
    );
    out.extend(letters::numbers(e));
    out
}

pub fn panel(e: &Editor, z: f64, cursor: Point) -> Value {
    let fields: Vec<_> = numbers(e)
        .into_iter()
        .map(|(f, s, l, v, step)| {
            json!([
                s,
                l,
                v,
                step,
                match f {
                    Field::Effect(k, _) => Some(k as u64),
                    Field::Relation(id) => Some(id),
                    _ => None,
                }
            ])
        })
        .collect();
    let effects: Vec<_> = e
        .effect_list()
        .unwrap_or_default()
        .iter()
        .map(|d| json!([d.effect.name(), d.hidden, d.effect.mode()]))
        .collect();
    let guides: Vec<_> = e.guides().iter().map(|g| [g.axis as f64, g.at]).collect();
    let tags = e.doc().relation_tags();
    let ties: Vec<_> = e
        .selected_relations()
        .map(|t| {
            json!([
                t.id,
                tags[&t.id].name(t.kind),
                t.strength.name(),
                e.clashing().contains(&t.id),
                match e.joining(t.id) {
                    Some(Joining::Add(n)) => n as i64,
                    Some(Joining::TakeOut(n)) => -(n as i64),
                    None => 0,
                },
                t.members(),
                tags[&t.id].hue
            ])
        })
        .collect();
    // Every relation of the document with what it holds.
    let links: Vec<_> = e
        .doc()
        .relations()
        .iter()
        .map(|t| {
            let mut items: Vec<Id> = Vec::new();
            for id in t.items() {
                if !items.contains(&id) {
                    items.push(id)
                }
            }
            let items: Vec<_> = items
                .into_iter()
                .map(|id| (id, e.can_leave(t.id, &[id])))
                .collect();
            json!([
                t.id,
                tags[&t.id].symbol(t.kind),
                tags[&t.id].name(t.kind),
                t.strength.name(),
                e.clashing().contains(&t.id),
                t.members(),
                items,
                tags[&t.id].hue
            ])
        })
        .collect();
    let relations: Vec<_> = RelationKind::ALL
        .iter()
        .map(|&k| (k.name(), e.can_relate(k)))
        .filter(|k| k.1 || e.selected().len() > 1 || e.anchors().len() > 1)
        .collect();
    let item = e.primary().map(|id| e.item(id));
    let widths: Vec<_> = e
        .width_overlays()
        .iter()
        .map(|w| {
            json!([
                w.spine.to_svg(),
                w.handles
                    .iter()
                    .map(|h| (point(h.at), point(h.center)))
                    .collect::<Vec<_>>()
            ])
        })
        .collect();
    let serif: Vec<_> = e
        .serif_handles()
        .iter()
        .map(|h| (point(h.at), point(h.origin)))
        .collect();
    let edges: Vec<_> = e.serif_edges().iter().map(|s| s.line.to_svg()).collect();
    let problems = e.report().flatten().map(|r| {
        r.problems
            .iter()
            .map(|p| (p.kind.name(), point(p.at), p.kept))
            .collect::<Vec<_>>()
    });
    let rounding: Vec<_> = e
        .round_grips(z, false)
        .into_iter()
        .map(|g| point(g.position(z)))
        .collect();
    let guide = e.axis_grips(z).into_iter().map(point).collect::<Vec<_>>();
    let parts: Vec<_> = e
        .doc()
        .parts()
        .iter()
        .map(|(&id, p)| (id, &p.name, e.doc().copies(id).count()))
        .collect();
    let groups: Vec<_> = e
        .doc()
        .groups()
        .iter()
        .map(|(&id, g)| (id, &g.name, g.parent, e.group_hidden(id)))
        .collect();
    let marks: Vec<_> = e
        .relation_marks()
        .iter()
        .map(|m| {
            json!([
                m.relation,
                m.text(),
                m.broken || e.clashing().contains(&m.relation),
                m.signs.iter().copied().map(point).collect::<Vec<_>>(),
                m.spans.iter().map(|a| a.map(point)).collect::<Vec<_>>(),
                tags[&m.relation].hue
            ])
        })
        .collect();
    let mut result = json!({
    "arrange":e.arrangeable(),"parts":parts,"groups":groups,"marks":marks,"connected":e.proportional_mode==ProportionalMode::Connected,
    "pivots":e.pivots().into_iter().map(point).collect::<Vec<_>>(),
    "center":CENTER.get().map(point),"smoothTurn":e.turning().is_empty().then(||e.turns_smoothly()),
    "copy":e.selected_copy().map(|c|(c.uses,c.recolored)),
    "curl":e.picked_serif().and_then(|s|s.ends.iter().find(|f|f.radius>0.).map(|f|f.mode as u8)),
    "gaps":e.curve_id().filter(|&id|e.item(id).fill.is_some()).map(|id|open_gaps(&e.eval(id).path).into_iter().map(|(a,b)|(point(a),point(b))).collect::<Vec<_>>()),
        "primary":e.primary(),"smart":e.smart,"mirror":e.mirror,"snap":e.snap,"proportional":e.proportional,
        "step":Camera{zoom:z,..Default::default()}.grid(),"guides":guides,"fields":fields,"effects":effects,
        "relations":relations,"ties":ties,"links":links,"group":e.selected_group(),"axis":guide,"rounding":rounding,
        "corners":e.radial_corner(),"clip":item.is_some_and(|i|matches!(i.kind,Kind::Frame{clip:true})),
        "edits":item.and_then(|i|i.point_edits()),"kind":e.selected_kind().flatten().map(|k|k.name()),
        "order":e.visible(Rect::new(-1e10,-1e10,1e10,1e10)),
        "widths":widths,"widthPreview":e.width_preview().map(|w|w.spine.to_svg()),
        "text":letters::panel(e),"serif":serif,"edges":edges,"style":e.serif_style().name(),"problems":problems
    });
    if cursor.is_finite() {
        result["edge"] = json!(e.serif_edge_at(cursor, z).map(|s| s.line.to_svg()));
    }
    result
}

fn shape(name: &str) -> Option<Kind> {
    let (count, inner, roundness, twist, outer_tension, inner_tension) = match name {
        "Frame" => return Some(Kind::Frame { clip: true }),
        "Rectangle" => return Some(Kind::Rectangle { radius: 0. }),
        "Ellipse" => return Some(Kind::Ellipse),
        "Squircle" => return Some(Kind::Superellipse(4.)),
        "Radial" => return Some(Kind::Radial(Radial::default())),
        "Star" => (5, 0.42, 0., 0., 0.8, 0.4),
        "Flower" => (7, 0.51, 1., 0., 0.54, 0.99),
        "Burst" => (21, 0.62, 0., 0., 0.9, 0.2),
        "Pinwheel" => (12, 0.32, 0.63, 0.84, 0.95, 0.28),
        _ => return None,
    };
    Some(Kind::Radial(Radial {
        count,
        inner,
        roundness,
        twist,
        outer_tension,
        inner_tension,
        ..Default::default()
    }))
}

/// The crossing marker under the pointer.
fn marker(e: &Editor, at: Point, z: f64) -> Option<Point> {
    let near = |p: &Point| p.distance(at) * z;
    let all = e.pivots().into_iter();
    all.min_by(|a, b| near(a).total_cmp(&near(b)))
        .filter(|p| near(p) <= 8.)
}
/// Keep the center while the pointer moves. At first, take the one next to it.
fn sync_center(e: &mut Editor, at: Point) {
    e.refresh_regions();
    let old = CENTER.get().unwrap_or(at);
    let turned = e.turn_center().filter(|c| c.distance(old) < 1e-3);
    let all = e.pivots().into_iter().chain(turned);
    CENTER.set(all.min_by(|a, b| a.distance(old).total_cmp(&b.distance(old))));
}
fn shape_at(e: &Editor, at: Point, z: f64) -> Option<Id> {
    e.hit(at, z).filter(|&id| !e.item(id).kind.frame())
}
fn click_pivot(e: &mut Editor, at: Point, z: f64, shift: bool) {
    let Some(id) = shape_at(e, at, z) else { return };
    if shift || !e.selected().contains(&id) {
        e.select(Some(id), shift)
    } else {
        e.turn_instead(id)
    }
    CENTER.set(None);
    sync_center(e, at);
}
/// The base handle, and those that would turn to match it.
fn handle_pair(e: &Editor, at: Point, z: f64) -> Option<(CurveTarget, Vec<CurveTarget>)> {
    let selected = e.selected_handles();
    let base = *selected.first()?;
    let hover = e
        .curve_at(at, z)
        .filter(|t| matches!(t, CurveTarget::Control(..)) && !selected.contains(t));
    Some((base, hover.map_or(selected[1..].to_vec(), |t| vec![t])))
}
/// What the native canvas shows for the pointer and the running drag.
fn overlay(e: &Editor, tool: &str, at: Point, z: f64, shift: bool, alt: bool) -> Value {
    let mut out = json!({});
    let idle = !e.dragging();
    match tool {
        "build" => {
            let (chosen, erase) = match e.building() {
                Some((chosen, erase)) => (chosen.to_vec(), erase),
                None if shift => (vec![], alt),
                None => (e.region_at(at).into_iter().collect(), alt),
            };
            let mut lines = e.erasing_strands().to_vec();
            if idle && erase && !shift {
                lines.extend(e.strand_at(at, z))
            }
            out["erase"] = json!(erase);
            if lines.is_empty() {
                let all = chosen.iter().map(|&k| e.regions()[k].path.to_svg());
                out["regions"] = json!(all.collect::<Vec<_>>());
            }
            let strand = |k: usize| (e.strands()[k].outline.to_svg(), e.strand_width(k));
            out["lines"] = json!(lines.into_iter().map(strand).collect::<Vec<_>>());
        }
        "pivot" => {
            let mut all: Vec<_> = e
                .turning()
                .iter()
                .map(|&id| e.eval(id).path.to_svg())
                .collect();
            if idle && marker(e, at, z).is_none() {
                let part = CENTER.get().and_then(|c| e.pivot_at(at, z, c));
                all.extend(part.map(|p| p.outline.to_svg()));
            }
            out["regions"] = json!(all);
        }
        "edit" => {
            let hover = match e.curve_at(at, z) {
                Some(CurveTarget::Anchor(k)) if idle => Some(k),
                _ => None,
            };
            if let Some(i) = e.influence(hover) {
                let round = i.mode == ProportionalMode::Distance && i.range > 0.;
                let centers: Vec<_> = i.centers.iter().copied().map(point).collect();
                let anchors: Vec<_> = i.anchors.iter().map(|&(p, w)| (point(p), w)).collect();
                out["influence"] = json!({"range":round.then_some(i.range),"centers":centers,
                    "anchors":anchors,"outline":i.outline.to_svg()});
            }
            if let (Some(id), Some((base, others))) = (e.curve_id(), handle_pair(e, at, z)) {
                let path = &e.eval(id).path;
                let place = |t: CurveTarget| {
                    let all = curve_handles(path);
                    let h = all.iter().find(|h| h.target == t)?;
                    Some((point(h.at), point(h.origin?), handle_angle(path, base, t)))
                };
                let all = std::iter::once(base).chain(others);
                out["pair"] = json!(all.filter_map(place).collect::<Vec<_>>());
            }
        }
        "text" if e.typing().is_none() => {
            let hover = e.text_at(at, z);
            out["text"] = json!(hover.map(|id| e.eval(id).outline().to_svg()));
        }
        "select" => {
            let near = idle && !alt && !shift && e.turn_at(at, z);
            let center = e.pivoting().map(|p| p.0);
            let center = center.or(e.bounds(true).filter(|_| near).map(|r| r.center()));
            out["turn"] = json!(center.map(|c| (at - c).atan2()));
            let over = || e.frame_handle_at(at, z).filter(|_| idle);
            out["scale"] = json!(match e.pulling().or_else(over) {
                Some(Handle::Corner(k)) => Some(if k % 2 == 0 { "nwse" } else { "nesw" }),
                Some(Handle::Side(k)) => Some(if k % 2 == 0 { "ns" } else { "ew" }),
                _ => None,
            });
            let kinks = e.morph_kinks().iter().filter(|_| e.scope().is_none());
            let kinks = kinks.map(|k| (point(k.at), format!("Kink {:.1}°", k.angle)));
            out["kinks"] = json!(kinks.collect::<Vec<_>>());
        }
        _ => (),
    }
    if let Some((p, angle)) = e.pivoting().filter(|_| e.pivot_moved()) {
        out["arm"] = json!([point(p), format!("{angle:.1}°")]);
    }
    if let Some(t) = e.transforming() {
        let value = e.handle_value();
        let mut text = match (t.kind, t.axis) {
            (Transform::Stretch, _) => {
                let length = value.map_or(String::new(), |v| format!("   L {:.1}", v.1));
                format!("× {:.2}{length}", t.factor)
            }
            (Transform::Rotate, _) => {
                let angle = value.map_or(String::new(), |v| format!("   →   {:.1}°", v.0));
                format!("{:+.1}°{angle}", t.angle.to_degrees())
            }
            (_, Some(0)) => format!("X  {:+.1}", t.delta.x),
            (_, Some(_)) => format!("Y  {:+.1}", t.delta.y),
            _ => format!("X  {:+.1}   Y  {:+.1}", t.delta.x, t.delta.y),
        };
        if e.parallel_to().is_some() {
            text += "   Parallel"
        }
        let slide = e.slide_along();
        if let Some((_, part)) = &slide {
            text = format!("Slide  {:.0}%", part * 100.)
        }
        let guide = slide.as_ref().map(|s| &s.0).or(e.parallel_to());
        out["transform"] = json!({"text":text,"pivot":point(t.pivot),"axis":t.axis,
            "arm":t.kind!=Transform::Grab,"parallel":guide.map(|p|p.to_svg())});
    }
    let inside = matches!(tool, "edit" | "serif" | "width" | "build");
    if let Some(c) = e.selected_copy().filter(|c| c.entered || inside) {
        let twins = e.twins(c.group);
        let twins = twins.iter().map(|&id| e.eval(id).outline().to_svg());
        out["twins"] = json!(twins.collect::<Vec<_>>());
    }
    out
}

/// Numbers that review scripts expect.
fn count(e: &Editor, what: &str) -> Option<f64> {
    let n = match what {
        "shapes" => e.doc().items().filter(|i| !i.kind.frame()).count(),
        "selected" => e.selected().len(),
        "handles" => e.selected_handles().len(),
        "serifs" => e.doc().items().map(|i| i.serifs().len()).sum(),
        "points" => e.anchors().len(),
        "anchors" => e.point_count().unwrap_or(0),
        "relations" => e.doc().relations().len(),
        "parts" => e.doc().parts().len(),
        "problems" => {
            let report = e.report().flatten()?;
            report.problems.iter().filter(|p| !p.kept).count()
        }
        "edits" => e.item(e.primary()?).point_edits()?.0,
        "angle" => return Some(e.handle_value()?.0),
        "unchanged" => ORIGINAL.with_borrow(|o| usize::from(o == e.doc())),
        _ => return None,
    };
    Some(n as f64)
}
fn open(e: &mut Editor, name: &str, data: &str) -> Result<(), String> {
    let doc = if name.ends_with(".svg") {
        import_svg(data)?
    } else {
        Document::decode(data)?
    };
    ORIGINAL.with_borrow_mut(|o| *o = doc.clone());
    start(e, "");
    *e = Editor::new(doc);
    e.smart = true;
    e.mirror = true;
    Ok(())
}
/// One step back from what is chosen, as the native Escape. False leaves the tool.
fn escape(e: &mut Editor, tool: &str) -> bool {
    if e.radial_corner().is_some() {
        e.edit_radial_corner(None);
        return true;
    }
    match tool {
        "select" if e.pinned().is_some() => e.toggle_pins().is_ok(),
        "select" => {
            if !e.leave_group() {
                e.select(None, false)
            }
            true
        }
        "serif" => e.clear_serif_handles() || e.clear_serif_edges(),
        "width" if e.selected_width_region().is_some() => {
            e.clear_width_selection();
            true
        }
        "edit" if e.report().is_some() => {
            e.close_report();
            true
        }
        _ => false,
    }
}

fn start(e: &mut Editor, name: &str) {
    pen_cancel();
    GRID.with_borrow_mut(|g| *g = None);
    CENTER.set(None);
    *e = match name {
        "Symbol studies" => Editor::new(Document::sample()),
        "Bézier" => sample(),
        _ => Editor::default(),
    };
    if name == "Symbol studies" {
        e.select(Some(3), false);
    }
    e.smart = true;
    e.mirror = true;
}

/// With copy, a move leaves the originals in place, as Alt does in Select.
#[unsafe(no_mangle)]
pub extern "C" fn motion(x: f64, y: f64, z: f64, shift: bool, alt: bool, ctrl: bool, copy: bool) {
    EDITOR.with_borrow_mut(|e| {
        let at = Point::new(x, y);
        if copy && e.drag_copy(at, z) {
            return;
        }
        e.from_center(alt);
        e.drag_with_modifiers(
            at,
            shift,
            Camera {
                zoom: z,
                ..Default::default()
            }
            .grid(),
            ctrl,
        );
    });
}

fn variants(e: &mut Editor, op: &str, n: usize, v: f64) -> Result<Value, String> {
    GRID.with_borrow_mut(|g| {
        if op == "variants" {
            *g = Some(e.variation_grid()?);
        }
        let grid = g.as_mut().ok_or("候補を開き直してください")?;
        match op {
            "cycle" => grid.cycle(n % 2),
            "adjust" => grid.adjust(n % 2, v as i32),
            "expandGrid" => {
                e.expand_variations(grid, std::array::from_fn(|k| n & (1 << k) != 0))?;
                *g = None;
                return Ok(Value::Null);
            }
            _ => (),
        }
        let cells: Vec<_> = (0..9)
            .map(|k| {
                let (i, ev) = grid.cell(k);
                json!([
                    ev.outline().to_svg(),
                    rect(ev.extent()),
                    i.fill.map(color),
                    i.stroke.map(color),
                    i.width
                ])
            })
            .collect();
        Ok(json!({"axes":[grid.axis(0),grid.axis(1)],"cells":cells}))
    })
}

/// What the context and radial menus need to know about the selection.
fn menu(e: &Editor) -> Value {
    let items: Vec<_> = e.selected().iter().map(|&id| e.item(id)).collect();
    let joints = e.selected_junctions();
    let lockable: Vec<_> = joints.iter().filter(|j| j.lockable).collect();
    let locked = !lockable.is_empty()
        && e.curve_id().is_some_and(|id| {
            let locks = &e.item(id).g2_locks;
            lockable.iter().all(|j| locks.contains(&j.index))
        });
    let relations: Vec<_> = RelationKind::ALL
        .into_iter()
        .map(|k| {
            let fits = e.can_relate(k);
            (k.name(), k.about(), fits, fits && e.related(k).is_some())
        })
        .collect();
    json!({
        "selected": items.len(),
        "anchors": e.anchors().len(),
        "sealed": e.sealed(),
        "frame": items.iter().any(|i| i.kind.frame()),
        "curve": e.curve_id().is_some(),
        "metaball": e.selected_metaball().is_some(),
        "blend": e.selected_morph().is_some(),
        "masked": masked(e),
        "combined": combined(e, Channel::Fill),
        "copy": e.selected_copy().is_some(),
        "group": e.selected_group().is_some(),
        "symmetric": e.symmetry_axis().is_some(),
        "nextMirror": e.mirroring().is_some_and(|m| m.count > 1),
        "lockable": !lockable.is_empty(),
        "locked": locked,
        "expandable": expandable(e),
        "inspecting": e.report().is_some(),
        "relations": relations,
    })
}
fn masked(e: &Editor) -> bool {
    let groups = e.doc().groups();
    let mut items = e.selected().iter().map(|&id| e.item(id));
    items.any(|i| e.doc().chain(i).any(|g| groups[&g].mask.is_some()))
}
/// Whether the selection looks different from what it was made from.
fn expandable(e: &Editor) -> bool {
    e.selected().iter().map(|&id| e.item(id)).any(|i| {
        !i.deformers().is_empty()
            || !i.serifs().is_empty()
            || !i.widths().is_empty()
            || i.skeleton().is_some()
            || i.min_width > 0.
    })
}
fn combined(e: &Editor, channel: Channel) -> Option<&'static str> {
    e.selected_effect(channel).map(|f| match f.operation {
        Operation::Union => "Union",
        Operation::Subtract => "Subtract",
        Operation::Intersect => "Intersect",
        Operation::Xor => "Exclude",
    })
}

/// What the panels beside the canvas have for the selection: how much of it is
/// in use and whether that opens the panel, or why there is nothing. The rules
/// are those of `panel_content` in the desktop version. `placing` is true while
/// the side that stays is chosen.
fn contents(e: &Editor, tool: &str, placing: bool) -> Value {
    let items = || e.selected().iter().map(|&id| e.item(id));
    let item = e.primary().map(|id| e.item(id));
    let (one, sealed) = (e.selected().len() == 1, e.sealed());
    let frame = items().any(|i| i.kind.frame());
    let outside = |g: Id| !(sealed && e.doc().copy_around(Some(g)).is_some());
    let metaball = e.selected_metaball().is_some_and(|m| outside(m.0));
    let blend = e.selected_morph().is_some_and(|m| outside(m.0));
    let edited = one && item.is_some_and(|i| i.point_edits().is_some());
    let points = !sealed && !edited && e.point_count().is_some();
    let outlined = |id: Id, closed| {
        let i = e.item(id);
        let path = matches!(i.kind, Kind::Path(_));
        path && if closed {
            i.text().is_none() && all_closed(e.eval(id).outline())
        } else {
            !all_closed(&e.eval(id).path)
        }
    };
    let all = |closed| item.is_some() && e.selected().iter().all(|&id| outlined(id, closed));
    let separates = !sealed && all(true);
    let elsewhere = [
        ("serif", items().map(|i| i.serifs().len()).sum::<usize>()),
        ("width", e.width_count()),
    ];
    let channels = [Channel::Fill, Channel::Stroke].map(|c| combined(e, c));

    let content = |kind| -> Result<(usize, bool), &str> {
        if kind == PanelKind::Tool {
            let settings = match tool {
                "text" | "build" | "pivot" | "serif" => true,
                "width" => e.selected_width_region().is_some(),
                "edit" => e.curve_id().is_some(),
                _ => false,
            };
            return settings
                .then_some((0, true))
                .ok_or("このツールに設定はありません");
        }
        let item = item.ok_or("図形を選択すると使えます")?;
        let inside = "Part の中に入ると使えます";
        match kind {
            PanelKind::Tool => unreachable!(),
            PanelKind::Shape => {
                let text = !sealed && tool != "text" && items().any(|i| i.text().is_some());
                if text || e.selected_copy().is_some() {
                    return Ok((0, true));
                }
                if sealed {
                    return Err(inside);
                }
                let numbers = one
                    && match item.made_from().0 {
                        Kind::Radial(_) | Kind::Rectangle { .. } | Kind::Superellipse(_) => true,
                        Kind::Path(_) => item.corner_radius().is_some_and(|r| r > 0.),
                        _ => false,
                    };
                // The other tools work on points and sides, not on these numbers.
                let front = tool == "select" || shape(tool).is_some();
                if numbers && front || edited || item.skeleton().is_some() {
                    return Ok((0, true));
                }
                (numbers || one || points && tool != "edit" || separates)
                    .then_some((0, false))
                    .ok_or("この図形だけの数値はありません")
            }
            PanelKind::Effects => {
                let own = !sealed && !frame;
                let joined = usize::from(metaball) + usize::from(blend);
                if !own && joined == 0 {
                    return Err(if sealed {
                        inside
                    } else {
                        "フレームには使えません"
                    });
                }
                let mut used = joined;
                let mut here = 0;
                if own {
                    used += items().map(|i| i.deformers().len()).max().unwrap_or(0);
                    used += usize::from(items().any(|i| i.min_width > 0.));
                    for (name, count) in elsewhere {
                        used += usize::from(count > 0);
                        // Its own numbers are in the panel of the tool.
                        here += usize::from(count > 0 && name == tool)
                    }
                }
                Ok((used, used > here))
            }
            PanelKind::Pathfinder => {
                let used = channels.iter().flatten().count();
                if sealed && e.selected_copy().is_some() {
                    return Err(inside);
                }
                if one && used == 0 {
                    return Err("図形を2つ以上選択すると使えます");
                }
                Ok((used, used > 0))
            }
            PanelKind::Relations | PanelKind::Symmetry if sealed => Err(inside),
            PanelKind::Relations | PanelKind::Symmetry if !matches!(tool, "select" | "edit") => {
                Err("Select と Direct selection で使えます")
            }
            PanelKind::Relations => {
                let mut ties: Vec<_> = e.selected_relations().map(|t| t.id).collect();
                ties.extend(e.clashing());
                ties.sort_unstable();
                ties.dedup();
                Ok((ties.len(), !ties.is_empty()))
            }
            PanelKind::Symmetry => {
                e.curve_id().ok_or("図形を1つだけ選択すると使えます")?;
                let used = usize::from(e.symmetry_axis().is_some());
                Ok((used, used > 0 || placing))
            }
        }
    };
    let panels: Vec<_> = PanelKind::ALL
        .into_iter()
        .map(|kind| match content(kind) {
            Ok((used, opens)) => json!({"name":kind.name(),"used":used,"opens":opens}),
            Err(lack) => json!({"name":kind.name(),"used":0,"opens":false,"lack":lack}),
        })
        .collect();
    json!({
        "panels": panels,
        "sealed": sealed,
        "frame": frame,
        "copy": e.selected_copy().map(|c| (c.uses, c.recolored, c.entered)),
        "group": e.selected_group().is_some(),
        "masked": masked(e),
        "expandable": expandable(e),
        "metaball": metaball,
        "blend": blend,
        "canMetaball": e.selected_metaball().is_none(),
        "canBlend": e.selected().len() == 2 && e.selected_morph().is_none(),
        "points": points && tool != "edit",
        "joins": e.selected().len() == 2 && tool != "edit" && all(false),
        "separates": separates,
        "path": item.is_some_and(|i| matches!(i.kind, Kind::Path(_))),
        "combined": channels,
        "lined": items().any(|i| i.stroke.is_some()),
        "elsewhere": elsewhere.into_iter().filter(|t| t.1 > 0 && t.0 != tool).collect::<Vec<_>>(),
        "mixed": e.effect_list().is_none(),
        "pinned": e.pinned(),
        "regions": !e.regions().is_empty() || !e.strands().is_empty(),
    })
}
/// Read or change where the panels are. Every step answers with the layout, and
/// `try` answers with what a step would lead to.
fn layout(args: &Value) -> Result<Value, String> {
    let wrong = |_| "パネルの配置を変えられませんでした".to_owned();
    let step = args[1].as_str().unwrap_or_default();
    let kind = || serde_json::from_value::<PanelKind>(args[2].clone()).map_err(wrong);
    LAYOUT.with_borrow_mut(|layout| {
        let mut next = layout.clone();
        match step {
            "read" => next = PanelLayout::decode(args[2].as_str().unwrap_or_default())?,
            "usual" => next = PanelLayout::default(),
            "place" | "try" => next.place(
                kind()?,
                serde_json::from_value(args[3].clone()).map_err(wrong)?,
            ),
            "fold" => next.fold(kind()?, !layout.folded(kind()?)),
            "show" => next.set_show(
                kind()?,
                serde_json::from_value(args[3].clone()).map_err(wrong)?,
            ),
            "reset" => next.reset(),
            _ => (),
        }
        let mut answer = json!(next);
        answer["usual"] = json!(next.is_usual());
        if step != "try" {
            *layout = next
        }
        Ok(answer)
    })
}
pub fn run(e: &mut Editor, args: &Value) -> Result<Value, String> {
    let op = args[0].as_str().unwrap_or_default();
    if let Some(result) = letters::run(e, op, args) {
        return result;
    }
    let label = args[1].as_str().unwrap_or_default();
    let n = args[1].as_u64().unwrap_or_default() as usize;
    let v = args[2].as_f64().unwrap_or_default();
    let id = n as Id;
    let checked = || e.doc().items().any(|i| i.id == id);
    let channel = if args[2] == "Stroke" {
        Channel::Stroke
    } else {
        Channel::Fill
    };
    let rgba = || args[1].as_u64().map(|c| c as u32);
    let at = Point::new(v, args[3].as_f64().unwrap_or_default());
    let z = args[4].as_f64().unwrap_or(1.);
    let shift = args[5] == true;
    let alt = args[6] == true;
    match op {
        "start" => start(e, label),
        "scene" => open(e, label, args[2].as_str().unwrap_or_default())?,
        "count" => return Ok(json!(count(e, label))),
        "overlay" => return Ok(overlay(e, label, at, z, shift, alt)),
        "escape" => return Ok(json!(escape(e, label))),
        "menu" => return Ok(menu(e)),
        "contents" => return Ok(contents(e, label, args[2] == true)),
        "layout" => return layout(args),
        // The menu acts on the shape it was opened on.
        "target" => {
            if let Some(hit) = e.hit(at, z)
                && !e.selected().contains(&hit)
            {
                e.select(Some(hit), false)
            }
        }
        "release" => {
            // A press that never moved is a click on what lies there.
            let click = e.pivoting().is_some() && !e.pivot_moved();
            if click && label == "select" {
                e.press(at, z, false)
            }
            e.finish();
            if label == "pivot" {
                if click && marker(e, at, z).is_none() {
                    click_pivot(e, at, z, shift)
                } else {
                    sync_center(e, at)
                }
            }
        }
        "options" => {
            return Ok(
                json!({"effects":Effect::all().map(|f|f.name()),"styles":SerifStyle::ALL.map(|s|s.name())}),
            );
        }
        "layer" if checked() => e.select_item(id, v != 0.),
        "groupLayer" => e.select_group(id, v != 0.),
        "hideGroup" => e.toggle_group_visible(id),
        "insertPart" => {
            e.insert_part(id, at);
        }
        "removePart" => e.remove_part(id)?,
        "mark" => e.press_mark(id, v as usize)?,
        "connected" => {
            e.proportional_mode = if e.proportional_mode == ProportionalMode::Distance {
                ProportionalMode::Connected
            } else {
                ProportionalMode::Distance
            }
        }
        "flipAt" => e.flip(e.flips_vertically(at) != shift)?,
        "pivot" => {
            sync_center(e, at);
            let hit = marker(e, at, z);
            if hit.is_some() {
                CENTER.set(hit)
            }
            let started = CENTER.get().is_some_and(|c| e.press_pivot(at, z, c));
            if !started && hit.is_none() {
                click_pivot(e, at, z, shift)
            }
        }
        "smoothTurn" => e.set_smooth_turn(n == 1),
        "resetLook" => e.reset_look()?,
        "pressPart" => {
            e.press_part(id, at, z);
        }
        "slide" => e.toggle_sliding()?,
        "diagnostics" => {
            let Some(id) = e.curve_id() else {
                return Ok(Value::Null);
            };
            let path = &e.eval(id).path;
            let comb = (n & 1 != 0).then(|| {
                let (a, b) = curvature_comb(path, z, 1.);
                [a.to_svg(), b.to_svg()]
            });
            // Locked joints stay visible, as in the native editor.
            let locks = &e.item(id).g2_locks;
            let joints: Vec<_> = junctions(path)
                .iter()
                .map(|j| (j, locks.contains(&j.index)))
                .filter(|&(_, locked)| locked || n & 2 != 0)
                .map(|(j, locked)| (point(j.at), format!("{:?}", j.continuity), locked))
                .collect();
            let rounds: Vec<_> = e
                .round_grips(z, true)
                .iter()
                .map(|g| point(g.position(z)))
                .collect();
            return Ok(json!({"comb":comb,"joints":joints,"rounds":rounds}));
        }
        "tunni" => {
            let hit = e.curve_at(at, z);
            let index = match hit {
                Some(CurveTarget::Segment(k, _)) => k,
                _ => n,
            };
            let t = e
                .pulling_tunni()
                .or((index > 0).then_some(index))
                .and_then(|i| e.tunni(i));
            if let Some(t) = t.filter(|t| t.near(at, 12. / z) || e.pulling_tunni().is_some()) {
                let gap = ((t.tips[0] - t.ends[0]) + (t.tips[1] - t.ends[1])).hypot() * z / 8.;
                let near = !matches!(hit, Some(CurveTarget::Control(..) | CurveTarget::Anchor(_)))
                    && t.distance(at) * z <= 6.;
                if gap >= 9. && t.tips[0].distance(t.tips[1]) * z >= 20.
                    || e.pulling_tunni().is_some()
                {
                    return Ok(json!([index, t.tips.map(point), near]));
                }
            }
            return Ok(Value::Null);
        }
        "pull" => {
            if shift {
                e.balance(Some(n))?;
            } else {
                e.press_tunni(at, n);
            }
        }
        "pair" => {
            if let Some(h @ CurveTarget::Control(..)) = e.curve_at(at, z) {
                e.toggle_handle(h);
                return Ok(json!(true));
            } else {
                return Ok(json!(false));
            }
        }
        "curl" => e.set_curl_mode(
            [
                CurlMode::Circle,
                CurlMode::Archimedean,
                CurlMode::Logarithmic,
            ][n % 3],
        )?,
        "tilt" => e.begin_serif_tilt(at, z)?,
        "serifTransform" => e.begin_serif_transform(
            match label {
                "Grab" => Transform::Grab,
                "Stretch" => Transform::Stretch,
                _ => Transform::Rotate,
            },
            at,
            z,
        )?,
        "visible" if checked() => e.toggle_visible(id),
        "clear" => e.clear_selection(),
        "rename" => e.command(Command::Rename(label.to_owned())),
        "raise" => e.command(Command::Raise),
        "lower" => e.command(Command::Lower),
        "duplicate" => e.command(Command::Duplicate),
        "copy" => e.copy(),
        "paste" => e.paste(),
        "group" => e.group()?,
        "ungroup" => e.ungroup()?,
        "enter" => return Ok(json!(e.enter_group(at, z))),
        "leave" => {
            e.leave_group();
        }
        "clip" => e.command(Command::Clip),
        "fitContent" => e.command(Command::FitContent),
        "mask" => e.mask()?,
        "unmask" => e.release_mask()?,
        "part" => e.make_part()?,
        "detach" => e.detach()?,
        "unique" => e.make_unique()?,
        "metaball" => e.metaball()?,
        "releaseBall" => e.release_metaball()?,
        "expandBall" => e.expand_metaball()?,
        "blend" => e.morph()?,
        "releaseBlend" => e.release_morph()?,
        "expandBlend" => e.expand_morph()?,
        "spread" => e.spread_morph(n)?,
        "flip" => e.flip(n != 0)?,
        "arrange" => {
            let how = Arrange::ALL
                .into_iter()
                .find(|a| format!("{a:?}").eq_ignore_ascii_case(label));
            e.arrange(how.ok_or("項目を選び直してください")?)?
        }
        "nudge" => {
            let d = Vec2::new(v, args[3].as_f64().unwrap_or_default());
            if n == 1 {
                e.nudge_points(d, shift);
            } else {
                e.nudge(d, shift);
            }
        }
        "snap" => e.snap = !e.snap,
        "smart" => e.smart = !e.smart,
        "mirror" => {
            e.mirror = !e.mirror;
            e.refresh_symmetry();
        }
        "nextMirror" => e.next_symmetry(),
        "proportional" => e.proportional = !e.proportional,
        "range" => e.scale_range(v),
        "create" => e.create_at(
            at,
            shape(label).ok_or("図形を選択してください")?,
            if label == "Frame" { 0xffffff } else { BLUE },
            z,
        ),
        "corners" => e.edit_radial_corner(e.radial_corner().is_none().then_some(0)),
        "resetCorners" => e.command(Command::ResetCorners),
        "set" | "scrub" => {
            let (f, _, _, old, _) = *numbers(e).get(n).ok_or("項目を選び直してください")?;
            if f == Field::Turn
                && let Some(c) = CENTER.get()
            {
                e.prepare_turn(c);
            }
            if op == "scrub" {
                e.begin_scrub(f, old)
            } else {
                e.command(Command::Set(f, v))
            }
        }
        "fill" => e.command(Command::Fill(rgba())),
        "stroke" => e.command(Command::Stroke(rgba())),
        "cap" => e.command(Command::LineCap(match label {
            "Round" => Cap::Round,
            "Square" => Cap::Square,
            _ => Cap::Butt,
        })),
        "join" => e.command(Command::LineJoin(match label {
            "Round" => Join::Round,
            "Bevel" => Join::Bevel,
            _ => Join::Miter,
        })),
        "align" => e.command(Command::LineAlign(match label {
            "Inside" => Align::Inside,
            "Outside" => Align::Outside,
            _ => Align::Center,
        })),
        "outline" => {
            e.outline_stroke()?;
        }
        "pathfinder" => e.pathfinder(
            channel,
            match label {
                "Union" => Some(Operation::Union),
                "Subtract" => Some(Operation::Subtract),
                "Intersect" => Some(Operation::Intersect),
                "Exclude" => Some(Operation::Xor),
                _ => None,
            },
        )?,
        "removePoints" => {
            if e.join_target().is_some() {
                return Err("Ctrl J で端点を結合するか、パスを1つだけクリックしてください".into());
            }
            if !e.delete_points() {
                return Err("開いたパスは2点、閉じたパスは3点が必要です".into());
            }
        }
        "divide" => {
            e.divide()?;
        }
        "builder" => {
            if label == "pivot" {
                sync_center(e, at)
            } else {
                e.refresh_regions()
            }
        }
        "leaveBuilder" => {
            CENTER.set(None);
            e.leave_builder()
        }
        "build" => {
            if (shift || !e.press_region(at, z, alt)?)
                && let Some(id) = shape_at(e, at, z)
            {
                e.select(Some(id), shift);
                e.refresh_regions()
            }
        }
        "anchor" => e.set_anchor_kind(
            AnchorKind::ALL
                .into_iter()
                .find(|k| k.name() == label)
                .ok_or("種類を選んでください")?,
        )?,
        "simplify" => {
            e.simplify()?;
        }
        "open" => e.open_path()?,
        "joinPaths" => e.join_paths()?,
        "makePath" => e.make_path()?,
        "resetEdits" => e.reset_edits()?,
        "discardEdits" => e.discard_edits()?,
        "tips" => {
            let hover = match e.curve_at(at, z) {
                Some(CurveTarget::Segment(k, _)) => Some(k),
                _ => None,
            };
            e.add_tips(hover)?;
        }
        "balance" => e.balance(None)?,
        "harmonize" => {
            e.harmonize()?;
        }
        "g2" => e.toggle_g2()?,
        "inspect" => {
            e.inspect()?;
        }
        "dismiss" => e.close_report(),
        "fix" => e.fix_problem(n)?,
        "keep" => e.keep_problem(n)?,
        "transform" => {
            e.cancel();
            if e.selected_handles().is_empty()
                && e.anchors().is_empty()
                && let Some(t @ CurveTarget::Control(..)) = e.curve_at(at, z)
            {
                e.select_handles(vec![t])
            }
            let kind = match label {
                "Rotate" => Transform::Rotate,
                "Grab" => Transform::Grab,
                _ => Transform::Stretch,
            };
            e.begin_transform(kind, at, z)?
        }
        "axis" => e.toggle_axis(n % 2),
        "handles" => {
            let (base, rest) =
                handle_pair(e, at, z).ok_or("先に、基準にするハンドルをクリックしてください")?;
            if rest.is_empty() {
                return Err(
                    "別のハンドルにポインターを重ねるか、Shift＋クリックしてください".into(),
                );
            }
            e.select_handles(std::iter::once(base).chain(rest.iter().copied()).collect());
            e.align_handles(
                base,
                &rest,
                if n == 0 {
                    Relation::Parallel
                } else {
                    Relation::Perpendicular
                },
            )?;
        }
        "relate" => e.relate(
            RelationKind::ALL
                .into_iter()
                .find(|k| k.name() == label)
                .ok_or("関係を選び直してください")?,
        )?,
        "strength" => e.set_strength(id, Strength::ALL[v as usize % 4])?,
        "removeRelation" => e.remove_relation(id),
        "joinRelation" => {
            e.join_or_leave(id)?;
        }
        "relationShapes" => e.select_related(id),
        "lifted" => {
            let layer = line(e, &args[1]).ok_or("移動先がもうありません")?;
            let all = e.lifted(layer).into_iter();
            return Ok(json!(all.map(line_name).collect::<Vec<_>>()));
        }
        // What is dragged, all other lines with their depths, a gap and a depth.
        "land" => {
            let moved = lines(e, &args[1]);
            let rows: Vec<_> = args[2]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| Some((line(e, &r[0])?, r[1].as_u64()? as usize)))
                .collect();
            let wish = |k: usize| args[k].as_u64().unwrap_or_default() as usize;
            let (gap, depth, to) = e.land_at(&moved, &rows, wish(3), wish(4));
            return Ok(json!({
                "gap":gap,"depth":depth,"into":to.container().map(line_name),
                "to":[to.frame.map(Layer::Item).map(line_name),to.group.map(Layer::Group).map(line_name),to.under.map(line_name)],
                "fault":e.can_land(&moved, to).err()
            }));
        }
        "stack" => {
            let moved = lines(e, &args[1]);
            let to = &args[2];
            let mut place = Landing::default();
            if let Some(Layer::Item(id)) = line(e, &to[0]) {
                place.frame = Some(id)
            }
            if let Some(Layer::Group(id)) = line(e, &to[1]) {
                place.group = Some(id)
            }
            place.under = line(e, &to[2]);
            e.move_layers(&moved, place)?
        }
        "canJoin" => return Ok(json!(e.can_join(id, &held(e, &args[2])).err())),
        "joinLayers" => {
            let shapes = held(e, &args[2]);
            e.join(id, &shapes)?
        }
        "takeOut" => e.leave(id, &[v as Id])?,
        "symmetric" | "plan" => {
            let kind = SymmetryKind::ALL[n % 3];
            let count = args[7].as_u64().unwrap_or(6).clamp(2, 64) as u32;
            if op == "plan" {
                return Ok(json!(e.plan_symmetry(kind, count, at)?.1.to_svg()));
            }
            e.make_symmetric(kind, count, at)?;
        }
        "releaseSymmetry" => e.release_symmetry(),
        "pins" => {
            e.toggle_pins()?;
        }
        "resetPins" => e.edit_effects(EffectEdit::ResetPins(n))?,
        "effect" => e.edit_effects(EffectEdit::Add(
            Effect::all()
                .into_iter()
                .nth(n)
                .ok_or("効果を選択してください")?,
        ))?,
        "removeFx" => e.edit_effects(EffectEdit::Remove(n))?,
        "toggleFx" => e.edit_effects(EffectEdit::Toggle(n))?,
        "earlier" => e.edit_effects(EffectEdit::Earlier(n))?,
        "later" => e.edit_effects(EffectEdit::Later(n))?,
        "mode" => e.edit_effects(EffectEdit::Mode(n, v != 0.))?,
        "expand" => e.edit_effects(EffectEdit::Expand)?,
        "serif" => {
            if !e.press_serif(at, z, shift, alt)? {
                let hit = e.hit(at, z).filter(|&k| !e.item(k).kind.frame());
                e.press_serif_marquee(at, z, shift, hit);
            }
        }
        "style" => e.set_serif_style(SerifStyle::ALL[n % 6])?,
        "swap" => e.swap_serifs()?,
        "flipSerif" => {
            e.flip_serifs()?;
        }
        "removeSerif" => e.remove_serifs()?,
        "width" => {
            if !e.press_width(at, 11. / z, alt) {
                return Err("閉じた図形の上でドラッグしてください".into());
            }
        }
        "addStop" => e.add_width_stop()?,
        "removeStop" => e.remove_width_stop()?,
        "removeRegion" => e.remove_width_region()?,
        "resetRegion" => e.reset_width_region()?,
        "svg" => {
            return Ok(json!(e.svg(if n == 1 {
                e.frame_for_export()
            } else {
                None
            })?));
        }
        "variants" | "cycle" | "adjust" | "expandGrid" => return variants(e, op, n, v),
        _ => return Err("選択を確認してください".into()),
    }
    Ok(json!(e.dragging()))
}

#[unsafe(no_mangle)]
pub extern "C" fn dispatch(len: usize) -> *const u8 {
    let result = INPUT.with_borrow(|input| {
        let args =
            serde_json::from_slice::<Value>(&input[..len.min(input.len())]).unwrap_or_default();
        EDITOR.with_borrow_mut(|e| run(e, &args))
    });
    OUTPUT.with_borrow_mut(|out| {
        out.clear();
        serde_json::to_writer(&mut *out, &result).unwrap();
        out.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Editor {
        let mut e = Editor::default();
        start(&mut e, "Symbol studies");
        assert_eq!(e.item(e.primary().unwrap()).name, "Bloom");
        assert!(e.smart && e.mirror);
        e
    }

    #[test]
    fn symbol_controls_and_creation_are_transactions() {
        let mut e = session();
        let original = e.doc().clone();
        for (command, p) in [
            (
                json!(["create", "Rectangle", 298, 275, 1]),
                Point::new(504., 314.),
            ),
            (json!(["scrub", 4]), Point::new(3., 0.)),
            (json!(["scrub", 7]), Point::new(-0.2, 0.)),
        ] {
            for cancel in [true, false] {
                assert_eq!(run(&mut e, &command).unwrap(), true);
                e.drag_to(p + Vec2::new(10., 0.), false, 0.);
                e.drag_to(p, false, 0.);
                assert_ne!(e.doc(), &original);
                if cancel {
                    e.cancel()
                } else {
                    e.finish();
                    e.undo()
                }
                assert_eq!(e.doc(), &original);
                assert!(!e.can_undo());
            }
        }
        for cancel in [true, false] {
            e.press(Point::new(441., 113.), 1., false);
            e.drag_to(Point::new(433., 132.), false, 0.);
            assert_ne!(&original, e.doc());
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo()
            }
            assert_eq!(&original, e.doc());
        }
    }

    #[test]
    fn variants_effects_and_export() {
        let mut e = session();
        let initial = e.doc().clone();
        let data = run(&mut e, &json!(["variants"])).unwrap();
        assert_eq!(data["cells"].as_array().unwrap().len(), 9);
        run(&mut e, &json!(["expandGrid", 3])).unwrap();
        assert_ne!(e.doc(), &initial);
        e.undo();
        assert_eq!(e.doc(), &initial);
        for k in 0..Effect::all().len() {
            run(&mut e, &json!(["effect", k])).unwrap();
            assert_eq!(
                panel(&e, 1., Point::ZERO)["effects"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            e.undo();
            assert_eq!(e.doc(), &initial);
        }
        let svg = run(&mut e, &json!(["svg", 1])).unwrap();
        assert!(svg.as_str().unwrap().contains("<svg"));
        run(&mut e, &json!(["start", "Blank"])).unwrap();
        assert!(paths(&e).is_empty());
    }

    #[test]
    fn menus_follow_the_selection() {
        let mut e = Editor::default();
        let art = include_str!("../../../../reviews/deform.svg");
        run(&mut e, &json!(["scene", "deform.svg", art])).unwrap();
        run(&mut e, &json!(["clear"])).unwrap();
        let ask = |e: &mut Editor, args: Value| run(e, &args).unwrap();
        assert_eq!(ask(&mut e, json!(["menu"]))["selected"], 0);

        // A shape that is not selected becomes the target. Empty space and
        // a shape that is selected already leave the selection alone.
        ask(&mut e, json!(["target", 0, 210, 180, 1]));
        let first = e.selected().to_vec();
        assert_eq!(first.len(), 1);
        ask(&mut e, json!(["target", 0, -50, -50, 1]));
        assert_eq!(e.selected(), first);
        let second = e.hit(Point::new(570., 200.), 1.);
        e.select(second, true);
        ask(&mut e, json!(["target", 0, 210, 180, 1]));
        let both = ask(&mut e, json!(["menu"]));
        assert_eq!(both["selected"], 2);
        assert_eq!(
            (&both["curve"], &both["frame"]),
            (&json!(false), &json!(false))
        );

        ask(&mut e, json!(["pathfinder", "Exclude", "Fill"]));
        assert_eq!(ask(&mut e, json!(["menu"]))["combined"], "Exclude");
        e.undo();

        e.select(Some(first[0]), false);
        let one = ask(&mut e, json!(["menu"]));
        assert_eq!(
            (&one["curve"], &one["expandable"]),
            (&json!(true), &json!(false))
        );
        let fixed = one["relations"].as_array().unwrap().last().unwrap();
        assert_eq!(fixed[0], "Fixed");
        assert_eq!((&fixed[2], &fixed[3]), (&json!(true), &json!(false)));
        ask(&mut e, json!(["effect", 1]));
        assert_eq!(ask(&mut e, json!(["menu"]))["expandable"], true);

        // Points that the outline cannot do without stay.
        let before = e.doc().clone();
        e.select_all_anchors();
        assert!(run(&mut e, &json!(["removePoints"])).is_err());
        assert_eq!(e.doc(), &before);
    }

    #[test]
    fn panels_open_for_what_is_in_use() {
        let mut e = Editor::default();
        let art = include_str!("../../../../reviews/deform.svg");
        run(&mut e, &json!(["scene", "deform.svg", art])).unwrap();
        run(&mut e, &json!(["clear"])).unwrap();
        // The panels that open, and those that have something to show.
        let ask = |e: &mut Editor, tool: &str, placing: bool| {
            let all = run(e, &json!(["contents", tool, placing])).unwrap();
            let names = |test: fn(&Value) -> bool| {
                let panels = all["panels"].as_array().unwrap().iter();
                let names = panels
                    .filter(|p| test(p))
                    .map(|p| p["name"].as_str().unwrap());
                names.collect::<Vec<_>>().join(" ")
            };
            (
                names(|p| p["opens"] == true),
                names(|p| p["lack"].is_null()),
            )
        };
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(ask(&mut e, "select", false), pair("", ""));
        assert_eq!(ask(&mut e, "text", false), pair("Tool", "Tool"));

        let first = e.hit(Point::new(210., 180.), 1.);
        e.select(first, false);
        let one = "Shape Effects Relations Symmetry";
        assert_eq!(ask(&mut e, "select", false), pair("", one));
        assert_eq!(ask(&mut e, "select", true).0, "Symmetry");
        assert_eq!(ask(&mut e, "edit", false).0, "Tool");
        run(&mut e, &json!(["effect", 1])).unwrap();
        assert_eq!(ask(&mut e, "select", false).0, "Effects");
        e.undo();

        e.select(e.hit(Point::new(570., 200.), 1.), true);
        run(&mut e, &json!(["pathfinder", "Union", "Fill"])).unwrap();
        let (opens, ready) = ask(&mut e, "select", false);
        assert_eq!(opens, "Pathfinder");
        assert!(ready.contains("Relations") && !ready.contains("Symmetry"));
    }
    #[test]
    fn a_panel_is_tried_before_it_moves() {
        let mut e = Editor::default();
        let mut step = |args: Value| run(&mut e, &args);
        let usual = step(json!(["layout", "usual"])).unwrap();
        assert_eq!(usual["usual"], true);
        let side = json!({"Column":{"side":"Left","inner":true}});
        let tried = step(json!(["layout", "try", "Effects", side])).unwrap();
        assert_eq!(
            (&tried["left"], &tried["usual"]),
            (&json!([["Effects"]]), &json!(false))
        );
        assert_eq!(step(json!(["layout"])).unwrap(), usual);
        let moved = step(json!(["layout", "place", "Effects", side])).unwrap();
        assert_eq!(moved, tried);
        let folded = step(json!(["layout", "fold", "Effects"])).unwrap();
        assert_eq!(folded["folded"], json!(["Effects"]));

        // The page keeps the answer as text and gives it back later.
        step(json!(["layout", "usual"])).unwrap();
        let back = step(json!(["layout", "read", folded.to_string()])).unwrap();
        assert_eq!(back, folded);
        for bad in [
            json!(["layout", "place", "Colors", side]),
            json!(["layout", "place", "Effects", "Left"]),
            json!(["layout", "read", "{}"]),
        ] {
            assert!(step(bad).is_err());
        }
        assert_eq!(step(json!(["layout"])).unwrap(), folded);
    }

    /// What the page does while a line of the layers or a relation is dragged.
    #[test]
    fn lines_are_stacked_and_join_relations() {
        let mut e = Editor::default();
        let mut ids = [0., 100., 200.].map(|x| {
            let r = Rect::new(x, 0., x + 40. + x / 10., 50.);
            let bar = Item::new(Kind::Rectangle { radius: 0. }, r, 0);
            e.insert(vec![bar], Vec2::ZERO);
            e.primary().unwrap()
        });
        // From the front.
        ids.reverse();
        let names = ids.map(|id| id.to_string());
        let order = |e: &Editor| -> Vec<Id> {
            let mut all: Vec<_> = e.doc().items().map(|i| i.id).collect();
            all.reverse();
            all
        };
        assert_eq!(order(&e), ids);
        let before = e.doc().clone();
        e.select(Some(ids[2]), false);
        let taken = run(&mut e, &json!(["lifted", names[2]])).unwrap();
        assert_eq!(taken, json!([names[2]]));
        let rows = json!([[names[0], 0], [names[1], 0]]);
        let land = run(&mut e, &json!(["land", taken, rows, 1, 3])).unwrap();
        assert_eq!((&land["gap"], &land["depth"]), (&json!(1), &json!(0)));
        assert_eq!(land["to"], json!([null, null, names[0]]));
        assert_eq!(land["fault"], Value::Null);
        assert_eq!(e.doc(), &before);
        run(&mut e, &json!(["stack", taken, land["to"]])).unwrap();
        assert_eq!(order(&e), [ids[0], ids[2], ids[1]]);
        e.undo();
        assert_eq!(e.doc(), &before);

        e.select(Some(ids[0]), false);
        e.select(Some(ids[1]), true);
        run(&mut e, &json!(["relate", "Equal width"])).unwrap();
        let links = |e: &Editor| panel(e, 1., Point::ZERO)["links"].clone();
        let tie = links(&e)[0][0].clone();
        assert!(
            links(&e)[0][6]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m[1] == false)
        );
        let ask = json!(["canJoin", tie, [names[0]]]);
        assert!(
            run(&mut e, &ask).unwrap().is_string(),
            "it is inside already"
        );
        let ask = json!(["canJoin", tie, [names[2]]]);
        assert_eq!(run(&mut e, &ask).unwrap(), Value::Null);
        run(&mut e, &json!(["joinLayers", tie, [names[2]]])).unwrap();
        assert_eq!(links(&e)[0][6].as_array().unwrap().len(), 3);
        run(&mut e, &json!(["takeOut", tie, ids[2]])).unwrap();
        assert_eq!(links(&e)[0][6].as_array().unwrap().len(), 2);
        assert!(run(&mut e, &json!(["takeOut", tie, ids[0]])).is_err());
    }

    /// The path of a tutorial step: open a scene, press, move and let go.
    #[test]
    fn scenes_and_alt_copies_come_back() {
        let ask = |args: Value| EDITOR.with_borrow_mut(|e| run(e, &args).unwrap());
        let art = include_str!("../../../../reviews/overlap.svg");
        ask(json!(["scene", "overlap.svg", art]));
        let same = || ask(json!(["count", "unchanged"])) == 1.;
        let shapes = || ask(json!(["count", "shapes"])).as_f64().unwrap();
        let first = shapes();
        assert!(same());
        let press = || crate::begin(110., 140., 1., true, true, false, false);
        let shift = |x, y| motion(x, y, 1., false, true, false, true);
        // A press that barely moves makes no copy.
        assert!(press());
        shift(111., 140.);
        assert!(same());
        for cancel in [true, false] {
            press();
            shift(150., 200.);
            shift(190., 330.);
            assert_eq!(shapes(), first + 1.);
            if cancel {
                crate::cancel()
            } else {
                ask(json!(["release", "select", 190, 330, 1, false]));
                assert_eq!(shapes(), first + 1.);
                crate::undo()
            }
            assert!(same());
            EDITOR.with_borrow(|e| assert!(!e.can_undo()));
        }
        assert_eq!(ask(json!(["count", "nothing"])), Value::Null);
    }
}

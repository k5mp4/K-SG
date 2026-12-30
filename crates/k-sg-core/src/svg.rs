use super::*;
use kurbo::{Affine, Shape};
use std::fmt::Write;

fn paint(c: Option<u32>) -> String {
    c.map_or("none".into(), |v| format!("#{v:06x}"))
}
impl Editor {
    /// Write into a fresh child directory. A second export never replaces previous files.
    pub fn export_frames(&self, parent: &std::path::Path) -> Result<std::path::PathBuf, String> {
        let frames: Vec<_> = self
            .doc()
            .items()
            .filter(|i| i.kind.frame() && !i.hidden)
            .collect();
        if frames.is_empty() {
            return Err("先にフレームを作成してください".into());
        }
        let dir = tempfile::Builder::new()
            .prefix("K-SG-")
            .tempdir_in(parent)
            .map_err(|e| e.to_string())?;
        for (index, frame) in frames.into_iter().enumerate() {
            let path = dir
                .path()
                .join(format!("frame-{:02}-{}.svg", index + 1, frame.id));
            save_atomic(&path, &self.svg(Some(frame.id))?)?;
        }
        Ok(dir.keep())
    }
    pub fn frame_for_export(&self) -> Option<Id> {
        if let Some(id) = self.primary() {
            return if self.item(id).kind.frame() {
                Some(id)
            } else {
                self.item(id).parent
            };
        }
        let mut frames = self.doc().items().filter(|i| i.kind.frame() && !i.hidden);
        let first = frames.next()?;
        frames.next().is_none().then_some(first.id)
    }
    pub fn svg(&self, frame: Option<Id>) -> Result<String, String> {
        let (r, ids) = if let Some(id) = frame {
            let f = self
                .doc()
                .items()
                .find(|i| i.id == id && i.kind.frame() && !i.hidden)
                .ok_or("フレームを選択してください")?;
            let mut ids = vec![id];
            ids.extend(
                self.doc()
                    .items()
                    .filter(|i| i.parent == Some(id) && !i.hidden)
                    .map(|i| i.id),
            );
            (f.rect, ids)
        } else {
            if let Some(id) = self.primary().filter(|id| self.item(*id).kind.frame()) {
                return self.svg(Some(id));
            }
            let mut extent: Option<Rect> = None;
            let mut ids = vec![];
            for i in self
                .doc()
                .items()
                .filter(|i| self.selected().contains(&i.id) && !self.hidden(i.id))
            {
                let e = self.eval(i.id);
                let pad = i.line_reach(e.outline());
                let shown = |a: &Option<BezPath>| a.as_ref().is_some_and(|p| !p.is_empty());
                let clipped = e.unmasked.is_some() || e.merged.is_some();
                if self.is_mask(i.id) || clipped && !shown(&e.fill_area) && !shown(&e.stroke_area) {
                    continue;
                }
                let rect = if e.merged.is_some() {
                    let areas = [&e.fill_area, &e.stroke_area].into_iter().flatten();
                    let boxes = areas.filter(|a| !a.is_empty()).map(|a| a.bounding_box());
                    boxes.reduce(|a, b| a.union(b)).unwrap_or(e.rect)
                } else if e.fill_area.is_some() || e.stroke_area.is_some() {
                    e.extent()
                } else {
                    e.outline().bounding_box().inflate(pad, pad)
                };
                let sides = e.sides().iter().filter(|s| !s.area.is_empty());
                let rect = sides.fold(rect, |r, s| r.union(s.area.bounding_box()));
                let ornaments = e.ornaments(i).map(|b| b.bounds);
                let bare = i.decor().is_some_and(|d| d.bare);
                let rect = if bare {
                    ornaments.reduce(|a, b| a.union(b)).unwrap_or(rect)
                } else {
                    ornaments.fold(rect, |r, b| r.union(b))
                };
                extent = Some(extent.map_or(rect, |e| e.union(rect)));
                ids.push(i.id);
            }
            (extent.ok_or("図形かフレームを選択してください")?, ids)
        };
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{0}" height="{1}" viewBox="0 0 {0} {1}">"#,
            r.width(),
            r.height()
        );
        let shift = Affine::translate(-r.origin().to_vec2());
        // Masks around the current item, outermost first.
        let mut open: Vec<Id> = vec![];
        for id in ids {
            // What happens inside of a metaball is part of its outline.
            let merged = self.merged(id);
            let mut around: Vec<_> = self
                .doc()
                .chain(self.item(id))
                .skip_while(|&g| merged.is_some_and(|m| m != g))
                .filter_map(|g| self.doc().active_mask(g, |m| !self.item(m).hidden))
                .collect();
            around.reverse();
            if around.contains(&id) || merged.is_some() && !self.eval(id).owner {
                continue;
            }
            let keep = open.iter().zip(&around).take_while(|(a, b)| a == b).count();
            for _ in keep..open.len() {
                out.push_str("\n</g>")
            }
            for m in &around[keep..] {
                let path = (shift * self.eval(*m).outline()).to_svg();
                write!(out, "\n<clipPath id=\"mask{m}\"><path d=\"{path}\" clip-rule=\"evenodd\"/></clipPath>\n<g clip-path=\"url(#mask{m})\">").unwrap()
            }
            open = around;
            let i = self.item(id);
            let e = self.eval(id);
            let decor = e.decor.as_ref().filter(|_| merged.is_none());
            if i.fill.is_none() && i.stroke.is_none() && decor.is_none() {
                continue;
            }
            let (fill_area, stroke_area) = match e.unmasked.as_deref() {
                Some([fill, stroke]) => (fill, stroke),
                None => (&e.fill_area, &e.stroke_area),
            };
            let outline = if let Some(g) = merged
                && self.doc().groups.get(&g).is_some_and(|g| g.morph.is_some())
            {
                self.morph_path(g).cloned()
            } else {
                e.merged_area().map(metaball::trace)
            };
            let a = i.appearance;
            let (cap, join) = (
                format!("{:?}", a.cap).to_lowercase(),
                format!("{:?}", a.join).to_lowercase(),
            );
            let stroke_fx = merged.is_none()
                && self.effects().iter().any(|fx| {
                    fx.channel == Channel::Stroke
                        && fx.sources.contains(&id)
                        && !self.hidden(fx.sources[0])
                });
            // SVG lines are always centered, so write the others as areas.
            let shape = outline.as_ref().unwrap_or(e.outline());
            let one_sided = !stroke_fx && i.line_side(shape) != Align::Center;
            let raw_stroke = if stroke_fx || one_sided {
                None
            } else {
                i.stroke
            };
            let fill = fill_area
                .as_ref()
                .map_or(i.fill, |p| (!p.is_empty()).then_some(i.fill).flatten());
            // The path itself, and again wherever symmetry shows it.
            let mut places = vec![Affine::IDENTITY];
            places.extend(decor.iter().flat_map(|d| d.twins.iter().copied()));
            if i.decor().is_some_and(|d| d.bare) {
                places.clear()
            }
            for place in places {
                let shift = shift * place;
                let mut emit = |p: &BezPath, f: Option<u32>, alpha: f64, s: Option<u32>| {
                    if p.is_empty() || (f.is_none() && s.is_none()) {
                        return;
                    }
                    let path = shift * p;
                    write!(out,"\n  <path d=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" stroke=\"{}\" stroke-width=\"{}\" fill-opacity=\"{}\" stroke-opacity=\"{}\" stroke-linecap=\"{}\" stroke-linejoin=\"{}\"/>",path.to_svg(),paint(f),paint(s),i.width,alpha,a.stroke_alpha,cap,join).unwrap();
                };
                if merged.is_none() && fill_area.is_none() {
                    for s in &e.relief {
                        emit(&s.area, i.fill.map(|c| s.color(c)), a.fill_alpha, None)
                    }
                }
                if outline.is_some() {
                    if i.fill.is_some() {
                        emit(shape, i.fill, a.fill_alpha, raw_stroke);
                    } else {
                        emit(shape, i.stroke, a.stroke_alpha, None);
                        continue;
                    }
                } else if let Some(area) = fill_area {
                    emit(area, fill, a.fill_alpha, None);
                    emit(e.outline(), None, 1., raw_stroke);
                } else {
                    emit(e.outline(), fill, a.fill_alpha, raw_stroke);
                }
                if stroke_fx && let Some(area) = stroke_area {
                    emit(area, i.stroke, a.stroke_alpha, None);
                }
                if one_sided && i.stroke.is_some() {
                    emit(&stroke_shape(i, shape), i.stroke, a.stroke_alpha, None);
                }
            }
            if let Some(d) = decor.filter(|d| !d.pieces.is_empty()) {
                write!(out, "\n  <g id=\"ornament{id}\">").unwrap();
                for p in &d.pieces {
                    let path = (shift * &p.path).to_svg();
                    write!(
                        out,
                        "\n    <path d=\"{path}\" fill=\"{}\" fill-rule=\"evenodd\"",
                        paint(Some(p.color))
                    )
                    .unwrap();
                    if p.alpha < 1. {
                        write!(out, " fill-opacity=\"{}\"", p.alpha).unwrap()
                    }
                    out.push_str("/>")
                }
                out.push_str("\n  </g>")
            }
        }
        for _ in open {
            out.push_str("\n</g>")
        }
        out.push_str("\n</svg>\n");
        Ok(out)
    }
}

fn number(s: &str) -> Result<f64, String> {
    s.trim()
        .trim_end_matches("px")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && n.abs() <= 1e10)
        .ok_or_else(|| format!("SVG の数値が正しくありません: {s}"))
}
fn numbers(s: &str) -> Result<Vec<f64>, String> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(number)
        .collect()
}
fn color(s: &str) -> Result<Option<u32>, String> {
    if s == "none" {
        return Ok(None);
    }
    let c = s
        .parse::<svgtypes::Color>()
        .map_err(|_| format!("対応していない塗りの指定です: {s}"))?;
    if c.alpha != 255 {
        return Err("対応していない SVG の不透明度です".into());
    }
    Ok(Some(u32::from_be_bytes([0, c.red, c.green, c.blue])))
}
#[derive(Clone, Copy)]
struct Style {
    appearance: Appearance,
    fill: Option<u32>,
    stroke: Option<u32>,
    width: f64,
    transform: Affine,
    group: Option<Id>,
}
fn read_node(
    n: roxmltree::Node,
    mut style: Style,
    d: &mut Document,
    depth: usize,
) -> Result<(), String> {
    if depth > 64 {
        return Err("SVG の入れ子が深すぎます".into());
    }
    let tag = n.tag_name().name();
    // Clip paths are read where they are used.
    if matches!(tag, "title" | "desc" | "metadata" | "clipPath") {
        return Ok(());
    }
    let mut mask = None;
    for a in n.attributes() {
        match a.name() {
            "clip-path" if a.value() != "none" => mask = Some(a.value()),
            "clip-path" => (),
            "fill" => style.fill = color(a.value())?,
            "stroke" => style.stroke = color(a.value())?,
            "fill-opacity" => style.appearance.fill_alpha = number(a.value())?,
            "stroke-opacity" => style.appearance.stroke_alpha = number(a.value())?,
            "stroke-linecap" => {
                style.appearance.cap = match a.value() {
                    "round" => Cap::Round,
                    "butt" => Cap::Butt,
                    "square" => Cap::Square,
                    _ => return Err("対応していない線端です".into()),
                }
            }
            "stroke-linejoin" => {
                style.appearance.join = match a.value() {
                    "round" => Join::Round,
                    "miter" => Join::Miter,
                    "bevel" => Join::Bevel,
                    _ => return Err("対応していない線の結合です".into()),
                }
            }
            "stroke-width" => style.width = number(a.value())?,
            "transform" => {
                let t = a
                    .value()
                    .parse::<svgtypes::Transform>()
                    .map_err(|e| e.to_string())?;
                style.transform *= Affine::new([t.a, t.b, t.c, t.d, t.e, t.f]);
            }
            "id" | "x" | "y" | "width" | "height" | "cx" | "cy" | "rx" | "ry" | "r" | "viewBox"
            | "d" | "points" | "version" | "fill-rule" | "clip-rule" => (),
            other => return Err(format!("対応していない SVG の属性です: {other}")),
        }
    }
    if let Some(reference) = mask {
        return read_masked(n, reference, style, d, depth);
    }
    read_content(n, style, d, depth)
}
/// A clipped element becomes a group with the clip path as its mask in front.
fn read_masked(
    n: roxmltree::Node,
    reference: &str,
    mut style: Style,
    d: &mut Document,
    depth: usize,
) -> Result<(), String> {
    let key = reference
        .trim()
        .strip_prefix("url(#")
        .and_then(|v| v.strip_suffix(')'));
    let clip = n
        .document()
        .descendants()
        .find(|c| c.tag_name().name() == "clipPath" && key.is_some() && c.attribute("id") == key)
        .ok_or("clip-path の参照先がありません")?;
    let mut shapes = clip
        .children()
        .filter(|c| c.is_element() && !matches!(c.tag_name().name(), "title" | "desc"));
    let (Some(shape), None) = (shapes.next(), shapes.next()) else {
        return Err("図形が1つだけの clipPath に対応しています".into());
    };
    if shape.tag_name().name() == "g"
        || clip.attributes().any(|a| match a.name() {
            "id" => false,
            "clipPathUnits" => a.value() != "userSpaceOnUse",
            _ => true,
        })
    {
        return Err("対応していない clipPath です".into());
    }
    let g = d.alloc();
    d.groups.insert(
        g,
        Group {
            name: n.attribute("id").unwrap_or("Mask").into(),
            parent: style.group,
            ..Default::default()
        },
    );
    style.group = Some(g);
    let count = d.items.len();
    if n.tag_name().name() == "g" {
        for child in n.children().filter(|c| c.is_element()) {
            read_node(child, style, d, depth + 1)?
        }
    } else {
        read_content(n, style, d, depth)?
    }
    if d.items.len() == count {
        return Ok(());
    }
    let mask = Style {
        fill: Some(0),
        stroke: None,
        appearance: Default::default(),
        ..style
    };
    read_node(shape, mask, d, depth + 1)?;
    // A clip path with its own clip path sits in a group and cannot be a mask.
    let last = d.items.last().filter(|i| i.group == Some(g));
    let id = last.ok_or("対応していない clipPath です")?.id;
    d.groups.get_mut(&g).unwrap().mask = Some(id);
    Ok(())
}
fn read_content(
    n: roxmltree::Node,
    mut style: Style,
    d: &mut Document,
    depth: usize,
) -> Result<(), String> {
    let tag = n.tag_name().name();
    let attr = |key: &str| number(n.attribute(key).unwrap_or("0"));
    let path = match tag {
        "g" | "svg" => {
            if tag == "svg" && depth > 0 {
                return Err("入れ子の svg 要素には対応していません".into());
            }
            if depth > 0 {
                let g = d.alloc();
                d.groups.insert(
                    g,
                    Group {
                        name: n.attribute("id").unwrap_or("Group").into(),
                        parent: style.group,
                        ..Default::default()
                    },
                );
                style.group = Some(g)
            }
            for child in n.children().filter(|c| c.is_element()) {
                read_node(child, style, d, depth + 1)?
            }
            return Ok(());
        }
        "path" => BezPath::from_svg(n.attribute("d").ok_or("パスのデータがありません")?)
            .map_err(|e| e.to_string())?,
        "rect" => {
            let rect =
                Rect::from_origin_size((attr("x")?, attr("y")?), (attr("width")?, attr("height")?));
            let (rx, ry) = (attr("rx")?, attr("ry")?);
            if rx != ry && rx * ry != 0. {
                return Err("縦横で半径が違う角丸には対応していません".into());
            }
            Kind::Rectangle { radius: rx.max(ry) }.path(rect)
        }
        "ellipse" | "circle" => {
            let (x, y) = if tag == "circle" {
                (attr("r")?, attr("r")?)
            } else {
                (attr("rx")?, attr("ry")?)
            };
            Kind::Ellipse.path(Rect::from_center_size(
                (attr("cx")?, attr("cy")?),
                (2. * x, 2. * y),
            ))
        }
        "polygon" | "polyline" => {
            let nums = numbers(n.attribute("points").unwrap_or(""))?;
            if nums.len() < 4 || nums.len() % 2 != 0 {
                return Err("SVG の点のデータが正しくありません".into());
            }
            let mut p = BezPath::new();
            p.move_to((nums[0], nums[1]));
            for v in nums[2..].as_chunks::<2>().0 {
                p.line_to((v[0], v[1]))
            }
            if tag == "polygon" {
                p.close_path()
            }
            p
        }
        _ => return Err(format!("対応していない SVG の要素です: {tag}")),
    };
    if n.children()
        .any(|c| c.is_element() && !matches!(c.tag_name().name(), "title" | "desc"))
    {
        return Err("対応していない SVG の子要素があります".into());
    }
    let path = style.transform * path;
    if !path.is_finite() || path.segments().next().is_none() {
        return Err("SVG のパスが正しくありません".into());
    }
    let (kind, r) = normalize_path(&path).ok_or("パスの大きさが正しくありません")?;
    let mut i = Item::new(kind, r, 0);
    i.appearance = style.appearance;
    i.fill = style.fill;
    i.stroke = style.stroke;
    i.group = style.group;
    i.width = style.width * style.transform.determinant().abs().sqrt();
    i.name = n.attribute("id").unwrap_or(tag).into();
    d.push(i);
    Ok(())
}
pub fn import_svg(text: &str) -> Result<Document, String> {
    let xml = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = xml.root_element();
    if root.tag_name().name() != "svg" {
        return Err("svg 要素で始まるファイルではありません".into());
    }
    let mut d = Document::default();
    read_node(
        root,
        Style {
            appearance: Default::default(),
            fill: Some(0),
            stroke: None,
            width: 1.,
            transform: Affine::IDENTITY,
            group: None,
        },
        &mut d,
        0,
    )?;
    d.prune_groups();
    d.validate()?;
    let content = d
        .items()
        .map(|i| i.rect)
        .reduce(|a, b| a.union(b))
        .ok_or("SVG に図形がありません")?;
    let rect = if let Some(v) = root.attribute("viewBox") {
        let values = numbers(v)?;
        if values.len() != 4 {
            return Err("viewBox が正しくありません".into());
        }
        Rect::from_origin_size((values[0], values[1]), (values[2], values[3]))
    } else if let (Some(w), Some(h)) = (root.attribute("width"), root.attribute("height")) {
        Rect::from_origin_size(Point::ZERO, (number(w)?, number(h)?))
    } else {
        content
    };
    let mut frame = Item::new(Kind::Frame { clip: true }, rect, 0);
    frame.fill = None;
    let id = d.push(frame);
    d.items.rotate_right(1);
    std::sync::Arc::make_mut(&mut d.items[0]).rect = rect - rect.origin().to_vec2();
    for item in &mut d.items[1..] {
        let i = std::sync::Arc::make_mut(item);
        i.parent = Some(id);
        i.rect = i.rect - rect.origin().to_vec2()
    }
    d.validate()?;
    Ok(d)
}

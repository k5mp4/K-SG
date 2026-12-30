//! Any SVG artwork as a brush. The importer of documents refuses what it cannot
//! keep, while this one takes the shapes and reports what it left out. Scripts
//! are never run, and nothing outside of the file is read.
use super::*;
use roxmltree::Node;

pub struct Imported {
    pub brush: Arc<Brush>,
    /// Parts of the file that a brush cannot show.
    pub skipped: Vec<String>,
}
const LARGEST: usize = 4 << 20;
const DEEPEST: usize = 48;
const SHAPES: usize = 4000;

type Rules = Vec<(String, String)>;
#[derive(Clone)]
struct Look {
    fill: Option<u32>,
    stroke: Option<u32>,
    width: f64,
    cap: Cap,
    join: Join,
    fill_alpha: f64,
    stroke_alpha: f64,
    alpha: f64,
    even: bool,
    shown: bool,
    color: u32,
    to: Affine,
    group: Option<Id>,
}
struct Sheet {
    /// Selector parts, specificity and declarations, from weak to strong.
    rules: Vec<(Selector, u32, Rules)>,
}
#[derive(Default)]
struct Selector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}
impl Selector {
    /// One element without its surroundings.
    fn read(text: &str) -> Option<(Self, u32)> {
        let text = text.trim();
        if text.is_empty() || text.contains([' ', '>', '+', '~', ':', '[']) {
            return None;
        }
        let mut out = Self::default();
        let mut rest = text;
        let end = rest.find(['.', '#']).unwrap_or(rest.len());
        if end > 0 && &rest[..end] != "*" {
            out.tag = Some(rest[..end].into())
        }
        rest = &rest[end..];
        while !rest.is_empty() {
            let end = rest[1..].find(['.', '#']).map_or(rest.len(), |n| n + 1);
            let name = rest[1..end].to_string();
            if rest.starts_with('.') {
                out.classes.push(name)
            } else {
                out.id = Some(name)
            }
            rest = &rest[end..]
        }
        let weight = u32::from(out.id.is_some()) * 10_000
            + out.classes.len() as u32 * 100
            + u32::from(out.tag.is_some());
        Some((out, weight))
    }
    fn fits(&self, n: Node) -> bool {
        let classes = n.attribute("class").unwrap_or("");
        self.tag.as_ref().is_none_or(|t| t == n.tag_name().name())
            && self
                .id
                .as_ref()
                .is_none_or(|i| n.attribute("id") == Some(i))
            && self
                .classes
                .iter()
                .all(|c| classes.split_whitespace().any(|v| v == c))
    }
}
fn declarations(text: &str) -> Rules {
    text.split(';')
        .filter_map(|d| {
            let (key, value) = d.split_once(':')?;
            let value = value.trim().trim_end_matches("!important").trim();
            Some((key.trim().to_ascii_lowercase(), value.to_string()))
        })
        .collect()
}
impl Sheet {
    fn read(root: Node) -> Self {
        let mut rules = Vec::new();
        let styles = root
            .descendants()
            .filter(|n| n.tag_name().name() == "style");
        for text in styles.filter_map(|n| n.text()) {
            let mut css = String::new();
            let mut rest = text;
            while let Some(k) = rest.find("/*") {
                css += &rest[..k];
                rest = rest[k..].find("*/").map_or("", |n| &rest[k + n + 2..])
            }
            css += rest;
            let mut rest = css.as_str();
            while let Some(open) = rest.find('{') {
                let head = rest[..open].rsplit(';').next().unwrap_or("").trim();
                let mut depth = 0;
                let close = rest[open..].char_indices().find_map(|(k, c)| {
                    depth += match c {
                        '{' => 1,
                        '}' => -1,
                        _ => 0,
                    };
                    (depth == 0).then_some(open + k)
                });
                let Some(close) = close else { break };
                if !head.starts_with('@') {
                    let body = declarations(&rest[open + 1..close]);
                    for part in head.split(',') {
                        if let Some((selector, weight)) = Selector::read(part)
                            && rules.len() < 4000
                        {
                            rules.push((selector, weight, body.clone()))
                        }
                    }
                }
                rest = &rest[close + 1..]
            }
        }
        rules.sort_by_key(|r| r.1);
        Self { rules }
    }
}
fn number(s: &str) -> Option<f64> {
    use svgtypes::LengthUnit::*;
    let v: svgtypes::Length = s.trim().parse().ok()?;
    let scale = match v.unit {
        None | Px => 1.,
        Pt => 4. / 3.,
        Pc => 16.,
        In => 96.,
        Cm => 96. / 2.54,
        Mm => 96. / 25.4,
        Em => 16.,
        Ex => 8.,
        svgtypes::LengthUnit::Percent => return Option::None,
    };
    Some(v.number * scale).filter(|v| v.is_finite() && v.abs() <= 1e8)
}
fn part_of(s: &str) -> Option<f64> {
    let s = s.trim();
    let v = match s.strip_suffix('%') {
        Some(v) => v.trim().parse::<f64>().ok()? / 100.,
        None => s.parse().ok()?,
    };
    v.is_finite().then_some(v.clamp(0., 1.))
}
struct Reader<'a, 'b> {
    sheet: Sheet,
    ids: HashMap<&'a str, Node<'a, 'b>>,
    doc: Document,
    skipped: Vec<String>,
    elements: usize,
    visits: usize,
}
impl<'a, 'b> Reader<'a, 'b> {
    fn skip(&mut self, what: &str) {
        if !self.skipped.iter().any(|s| s == what) && self.skipped.len() < 12 {
            self.skipped.push(what.into())
        }
    }
    fn paint(
        &mut self,
        value: &str,
        look: &Look,
        old: Option<u32>,
        alpha: &mut f64,
    ) -> Option<u32> {
        let value = value.trim();
        match value {
            "none" | "transparent" => return None,
            "currentColor" | "currentcolor" => return Some(look.color),
            "inherit" => return old,
            _ => (),
        }
        if let Some(rest) = value.strip_prefix("url(") {
            // The first color of a gradient stands for all of it.
            self.skip("gradient / pattern");
            let (key, other) = rest.split_once(')').unwrap_or((rest, ""));
            let key = key.trim_matches(['"', '\'', '#', ' ']);
            let stop = self
                .ids
                .get(key)
                .into_iter()
                .flat_map(|n| n.descendants())
                .find(|n| n.tag_name().name() == "stop")
                .map(|n| {
                    let style = declarations(n.attribute("style").unwrap_or(""));
                    let own = style.into_iter().find(|(k, _)| k == "stop-color");
                    own.map(|v| v.1)
                        .or(n.attribute("stop-color").map(Into::into))
                        .unwrap_or("#000".into())
                });
            let text = stop.unwrap_or(other.trim().to_string());
            return match text.parse::<svgtypes::Color>() {
                Ok(c) => Some(u32::from_be_bytes([0, c.red, c.green, c.blue])),
                Err(_) if text == "none" => None,
                Err(_) => Some(0x808080),
            };
        }
        match value.parse::<svgtypes::Color>() {
            Ok(c) => {
                *alpha = f64::from(c.alpha) / 255.;
                Some(u32::from_be_bytes([0, c.red, c.green, c.blue]))
            }
            Err(_) => old,
        }
    }
    fn set(&mut self, look: &mut Look, key: &str, value: &str) {
        if value == "inherit" {
            return;
        }
        match key {
            "color" => {
                if let Ok(c) = value.parse::<svgtypes::Color>() {
                    look.color = u32::from_be_bytes([0, c.red, c.green, c.blue])
                }
            }
            "fill" => {
                let mut alpha = 1.;
                look.fill = self.paint(value, look, look.fill, &mut alpha);
                look.alpha *= if look.fill.is_some() { alpha } else { 1. }
            }
            "stroke" => {
                let mut alpha = 1.;
                look.stroke = self.paint(value, look, look.stroke, &mut alpha);
                look.stroke_alpha *= alpha
            }
            "stroke-width" => look.width = number(value).unwrap_or(look.width).max(0.),
            "fill-opacity" => look.fill_alpha = part_of(value).unwrap_or(look.fill_alpha),
            "stroke-opacity" => look.stroke_alpha = part_of(value).unwrap_or(look.stroke_alpha),
            "opacity" => look.alpha *= part_of(value).unwrap_or(1.),
            "fill-rule" => look.even = value == "evenodd",
            "display" if value == "none" => look.shown = false,
            "visibility" => look.shown &= !matches!(value, "hidden" | "collapse"),
            "stroke-linecap" => {
                look.cap = match value {
                    "round" => Cap::Round,
                    "square" => Cap::Square,
                    _ => Cap::Butt,
                }
            }
            "stroke-linejoin" => {
                look.join = match value {
                    "round" => Join::Round,
                    "bevel" => Join::Bevel,
                    _ => Join::Miter,
                }
            }
            "stroke-dasharray" if value != "none" => self.skip("stroke-dasharray"),
            "clip-path" if value != "none" => self.skip("clip-path"),
            "mask" if value != "none" => self.skip("mask"),
            "filter" if value != "none" => self.skip("filter"),
            "transform" => {
                if let Ok(t) = value.parse::<svgtypes::Transform>() {
                    look.to *= Affine::new([t.a, t.b, t.c, t.d, t.e, t.f])
                }
            }
            _ => (),
        }
    }
    fn node(&mut self, n: Node<'a, 'b>, mut look: Look, depth: usize) -> Result<(), String> {
        self.visits += 1;
        if depth > DEEPEST || self.visits > 40_000 {
            return Err("SVG の入れ子が深すぎるか、要素が多すぎます".into());
        }
        let tag = n.tag_name().name();
        match tag {
            "title" | "desc" | "metadata" | "defs" | "style" | "symbol" | "linearGradient"
            | "radialGradient" | "clipPath" | "marker" | "namedview" => return Ok(()),
            "text" | "image" | "foreignObject" | "script" | "mask" | "filter" | "pattern"
            | "animate" | "animateTransform" | "video" | "audio" | "iframe" => {
                self.skip(tag);
                return Ok(());
            }
            _ => (),
        }
        for a in n.attributes().filter(|a| a.namespace().is_none()) {
            self.set(&mut look, a.name(), a.value())
        }
        let found: Vec<Rules> = {
            let rules = self.sheet.rules.iter();
            rules
                .filter(|(s, ..)| s.fits(n))
                .map(|(.., r)| r.clone())
                .collect()
        };
        let own = declarations(n.attribute("style").unwrap_or(""));
        for (key, value) in found.into_iter().flatten().chain(own) {
            self.set(&mut look, &key, &value)
        }
        if !look.shown {
            return Ok(());
        }
        let attr = |key: &str| n.attribute(key).and_then(number).unwrap_or(0.);
        let path = match tag {
            "svg" | "g" | "a" | "switch" => {
                if tag == "svg" && depth > 0 {
                    look.to *= Affine::translate((attr("x"), attr("y"))) * view(n)
                }
                if tag == "g" && n.children().filter(|c| c.is_element()).count() > 1 {
                    let g = self.doc.alloc();
                    let name = n.attribute("id").unwrap_or("Group");
                    self.doc.groups.insert(
                        g,
                        Group {
                            name: name.chars().take(60).collect(),
                            parent: look.group,
                            ..Default::default()
                        },
                    );
                    look.group = Some(g)
                }
                for child in n.children().filter(|c| c.is_element()) {
                    self.node(child, look.clone(), depth + 1)?
                }
                return Ok(());
            }
            "use" => {
                let link = n
                    .attributes()
                    .find(|a| a.name() == "href")
                    .map_or("", |a| a.value());
                // Only parts of this file count.
                let Some(target) = link
                    .strip_prefix('#')
                    .and_then(|k| self.ids.get(k))
                    .copied()
                else {
                    self.skip("use");
                    return Ok(());
                };
                look.to *= Affine::translate((attr("x"), attr("y")));
                if target.tag_name().name() == "symbol" {
                    look.to *= view(target);
                    for child in target.children().filter(|c| c.is_element()) {
                        self.node(child, look.clone(), depth + 1)?
                    }
                    return Ok(());
                }
                return self.node(target, look, depth + 1);
            }
            "path" => match BezPath::from_svg(n.attribute("d").unwrap_or("")) {
                Ok(p) => p,
                Err(_) => {
                    self.skip("path");
                    return Ok(());
                }
            },
            "rect" => {
                let (w, h) = (attr("width"), attr("height"));
                let r = Rect::from_origin_size((attr("x"), attr("y")), (w, h));
                let radius = |k: &str| n.attribute(k).and_then(number);
                let (x, y) = (radius("rx"), radius("ry"));
                let (x, y) = (x.or(y).unwrap_or(0.), y.or(x).unwrap_or(0.));
                rounded(r, x.clamp(0., w * 0.5), y.clamp(0., h * 0.5))
            }
            "circle" | "ellipse" => {
                let (x, y) = if tag == "circle" {
                    (attr("r"), attr("r"))
                } else {
                    (attr("rx"), attr("ry"))
                };
                let c = Point::new(attr("cx"), attr("cy"));
                Kind::Ellipse.path(Rect::from_center_size(c, (2. * x, 2. * y)))
            }
            "line" => {
                let mut p = BezPath::new();
                p.move_to((attr("x1"), attr("y1")));
                p.line_to((attr("x2"), attr("y2")));
                look.fill = None;
                p
            }
            "polygon" | "polyline" => {
                let points = n.attribute("points").unwrap_or("");
                let mut p = BezPath::new();
                for (k, v) in svgtypes::PointsParser::from(points).enumerate() {
                    if k == 0 { p.move_to(v) } else { p.line_to(v) }
                }
                if tag == "polygon" && !p.is_empty() {
                    p.close_path()
                }
                p
            }
            _ => {
                if n.tag_name().namespace() == Some("http://www.w3.org/2000/svg") {
                    self.skip(tag)
                }
                return Ok(());
            }
        };
        self.shape(n, path, look)
    }
    fn shape(&mut self, n: Node, path: BezPath, look: Look) -> Result<(), String> {
        let name = n.attribute("id").unwrap_or(n.tag_name().name());
        let mut item = Item::new(Kind::Ellipse, Rect::new(0., 0., 1., 1.), 0);
        item.name = name.chars().take(60).collect();
        item.group = look.group;
        item.fill = look.fill.filter(|_| look.fill_alpha * look.alpha > 0.);
        item.stroke = look.stroke.filter(|_| look.width > 0.);
        item.width = look.width.min(1024.);
        item.appearance = Appearance {
            fill_alpha: (look.fill_alpha * look.alpha).clamp(0., 1.),
            stroke_alpha: (look.stroke_alpha * look.alpha).clamp(0., 1.),
            cap: look.cap,
            join: look.join,
            align: Align::Center,
        };
        if item.fill.is_none() && item.stroke.is_none() {
            return Ok(());
        }
        let path = if item.fill.is_some() && !look.even {
            solid(path, false)
        } else {
            path
        };
        let [a, b, c, d, ..] = look.to.as_coeffs();
        let (s, t) = (a.hypot(b), c.hypot(d));
        let even = (s - t).abs() < 1e-3 * s.max(t) && (a * c + b * d).abs() < 1e-3 * s * t;
        // A line gets its width before the motion.
        if item.stroke.is_some() && !even {
            let line = stroke_shape(&item, &path);
            let mut second = item.clone();
            (second.fill, second.stroke) = (second.stroke, None);
            second.appearance.fill_alpha = second.appearance.stroke_alpha;
            item.stroke = None;
            if item.fill.is_some() {
                self.push(item, look.to * path)?
            }
            return self.push(second, look.to * line);
        }
        item.width = (item.width * s).min(1024.);
        self.push(item, look.to * path)
    }
    fn push(&mut self, mut item: Item, path: BezPath) -> Result<(), String> {
        self.elements += path.elements().len();
        if self.elements > Brush::ELEMENTS || self.doc.items.len() >= SHAPES {
            return Err("SVG の点が多すぎます。形を簡単にしてから読み込んでください".into());
        }
        if let Some((kind, rect)) = normalize_path(&path) {
            (item.kind, item.rect) = (kind, rect);
            self.doc.push(item);
        }
        Ok(())
    }
}
/// From the view box of an inner drawing to its size.
fn view(n: Node) -> Affine {
    let Some(v) = n
        .attribute("viewBox")
        .and_then(|v| v.parse::<svgtypes::ViewBox>().ok())
    else {
        return Affine::IDENTITY;
    };
    let size = |key: &str, home: f64| n.attribute(key).and_then(number).unwrap_or(home);
    let (w, h) = (size("width", v.w), size("height", v.h));
    let s = (w / v.w).min(h / v.h);
    let gap = Vec2::new(w - v.w * s, h - v.h * s) * 0.5;
    Affine::translate(gap) * Affine::scale(s) * Affine::translate((-v.x, -v.y))
}
fn rounded(r: Rect, x: f64, y: f64) -> BezPath {
    let mut p = BezPath::new();
    if x <= 0. || y <= 0. {
        return Kind::Rectangle { radius: 0. }.path(r);
    }
    let (a, b) = (x * 0.447_715_25, y * 0.447_715_25);
    p.move_to((r.x0 + x, r.y0));
    p.line_to((r.x1 - x, r.y0));
    p.curve_to((r.x1 - a, r.y0), (r.x1, r.y0 + b), (r.x1, r.y0 + y));
    p.line_to((r.x1, r.y1 - y));
    p.curve_to((r.x1, r.y1 - b), (r.x1 - a, r.y1), (r.x1 - x, r.y1));
    p.line_to((r.x0 + x, r.y1));
    p.curve_to((r.x0 + a, r.y1), (r.x0, r.y1 - b), (r.x0, r.y1 - y));
    p.line_to((r.x0, r.y0 + y));
    p.curve_to((r.x0, r.y0 + b), (r.x0 + a, r.y0), (r.x0 + x, r.y0));
    p.close_path();
    p
}
/// Artwork of an SVG file as a brush with editable curves.
pub fn import_brush(name: &str, text: &str) -> Result<Imported, String> {
    if text.len() > LARGEST {
        return Err("SVG が大きすぎます。4 MBまでのファイルを選んでください".into());
    }
    if text.contains("<!ENTITY") {
        return Err("ENTITY を使う SVG は読み込めません".into());
    }
    let options = roxmltree::ParsingOptions {
        // Many programs write a DOCTYPE. It is not followed.
        allow_dtd: true,
        nodes_limit: 200_000,
        ..Default::default()
    };
    let xml = roxmltree::Document::parse_with_options(text, options)
        .map_err(|_| "SVG として読み込めないファイルです")?;
    let root = xml.root_element();
    if root.tag_name().name() != "svg" {
        return Err("svg 要素で始まるファイルではありません".into());
    }
    let mut reader = Reader {
        sheet: Sheet::read(root),
        ids: xml
            .descendants()
            .filter_map(|n| Some((n.attribute("id")?, n)))
            .collect(),
        doc: Document::default(),
        skipped: vec![],
        elements: 0,
        visits: 0,
    };
    let look = Look {
        fill: Some(0),
        stroke: None,
        width: 1.,
        cap: Cap::Butt,
        join: Join::Miter,
        fill_alpha: 1.,
        stroke_alpha: 1.,
        alpha: 1.,
        even: false,
        shown: true,
        color: 0,
        to: Affine::IDENTITY,
        group: None,
    };
    reader.node(root, look, 0)?;
    let mut doc = reader.doc;
    doc.prune_groups();
    if doc.items.is_empty() {
        return Err("SVG に使える図形がありません".into());
    }
    let colors: std::collections::BTreeSet<_> = doc
        .items()
        .flat_map(|i| [i.fill, i.stroke])
        .flatten()
        .collect();
    let part = Part {
        name: name.chars().take(60).collect(),
        items: doc.items,
        combinations: vec![],
        groups: doc.groups,
    };
    let mut brush = Brush::new(name, part).ok_or("SVG の図形の大きさが正しくありません")?;
    brush.kept = true;
    brush.plan.colors = colors.len() > 1;
    Ok(Imported {
        brush: Arc::new(brush),
        skipped: reader.skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(body: &str) -> Imported {
        import_brush(
            "Test",
            &format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 100 100">{body}</svg>"#),
        )
        .unwrap()
    }
    fn boxes(i: &Imported) -> Vec<Rect> {
        i.brush.part.items.iter().map(|i| i.rect).collect()
    }
    #[test]
    fn all_shapes_become_curves() {
        let i = read(
            r##"<rect x="1" y="2" width="30" height="20" rx="4" ry="8"/><circle cx="50" cy="50" r="10"/>
            <ellipse cx="50" cy="50" rx="20" ry="5"/><polygon points="0,0 10,0 5,8"/>
            <polyline points="0 0 10 0 5 8" fill="none" stroke="red"/>
            <line x1="0" y1="0" x2="50" y2="0" stroke="#00f" stroke-width="2mm"/>
            <path d="M0 0h10v10h-10zM2 2v6h6v-6z"/>"##,
        );
        assert_eq!(i.brush.part.items.len(), 7);
        assert!(i.skipped.is_empty());
        assert!((boxes(&i)[1].width() - 20.).abs() < 1e-6);
        assert!((boxes(&i)[2].height() - 10.).abs() < 1e-6);
        let line = &i.brush.part.items[5];
        assert!(line.fill.is_none() && (line.width - 7.559).abs() < 0.01);
        // The hole stays open.
        let ring = &i.brush.part.items[6];
        let path = ring.kind.path(ring.rect);
        assert!(!planar::covered(&path, Point::new(5., 5.)));
        assert!(planar::covered(&path, Point::new(1., 5.)));
    }
    #[test]
    fn nonzero_overlaps_stay_filled() {
        let body = "M0 0H20V20H0ZM10 10H30V30H10Z";
        let i = read(&format!(
            r#"<path d="{body}"/><path fill-rule="evenodd" d="{body}"/>"#
        ));
        let at = |k: usize| {
            let v = &i.brush.part.items[k];
            planar::covered(&v.kind.path(v.rect), Point::new(15., 15.))
        };
        assert!(at(0) && !at(1))
    }
    #[test]
    fn styles_groups_and_references_apply() {
        let i = read(
            r##"<style>/* a */ .a{fill:#ff0000} #b{fill:rgb(0,0,255)} @media print{.a{fill:#fff}} path.a{opacity:.5}</style>
            <defs><path id="s" d="M0 0H10V10H0Z"/></defs>
            <g transform="translate(10 20) scale(2)" id="G"><path class="a" d="M0 0H10V10H0Z"/>
            <path class="a" id="b" style="fill:lime" d="M0 0H10V10H0Z"/><use xlink:href="#s" x="20"/></g>
            <path display="none" d="M0 0H900V900H0Z"/><g opacity=".5"><circle r="3" fill-opacity=".5"/></g>"##,
        );
        let v = &i.brush.part.items;
        assert_eq!(v.len(), 4);
        assert_eq!((v[0].fill, v[1].fill), (Some(0xff0000), Some(0x00ff00)));
        assert_eq!(v[0].appearance.fill_alpha, 0.5);
        assert_eq!(v[0].rect, Rect::new(10., 20., 30., 40.));
        assert_eq!(v[2].rect, Rect::new(50., 20., 70., 40.));
        assert!(v[0].group.is_some() && v[0].group == v[2].group);
        assert_eq!(v[3].appearance.fill_alpha, 0.25);
        assert!(i.brush.plan.colors)
    }
    #[test]
    fn active_and_outside_content_is_left_out() {
        let i = read(
            r##"<script>alert(1)</script><image href="https://example.com/a.png"/><use href="other.svg#x"/>
            <text>Hi</text><path onclick="x()" d="M0 0H10V10H0Z"/>"##,
        );
        assert_eq!(i.brush.part.items.len(), 1);
        assert_eq!(i.skipped, ["script", "image", "use", "text"]);
        let bad = |t: &str| import_brush("x", t).is_err();
        assert!(bad("<!DOCTYPE svg [<!ENTITY a \"b\">]><svg/>"));
        assert!(bad("<svg xmlns='http://www.w3.org/2000/svg'/>") && bad("text"));
        // A file that refers to itself ends with an error.
        assert!(bad(
            "<svg xmlns='http://www.w3.org/2000/svg'><g id='a'><use href='#a'/></g></svg>"
        ))
    }
    #[test]
    fn a_doctype_of_a_drawing_program_is_fine() {
        let text = "<?xml version=\"1.0\"?><!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\"><svg xmlns=\"http://www.w3.org/2000/svg\"><path transform=\"scale(1 3)\" fill=\"none\" stroke=\"#123456\" stroke-width=\"2\" d=\"M0 0H10\"/></svg>";
        let i = import_brush("x", text).unwrap();
        let v = &i.brush.part.items[0];
        // A stretched line is as thick as it looks.
        assert!((v.rect.height() - 6.).abs() < 1e-6 && v.fill == Some(0x123456))
    }
}

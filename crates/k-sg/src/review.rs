//! Review scenes: short scripts that prepare artwork, replay input, and take pictures.
//! Run with `--review [scene]` to try them by hand or `--review-capture [scene]`
//! to save pictures. Normal editing never reads the scripts.
use super::*;
use crate::ornaments::{NewOrnament, OrnamentAction, Reach};
use gpui::{
    AsyncWindowContext, HighlightStyle, Keystroke, PlatformInput, StyledText, WeakEntity, div,
    point, rgb,
};
use std::{path::Path, time::Duration};

const FOLDER: &str = "reviews";
const OUTPUT: &str = "target/review";

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Key(String),
    /// Modifiers held during the following pointer events.
    Hold(String),
    Move(Point),
    Down(Point),
    Drag(Point),
    Up,
    /// Notches of the mouse wheel. Positive zooms in.
    Wheel(f64),
    /// Explain the next steps while a demo plays.
    Say(String),
    /// Light up this hint while a demo plays. 0 lights none.
    Hint(usize),
    /// Press twice, as in a double click.
    Twice(Point),
    Shot(String),
    Shapes(usize),
    Points(usize),
    /// Anchors of all selected paths.
    Anchors(usize),
    /// Panels cannot be scripted, so set this field directly.
    SetAnchors(f64),
    SetField(Field, f64),
    Blend(BlendStep),
    Curve(CurveStep),
    Tie(TieStep),
    /// Relations in the document.
    Relations(usize),
    /// Open problems of the last inspection.
    Problems(usize),
    /// Edited points in use on a shape with numbers.
    Edits(usize),
    SetSide(Align),
    Arrange(Arrange),
    Lift(LiftStep),
    Part(PartStep),
    Parts(usize),
    Effect(EffectEdit),
    SerifStyle(SerifStyle),
    CurlMode(CurlMode),
    /// Exchange both ends of the chosen endings.
    SwapSerif,
    Serifs(usize),
    /// Open or close the effects to choose from.
    AddEffect,
    /// Direction of the base handle in degrees.
    Angle(f64),
    Selected(usize),
    Handles(usize),
    Unchanged,
    Fill(u32),
    /// Hand over letters like an input method. True leaves them marked.
    Type(String, bool),
    /// A sans serif or serif font with Japanese letters, and its style.
    Font(bool, String),
    Letters(letters::LetterStep),
    Content(String),
    /// The button of the tool, which has no key.
    OrnamentTool,
    Ornament(OrnamentAction),
    /// A built-in brush by its key, as in `presets`.
    Brush(String),
    /// Take a file as if it was dropped on the window.
    BrushFile(String),
    /// Save and open the document again.
    Reload,
    /// Scroll the inspector and the panels down by this much.
    Panel(f64),
    Dock(DockStep),
    /// The panels beside the canvas, in the usual order.
    Panels(Vec<PanelKind>),
    Theme,
    /// Open or control the context / radial menus in a desktop review scene.
    Menu(MenuStep),
    Ornaments(usize),
    /// Visible copies of brushes on the selected path, and those with changes.
    Copies(usize),
    Changed(usize),
    Brushes(usize),
}
/// Lines of the left panel. Those of the layers and of the relations count from
/// 1, as they are shown at that moment.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LiftStep {
    Take(Line),
    /// To a line, and so far to the side of it.
    Carry(Line, f64),
    Drop,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Layer(usize),
    Relation(usize),
    Canvas,
}
/// Panels beside the canvas. They are held like the lines of the left panel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DockStep {
    Take(PanelKind),
    /// To the side of the canvas.
    Side(PanelSide),
    /// Above another panel, or below it.
    Beside(PanelKind, bool),
    /// Over the canvas, from its corner in pixels.
    Float(f64, f64),
    Drop,
    /// Escape puts the panel back.
    Leave,
    Toggle(PanelKind),
    Fold(PanelKind),
    Reset,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum MenuStep {
    Context(Point),
    Sub(crate::menus::Submenu),
    Radial(Point),
    Flick(Vec2),
    Close,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum BlendStep {
    Create,
    Release,
    Expand,
    Spread,
}
/// Buttons for relations and symmetry. Relations count from 1, as the inspector
/// lists those of the selection.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TieStep {
    Relate(RelationKind),
    Strength(usize, Strength),
    Value(usize, f64),
    Remove(usize),
    Join(usize),
    Shape(SymmetryKind),
    ReleaseSymmetry,
}
/// Buttons for curves and anchors.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CurveStep {
    Kind(AnchorKind),
    Balance,
    Problem(ProblemStep),
    Edits(EditsStep),
    /// Degrees for the crossing of the pivot tool.
    Turn(f64),
    SmoothTurn(bool),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum PartStep {
    Unique,
    Detach,
    Reset,
    /// Drag the first part from the list to this point.
    Place(Point),
}
#[derive(Clone, Debug, Default)]
struct Scene {
    name: String,
    genre: String,
    tool: String,
    title: String,
    art: String,
    hints: Vec<String>,
    /// Always runs, so that a reviewer starts with the right tool and selection.
    setup: Vec<Step>,
    demo: Vec<Step>,
}
impl Scene {
    fn parse(name: &str, text: &str) -> Result<Self, String> {
        let mut scene = Self {
            name: name.into(),
            ..Self::default()
        };
        let mut demo = false;
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            let fail = |why: &str| format!("{name}, line {}: {why}: {line}", i + 1);
            let at = || {
                let v: Vec<f64> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
                match v[..] {
                    [x, y] => Ok(Point::new(x, y)),
                    _ => Err(fail("expected X Y")),
                }
            };
            let steps = if demo {
                &mut scene.demo
            } else {
                &mut scene.setup
            };
            match word {
                "title" => scene.title = rest.into(),
                "open" => scene.art = rest.into(),
                "try" => scene.hints.push(rest.into()),
                // web/build.ps1 leaves these scenes out of the browser version.
                "desktop" if !demo => {}
                "demo" => demo = true,
                "key" => {
                    Keystroke::parse(rest).map_err(|_| fail("unknown key"))?;
                    steps.push(Step::Key(rest.into()))
                }
                "hold" => {
                    modifiers(rest).ok_or_else(|| fail("unknown modifier"))?;
                    steps.push(Step::Hold(rest.into()))
                }
                "move" => steps.push(Step::Move(at()?)),
                "down" => steps.push(Step::Down(at()?)),
                "drag" => steps.push(Step::Drag(at()?)),
                "wheel" => steps.push(Step::Wheel(rest.parse().map_err(|_| fail("notches"))?)),
                "up" => steps.push(Step::Up),
                "say" => steps.push(Step::Say(rest.into())),
                "step" => {
                    let k = rest.parse().map_err(|_| fail("place"))?;
                    if k > scene.hints.len() {
                        return Err(fail("no such hint"));
                    }
                    steps.push(Step::Hint(k))
                }
                "double" => steps.push(Step::Twice(at()?)),
                "click" => steps.extend([Step::Down(at()?), Step::Up]),
                "shot" if !rest.is_empty() => steps.push(Step::Shot(rest.replace(' ', "-"))),
                "width" | "minimum" | "vertical" | "horizontal" | "harai" | "hane" | "uroko" => {
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    let field = match word {
                        "width" => Field::Width,
                        "minimum" => Field::MinWidth,
                        "vertical" => Field::SkeletonVertical,
                        "horizontal" => Field::SkeletonHorizontal,
                        "harai" => Field::SkeletonHarai,
                        "hane" => Field::SkeletonHane,
                        _ => Field::SkeletonUroko,
                    };
                    steps.push(Step::SetField(field, value))
                }
                "kind" => steps.push(Step::Curve(CurveStep::Kind(
                    AnchorKind::ALL
                        .into_iter()
                        .find(|k| k.name().eq_ignore_ascii_case(rest))
                        .ok_or_else(|| fail("unknown kind"))?,
                ))),
                "drop" => steps.push(Step::Lift(LiftStep::Drop)),
                "lift" | "carry" => {
                    let mut words = rest.split(' ');
                    let list = words.next().unwrap_or_default();
                    let mut number = || words.next().map(str::parse::<f64>).transpose();
                    let k = number().map_err(|_| fail("line"))?.unwrap_or(0.) as usize;
                    let aside = number().map_err(|_| fail("distance"))?.unwrap_or(0.);
                    let line = match list {
                        "layer" if k > 0 => Line::Layer(k),
                        "relation" if k > 0 => Line::Relation(k),
                        "canvas" if word == "carry" => Line::Canvas,
                        _ => return Err(fail("layer N, relation N or canvas")),
                    };
                    steps.push(Step::Lift(if word == "lift" {
                        LiftStep::Take(line)
                    } else {
                        LiftStep::Carry(line, aside)
                    }))
                }
                "balance" => steps.push(Step::Curve(CurveStep::Balance)),
                "relate" => steps.push(Step::Tie(TieStep::Relate(
                    RelationKind::ALL
                        .into_iter()
                        .find(|k| k.name().eq_ignore_ascii_case(rest))
                        .ok_or_else(|| fail("unknown relation"))?,
                ))),
                "relation" => {
                    let (k, what) = rest.split_once(' ').ok_or_else(|| fail("place what"))?;
                    let k: usize = k.parse().map_err(|_| fail("place"))?;
                    let k = k.checked_sub(1).ok_or_else(|| fail("place"))?;
                    let strength = Strength::ALL
                        .into_iter()
                        .find(|s| s.name().eq_ignore_ascii_case(what));
                    steps.push(Step::Tie(match strength {
                        Some(s) => TieStep::Strength(k, s),
                        None if what == "remove" => TieStep::Remove(k),
                        None if what == "join" => TieStep::Join(k),
                        None => TieStep::Value(k, what.parse().map_err(|_| fail("value"))?),
                    }))
                }
                // The next click chooses the side that stays.
                "symmetry" if rest == "release" => steps.push(Step::Tie(TieStep::ReleaseSymmetry)),
                "symmetry" => steps.push(Step::Tie(TieStep::Shape(
                    SymmetryKind::ALL
                        .into_iter()
                        .find(|k| k.name().eq_ignore_ascii_case(rest))
                        .ok_or_else(|| fail("unknown symmetry"))?,
                ))),
                "axis" | "petals" => {
                    let field = if word == "axis" {
                        Field::AxisAngle
                    } else {
                        Field::SymmetryCount
                    };
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    steps.push(Step::SetField(field, value))
                }
                "tension" => {
                    let (side, value) = rest.split_once(' ').ok_or_else(|| fail("side value"))?;
                    let side = match side {
                        "a" => 0,
                        "b" => 1,
                        _ => return Err(fail("side")),
                    };
                    let value = value.parse().map_err(|_| fail("value"))?;
                    steps.push(Step::SetField(Field::Tension(side), value))
                }
                "count" | "inner" | "radius" => {
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    let field = match word {
                        "count" => Field::Count,
                        "inner" => Field::Inner,
                        _ => Field::Radius,
                    };
                    steps.push(Step::SetField(field, value))
                }
                "turn" => steps.push(Step::Curve(match rest {
                    "smooth" => CurveStep::SmoothTurn(true),
                    "corner" => CurveStep::SmoothTurn(false),
                    _ => CurveStep::Turn(rest.parse().map_err(|_| fail("angle"))?),
                })),
                // Places in the list count from 1, as the canvas shows them.
                "problem" => {
                    let (what, k) = rest.split_once(' ').unwrap_or((rest, "1"));
                    let k: usize = k.parse().map_err(|_| fail("place"))?;
                    let k = k.checked_sub(1).ok_or_else(|| fail("place"))?;
                    steps.push(Step::Curve(CurveStep::Problem(match what {
                        "show" => ProblemStep::Show(k),
                        "next" => ProblemStep::Next,
                        "fix" => ProblemStep::Fix(k),
                        "keep" => ProblemStep::Keep(k),
                        _ => return Err(fail("unknown problem step")),
                    })))
                }
                "edits" => steps.push(Step::Curve(CurveStep::Edits(match rest {
                    "reset" => EditsStep::Reset,
                    "discard" => EditsStep::Discard,
                    "path" => EditsStep::MakePath,
                    _ => return Err(fail("unknown edits step")),
                }))),
                "reach" | "soften" | "smooth" | "weight" => {
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    let field = match word {
                        "reach" => Field::Reach,
                        "soften" => Field::Soften,
                        "weight" => Field::BlendWeight,
                        _ => Field::Smooth,
                    };
                    steps.push(Step::SetField(field, value))
                }
                "blend" => {
                    let action = match rest {
                        "" => BlendStep::Create,
                        "release" => BlendStep::Release,
                        "expand" => BlendStep::Expand,
                        "spread" => BlendStep::Spread,
                        _ => return Err(fail("unknown blend action")),
                    };
                    steps.push(Step::Blend(action))
                }
                "part" => steps.push(Step::Part(match rest {
                    "unique" => PartStep::Unique,
                    "detach" => PartStep::Detach,
                    "reset" => PartStep::Reset,
                    _ => PartStep::Place(at()?),
                })),
                "fill" => steps.push(Step::Fill(
                    u32::from_str_radix(rest, 16).map_err(|_| fail("color"))?,
                )),
                // The place in the list, then the number for it.
                "twist" | "bevel" | "round" | "param" => {
                    let (name, rest) = match word {
                        "twist" => ("Angle", rest),
                        "bevel" => ("Size", rest),
                        "round" => ("Round", rest),
                        _ => rest
                            .split_once(' ')
                            .ok_or_else(|| fail("name place value"))?,
                    };
                    let (k, value) = rest.split_once(' ').ok_or_else(|| fail("place value"))?;
                    let k: usize = k.parse().map_err(|_| fail("place"))?;
                    let value = value.parse().map_err(|_| fail("value"))?;
                    let known = Effect::all().into_iter().flat_map(|mut e| {
                        // Numbers of the other mode count too.
                        let mut all = e.numbers();
                        if let Effect::Repeat { radial, .. } = &mut e {
                            *radial = false;
                            all.extend(e.numbers())
                        }
                        all
                    });
                    let param = known
                        .map(|(p, _)| p)
                        .find(|p| p.name().eq_ignore_ascii_case(name))
                        .ok_or_else(|| fail("unknown number"))?;
                    steps.push(Step::SetField(Field::Effect(k, param), value))
                }
                "curl" => steps.push(Step::CurlMode(match rest {
                    "circle" => CurlMode::Circle,
                    "arch" => CurlMode::Archimedean,
                    "log" => CurlMode::Logarithmic,
                    _ => return Err(fail("unknown curl mode")),
                })),
                "serif" if rest == "flip" => steps.push(Step::SwapSerif),
                "serif" => steps.push(Step::SerifStyle(
                    SerifStyle::ALL
                        .into_iter()
                        .find(|s| s.name().eq_ignore_ascii_case(rest))
                        .ok_or_else(|| fail("unknown style"))?,
                )),
                // The end, the name and the number, as in: flare a length 0.8
                "flare" => {
                    let words: Vec<_> = rest.split(' ').collect();
                    let [end, name, value] = words[..] else {
                        return Err(fail("end name value"));
                    };
                    let end = match end {
                        "a" => 0,
                        "b" => 1,
                        _ => return Err(fail("end")),
                    };
                    let param = SerifParam::END
                        .into_iter()
                        .chain(SerifParam::CURL)
                        .chain([SerifParam::Swell])
                        .find(|p| p.name().replace(' ', "").eq_ignore_ascii_case(name))
                        .ok_or_else(|| fail("unknown number"))?;
                    let value = value.parse().map_err(|_| fail("value"))?;
                    steps.push(Step::SetField(Field::Serif(end, param), value))
                }
                "effects" => steps.push(Step::AddEffect),
                "type" | "compose" => steps.push(Step::Type(rest.into(), word == "compose")),
                "font" => {
                    let (name, style) = rest.split_once(' ').unwrap_or((rest, "Regular"));
                    let serif = match name {
                        "gothic" => false,
                        "mincho" => true,
                        _ => return Err(fail("gothic or mincho")),
                    };
                    steps.push(Step::Font(serif, style.into()))
                }
                "size" | "tracking" | "leading" => {
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    let field = match word {
                        "size" => Field::FontSize,
                        "tracking" => Field::Tracking,
                        _ => Field::Leading,
                    };
                    steps.push(Step::SetField(field, value))
                }
                "letters" => {
                    use letters::LetterStep::*;
                    steps.push(Step::Letters(match rest {
                        "fonts" => Pick,
                        "left" => Set(TextEdit::Align(TextAlign::Left)),
                        "center" => Set(TextEdit::Align(TextAlign::Center)),
                        "right" => Set(TextEdit::Align(TextAlign::Right)),
                        "tight" => Set(TextEdit::Proportional(true)),
                        "loose" => Set(TextEdit::Proportional(false)),
                        "path" => MakePath,
                        "split" => Split,
                        "skeleton" => Skeleton,
                        "separate" => Separate,
                        _ => return Err(fail("unknown letters step")),
                    }))
                }
                "effect" => {
                    let (what, k) = rest.split_once(' ').unwrap_or((rest, "0"));
                    let k: usize = k.parse().map_err(|_| fail("place"))?;
                    steps.push(Step::Effect(match what {
                        "pin" => EffectEdit::Add(Effect::corner_pin()),
                        "toggle" => EffectEdit::Toggle(k),
                        "earlier" => EffectEdit::Earlier(k),
                        "later" => EffectEdit::Later(k),
                        "remove" => EffectEdit::Remove(k),
                        "first" => EffectEdit::Mode(k, false),
                        "second" => EffectEdit::Mode(k, true),
                        "expand" => EffectEdit::Expand,
                        // The first word of a name is enough.
                        _ => Effect::all()
                            .into_iter()
                            .find(|e| {
                                let name = e.name().split(' ').next().unwrap();
                                name.eq_ignore_ascii_case(what)
                            })
                            .map(EffectEdit::Add)
                            .ok_or_else(|| fail("unknown effect"))?,
                    }))
                }
                "align" => steps.push(Step::SetSide(match rest {
                    "inside" => Align::Inside,
                    "center" => Align::Center,
                    "outside" => Align::Outside,
                    _ => return Err(fail("unknown side")),
                })),
                // The last word of a name, or the axis: arrange left, arrange vertical
                "arrange" => steps.push(Step::Arrange(
                    Arrange::ALL
                        .into_iter()
                        .find(|a| format!("{a:?}").eq_ignore_ascii_case(rest))
                        .ok_or_else(|| fail("unknown arrangement"))?,
                )),
                "anchors" => steps.push(Step::SetAnchors(rest.parse().map_err(|_| fail("count"))?)),
                "angle" | "length" => {
                    let field = if word == "angle" {
                        Field::HandleAngle
                    } else {
                        Field::HandleLength
                    };
                    let value = rest.parse().map_err(|_| fail("value"))?;
                    steps.push(Step::SetField(field, value))
                }
                "ornament" if rest == "tool" => steps.push(Step::OrnamentTool),
                "ornament" => steps.push(Step::Ornament(
                    ornament(rest).ok_or_else(|| fail("unknown ornament step"))?,
                )),
                // The name of the number, the ornament from 0, and the value.
                "amount" => {
                    let words: Vec<_> = rest.split(' ').collect();
                    let [name, k, value] = words[..] else {
                        return Err(fail("name place value"));
                    };
                    let param = amount(name).ok_or_else(|| fail("unknown number"))?;
                    let k = k.parse().map_err(|_| fail("place"))?;
                    let value = value.parse().map_err(|_| fail("value"))?;
                    steps.push(Step::SetField(Field::Decor(k, param), value))
                }
                "brush" if presets().iter().any(|p| p.key == rest) => {
                    steps.push(Step::Brush(rest.into()))
                }
                "import" => steps.push(Step::BrushFile(rest.into())),
                "reload" => steps.push(Step::Reload),
                "panel" => steps.push(Step::Panel(rest.parse().map_err(|_| fail("pixels"))?)),
                "theme" => steps.push(Step::Theme),
                "dock" => {
                    let words: Vec<_> = rest.split_whitespace().collect();
                    let kind = |name: &str| panel(name).ok_or_else(|| fail("unknown panel"));
                    let number = |v: &str| v.parse().map_err(|_| fail("pixels"));
                    steps.push(Step::Dock(match words.as_slice() {
                        ["take", name] => DockStep::Take(kind(name)?),
                        ["left"] => DockStep::Side(PanelSide::Left),
                        ["right"] => DockStep::Side(PanelSide::Right),
                        ["above", name] => DockStep::Beside(kind(name)?, false),
                        ["below", name] => DockStep::Beside(kind(name)?, true),
                        ["to", x, y] => DockStep::Float(number(x)?, number(y)?),
                        ["drop"] => DockStep::Drop,
                        ["escape"] => DockStep::Leave,
                        ["toggle", name] => DockStep::Toggle(kind(name)?),
                        ["fold", name] => DockStep::Fold(kind(name)?),
                        ["reset"] => DockStep::Reset,
                        _ => return Err(fail("unknown dock step")),
                    }))
                }
                "menu" => {
                    let parts: Vec<_> = rest.split_whitespace().collect();
                    let step = match parts.as_slice() {
                        ["context", x, y] => MenuStep::Context(Point::new(
                            x.parse().map_err(|_| fail("x"))?,
                            y.parse().map_err(|_| fail("y"))?,
                        )),
                        ["radial", x, y] => MenuStep::Radial(Point::new(
                            x.parse().map_err(|_| fail("x"))?,
                            y.parse().map_err(|_| fail("y"))?,
                        )),
                        ["flick", dx, dy] => MenuStep::Flick(Vec2::new(
                            dx.parse().map_err(|_| fail("dx"))?,
                            dy.parse().map_err(|_| fail("dy"))?,
                        )),
                        ["sub", name] => MenuStep::Sub(match *name {
                            "effects" => crate::menus::Submenu::Effects,
                            "symmetry" => crate::menus::Submenu::Symmetry,
                            "relations" => crate::menus::Submenu::Relations,
                            "combine" => crate::menus::Submenu::Combine,
                            "arrange" => crate::menus::Submenu::Arrange,
                            "anchor" => crate::menus::Submenu::Anchor,
                            "curve" => crate::menus::Submenu::Curve,
                            "direct" => crate::menus::Submenu::Direct,
                            _ => return Err(fail("unknown submenu")),
                        }),
                        ["close"] => MenuStep::Close,
                        _ => return Err(fail("unknown menu step")),
                    };
                    steps.push(Step::Menu(step));
                }
                "expect" => steps.push(match rest.split_once(' ') {
                    Some(("ornaments", n)) => {
                        Step::Ornaments(n.parse().map_err(|_| fail("count"))?)
                    }
                    Some(("copies", n)) => Step::Copies(n.parse().map_err(|_| fail("count"))?),
                    Some(("changed", n)) => Step::Changed(n.parse().map_err(|_| fail("count"))?),
                    Some(("brushes", n)) => Step::Brushes(n.parse().map_err(|_| fail("count"))?),
                    None if rest == "unchanged" => Step::Unchanged,
                    Some(("panels", "none")) => Step::Panels(vec![]),
                    Some(("panels", names)) => {
                        let all: Option<_> = names.split_whitespace().map(panel).collect();
                        Step::Panels(all.ok_or_else(|| fail("unknown panel"))?)
                    }
                    // Line breaks are written as \n.
                    Some(("text", v)) => Step::Content(v.replace("\\n", "\n")),
                    Some(("relations", n)) => {
                        Step::Relations(n.parse().map_err(|_| fail("count"))?)
                    }
                    Some(("parts", n)) => Step::Parts(n.parse().map_err(|_| fail("count"))?),
                    Some(("problems", n)) => Step::Problems(n.parse().map_err(|_| fail("count"))?),
                    Some(("edits", n)) => Step::Edits(n.parse().map_err(|_| fail("count"))?),
                    Some(("shapes", n)) => Step::Shapes(n.parse().map_err(|_| fail("count"))?),
                    Some(("selected", n)) => Step::Selected(n.parse().map_err(|_| fail("count"))?),
                    Some(("serifs", n)) => Step::Serifs(n.parse().map_err(|_| fail("count"))?),
                    Some(("handles", n)) => Step::Handles(n.parse().map_err(|_| fail("count"))?),
                    Some(("angle", n)) => Step::Angle(n.parse().map_err(|_| fail("angle"))?),
                    Some(("points", n)) => Step::Points(n.parse().map_err(|_| fail("count"))?),
                    Some(("anchors", n)) => Step::Anchors(n.parse().map_err(|_| fail("count"))?),
                    _ => return Err(fail("unknown expectation")),
                }),
                _ => return Err(fail("unknown step")),
            }
        }
        if scene.title.is_empty() || scene.art.is_empty() {
            return Err(format!("{name}: title and open are required"));
        }
        Ok(scene)
    }
}
fn panel(name: &str) -> Option<PanelKind> {
    let mut all = PanelKind::ALL.into_iter();
    all.find(|k| k.name().eq_ignore_ascii_case(name))
}
/// Buttons of the Ornament tool.
fn ornament(text: &str) -> Option<OrnamentAction> {
    use OrnamentAction as A;
    let words: Vec<_> = text.split(' ').collect();
    let place = |n: usize| words.get(n)?.parse::<usize>().ok();
    let last = words.last()?.to_lowercase();
    let same = |name: &str| name.replace(' ', "").eq_ignore_ascii_case(&last);
    Some(match words[0] {
        "width" => A::Add(NewOrnament::Width),
        "offset" => A::Add(NewOrnament::Offset),
        "spiral" => A::Add(NewOrnament::Spiral),
        "branch" => A::Add(NewOrnament::Branch),
        "symmetry" => A::Add(NewOrnament::Symmetry),
        "choose" => A::Choose(place(1)),
        "edit-brush" => A::Open(Reach::Brush),
        "edit-copy" => A::Open(Reach::Copy),
        "edit-branch" => A::Open(Reach::Branch),
        "done" => A::Close(true),
        "cancel" => A::Close(false),
        "push" => A::Push,
        "relink" => A::Spot(SpotEdit::Relink),
        "reset" => A::Spot(SpotEdit::Reset),
        "expand" => A::Expand,
        "release" => A::Release,
        "guide" => A::Guide,
        "path" => A::Edit(DecorEdit::Bare),
        "swap" => A::Swap,
        "create" => A::Library(library::LibraryAction::Create),
        "own" => A::Apply(library::BrushKey::Mine(place(1)?)),
        "toggle" => A::Edit(DecorEdit::Toggle(place(1)?)),
        "colors" => A::Edit(DecorEdit::Colors(place(1)?)),
        "attach" => A::Edit(DecorEdit::Attach(place(1)?)),
        "inherit" => A::Edit(DecorEdit::Inherit(place(1)?)),
        "swirl" => A::Edit(DecorEdit::Swap(place(1)?, place(2)?)),
        "curl" => A::Edit(DecorEdit::Curl(place(1)?, place(2)?)),
        "mode" => {
            let mode = BrushMode::ALL.into_iter().find(|m| same(m.name()))?;
            A::Edit(DecorEdit::Mode(place(1)?, mode))
        }
        "side" => {
            let side = BrushSide::ALL.into_iter().find(|s| same(s.name()))?;
            A::Edit(DecorEdit::Side(place(1)?, side))
        }
        "mirror" => {
            let kind = MirrorKind::ALL.into_iter().find(|m| same(m.name()))?;
            A::Edit(DecorEdit::Mirror(place(1)?, kind))
        }
        "shape" => {
            use RampKind as K;
            let kinds = [
                K::Size,
                K::Spacing,
                K::Rotation,
                K::Offset,
                K::Width,
                K::Opacity,
            ];
            let kind = kinds
                .into_iter()
                .find(|k| k.name().eq_ignore_ascii_case(words[2.min(words.len() - 1)]))?;
            let shape = RampShape::ALL.into_iter().find(|s| same(s.name()))?;
            A::Edit(DecorEdit::Ramp(place(1)?, kind, Ramp::shape(shape)))
        }
        _ => return None,
    })
}
/// A number of an ornament by its name without spaces. Those of a curl at the
/// end have a 2 behind them.
fn amount(name: &str) -> Option<DecorParam> {
    let all = NewOrnament::ALL
        .map(|n| n.make())
        .into_iter()
        .chain(BrushMode::ALL.map(|mode| {
            Make::Brush(Box::new(CurveBrush {
                mode,
                ..Default::default()
            }))
        }))
        .flat_map(|m| DecorLayer::new(m).params())
        .flat_map(|(_, params)| params)
        .chain([DecorParam::WidthRatio]);
    let (name, end) = match name.strip_suffix('2') {
        Some(name) => (name, true),
        None => (name, false),
    };
    let second = |p: &DecorParam| {
        use DecorParam::*;
        matches!(p, Radius(1) | Turns(1) | Decay(1) | Turn(1))
    };
    let mut all = all.filter(|p| second(p) == end);
    all.find(|p| p.name().replace(' ', "").eq_ignore_ascii_case(name))
}
/// The pointer of a script.
pub(crate) fn paint_arrow(w: &mut Window, p: Point, pressed: bool) {
    let mut arrow = BezPath::new();
    arrow.move_to((0., 0.));
    for v in [
        (0., 17.),
        (4.4, 13.),
        (7.4, 19.5),
        (10.4, 18.),
        (7.5, 11.8),
        (13., 11.),
    ] {
        arrow.line_to(v)
    }
    arrow.close_path();
    let map = |v: Point| p + v.to_vec2();
    paint::path(w, &arrow, map, Some(3.5), 0xffffff);
    paint::path(w, &arrow, map, None, if pressed { 0xe0218a } else { INK });
}
/// The text of a hint and the ranges of its keys, which are written in backticks.
fn marked(hint: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let (mut text, mut keys) = (String::new(), vec![]);
    for (i, part) in hint.split('`').enumerate() {
        let start = text.len();
        text.push_str(part);
        if i % 2 == 1 {
            keys.push(start..text.len())
        }
    }
    (text, keys)
}
/// Key names as in the rest of the app, such as Ctrl+Shift+G.
fn shown_key(key: &str) -> String {
    let part = |s: &str| {
        let mut c = s.chars();
        c.next()
            .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    };
    key.split('-').map(part).collect::<Vec<_>>().join(" + ")
}
fn modifiers(names: &str) -> Option<Modifiers> {
    let mut m = Modifiers::default();
    for name in names.split('-') {
        match name {
            "none" => (),
            "alt" => m.alt = true,
            "shift" => m.shift = true,
            "ctrl" => m.control = true,
            _ => return None,
        }
    }
    Some(m)
}
fn read_scene(folder: &Path, name: &str) -> Result<Scene, String> {
    let path = folder.join(format!("{name}.review"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Scene::parse(name, &text)
}

// One row per tutorial, in the same order as the web menu. Old names are
// shortcuts, except when capturing an individual regression script.
fn tutorials(
    folder: &Path,
    requested: Option<&str>,
    capture: bool,
) -> Result<(Vec<Scene>, usize), String> {
    let catalog = std::fs::read_to_string(folder.join("tutorials.tsv"))
        .map_err(|e| format!("tutorials.tsv: {e}"))?;
    let mut scenes = Vec::new();
    let mut at = requested.is_none().then_some(0);
    for line in catalog.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [genre, tool, name, aliases @ ..] = fields.as_slice() else {
            return Err(format!("チュートリアルの行を読めません。{line}"));
        };
        if let Some(id) = requested
            && (id == *name || aliases.contains(&id))
        {
            if capture && id != *name {
                return Ok((vec![read_scene(folder, id)?], 0));
            }
            at = Some(scenes.len());
        }
        let mut scene = read_scene(folder, name)?;
        scene.genre = genre.to_string();
        scene.tool = tool.to_string();
        scenes.push(scene);
    }
    if scenes.is_empty() {
        return Err("チュートリアルがありません。".into());
    }
    if let Some(id) = requested
        && at.is_none()
        && folder.join(format!("{id}.review")).is_file()
    {
        let mut scene = read_scene(folder, id)?;
        scene.genre = "デスクトップ".into();
        scene.tool = scene.title.clone();
        if capture {
            return Ok((vec![scene], 0));
        }
        let idx = scenes.len();
        scenes.push(scene);
        return Ok((scenes, idx));
    }
    let at = at.ok_or_else(|| {
        format!(
            "チュートリアルが見つかりません。{}",
            requested.unwrap_or_default()
        )
    })?;
    Ok((scenes, at))
}
fn read_art(path: &Path) -> Result<Document, String> {
    let data = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if path.extension().is_some_and(|e| e == "svg") {
        import_svg(&data)
    } else {
        Document::decode(&data)
    }
}

#[derive(Default)]
pub struct Review {
    scenes: Vec<Scene>,
    at: usize,
    pub capture: bool,
    capture_one: bool,
    menu: bool,
    shortcuts: bool,
    scroll: gpui::ScrollHandle,
    /// Replay one scene at a readable pace and quit.
    demo: bool,
    caption: String,
    /// The hint being shown by a demo, from 1.
    hint: usize,
    /// The last key, until the next caption.
    pressed: String,
    /// The script owns input until it finishes or the user takes over.
    playing: bool,
    injecting: bool,
    /// A restarted scene makes the previous script stop.
    run: u64,
    original: Document,
    held: Modifiers,
    pointer: Option<(Point, bool)>,
    failures: Vec<String>,
}
impl Review {
    pub fn from_args() -> Result<Option<Self>, String> {
        let args: Vec<_> = std::env::args().collect();
        let Some(i) = args.iter().position(|a| {
            matches!(
                a.as_str(),
                "--review" | "--review-capture" | "--review-demo"
            )
        }) else {
            return Ok(None);
        };
        let capture = args[i] == "--review-capture";
        let name = args.get(i + 1).map(String::as_str);
        let (scenes, at) = tutorials(Path::new(FOLDER), name, capture)?;
        Ok(Some(Self {
            scenes,
            at,
            capture,
            capture_one: capture && name.is_some(),
            demo: args[i] == "--review-demo",
            ..Self::default()
        }))
    }
}

/// A running script and its window.
struct Player<'a> {
    studio: &'a WeakEntity<Studio>,
    cx: &'a mut AsyncWindowContext,
    run: u64,
    /// Milliseconds between pointer events and between steps.
    pace: u64,
    pause: u64,
    capture: bool,
}
impl Player<'_> {
    fn read<R>(&mut self, f: impl FnOnce(&mut Studio) -> R) -> Option<R> {
        self.studio
            .update(self.cx, |s, cx| {
                cx.notify();
                f(s)
            })
            .ok()
    }
    fn with<R>(&mut self, f: impl FnOnce(&mut Review) -> R) -> Option<R> {
        self.read(|s| s.review.as_mut().map(f)).flatten()
    }
    async fn sleep(&mut self, ms: u64) {
        self.cx
            .background_executor()
            .timer(Duration::from_millis(ms))
            .await
    }
    /// GPUI only lets a program send keys through the window. Pointer events go
    /// straight to the canvas handlers, so scripts cannot press panel buttons.
    fn send(&mut self, event: PlatformInput) {
        let studio = self.studio;
        let _ = self.cx.update(|w, cx| {
            let inject = |on, cx: &mut App| {
                let _ = studio.update(cx, |s, _| {
                    if let Some(r) = &mut s.review {
                        r.injecting = on
                    }
                });
            };
            inject(true, cx);
            if let PlatformInput::KeyDown(e) = event {
                w.dispatch_keystroke(e.keystroke, cx);
            } else {
                let _ = studio.update(cx, |s, cx| match &event {
                    PlatformInput::MouseMove(e) => s.motion(e, w, cx),
                    PlatformInput::MouseDown(e) => s.down(e, w, cx),
                    PlatformInput::MouseUp(e) => s.up(e, w, cx),
                    PlatformInput::ScrollWheel(e) => s.wheel(e, w, cx),
                    _ => (),
                });
            }
            inject(false, cx);
        });
    }
    async fn pointer_to(&mut self, at: Point, pressed: bool) {
        let Some((from, modifiers)) = self.with(|r| (r.pointer.map_or(at, |p| p.0), r.held)) else {
            return;
        };
        // Several events, because strokes see more than the last position.
        const STEPS: u32 = 16;
        for i in 1..=STEPS {
            if self.with(|r| r.run) != Some(self.run) {
                return;
            }
            let p = from + (at - from) * (f64::from(i) / f64::from(STEPS));
            self.with(|r| r.pointer = Some((p, pressed)));
            let Some(position) = self.read(|s| s.window_position(p)) else {
                return;
            };
            self.send(PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: pressed.then_some(MouseButton::Left),
                modifiers,
            }));
            self.sleep(self.pace).await;
        }
    }
    async fn lift(&mut self, step: LiftStep) {
        let place = |s: &Studio, line| match line {
            Line::Layer(k) => s.line_point(false, k),
            Line::Relation(k) => s.line_point(true, k),
            Line::Canvas => s.view.center(),
        };
        if let LiftStep::Take(Line::Relation(k)) | LiftStep::Carry(Line::Relation(k), _) = step {
            self.read(|s| s.show_relation(k));
        }
        match step {
            LiftStep::Take(line) => {
                let (relations, k) = match line {
                    Line::Relation(k) => (true, k),
                    Line::Layer(k) => (false, k),
                    Line::Canvas => return,
                };
                self.with(|r| r.pointer = None);
                if self.read(|s| s.take_line(relations, k)) == Some(false) {
                    self.check(|_| Some("no such line".into()))
                }
            }
            LiftStep::Carry(line, aside) => {
                let ends = self.read(|s| Some((s.lift.as_ref()?.at(), place(s, line))));
                let Some((from, to)) = ends.flatten() else {
                    return self.check(|_| Some("nothing is held".into()));
                };
                let to = to + Vec2::new(aside, 0.);
                const STEPS: u32 = 24;
                for i in 1..=STEPS {
                    if self.with(|r| r.run) != Some(self.run) {
                        return;
                    }
                    let p = from + (to - from) * (f64::from(i) / f64::from(STEPS));
                    self.read(|s| s.lift_to(p));
                    self.sleep(self.pace).await
                }
            }
            LiftStep::Drop => {
                self.check(|s| s.lift_fault().map(str::to_owned));
                self.read(|s| s.drop_lift());
            }
        }
    }
    async fn dock(&mut self, step: DockStep) {
        let Some(goal) = self.read(|s| {
            let (view, free) = (s.view, s.free());
            let middle = view.center().y;
            match step {
                DockStep::Side(PanelSide::Left) => Some(Point::new(free.x0 + 24., middle)),
                DockStep::Side(PanelSide::Right) => Some(Point::new(free.x1 - 24., middle)),
                DockStep::Float(x, y) => Some(view.origin() + Vec2::new(x, y)),
                DockStep::Beside(kind, below) => s.panel_area(kind).map(|r| {
                    let y = if below { r.y1 - 4. } else { r.y0 + 4. };
                    Point::new(r.center().x, y.min(view.y1 - 4.))
                }),
                _ => None,
            }
        }) else {
            return;
        };
        self.with(|r| r.pointer = None);
        match step {
            DockStep::Take(kind) => {
                let held = self.read(|s| {
                    let at = s.panel_area(kind).filter(|_| s.panel_shown(kind));
                    at.map(|r| s.take_panel(kind, r.origin() + Vec2::new(70., 16.)))
                });
                if held.flatten().is_none() {
                    self.check(|_| Some("no such panel".into()))
                }
            }
            DockStep::Drop => {
                if self.read(|s| s.drop_panel()) == Some(false) {
                    self.check(|_| Some("nothing is held".into()))
                }
            }
            DockStep::Leave => {
                self.read(|s| s.leave_panel());
            }
            DockStep::Toggle(kind) => {
                self.read(|s| s.toggle_panel(kind));
            }
            DockStep::Fold(kind) => {
                self.read(|s| s.fold_panel(kind));
            }
            DockStep::Reset => {
                self.read(|s| s.reset_panels());
            }
            DockStep::Side(_) | DockStep::Beside(..) | DockStep::Float(..) => {
                let from = self.read(|s| s.panel_pointer()).flatten();
                let (Some(from), Some(to)) = (from, goal) else {
                    return self.check(|_| Some("nothing is held".into()));
                };
                const STEPS: u32 = 24;
                for i in 1..=STEPS {
                    if self.with(|r| r.run) != Some(self.run) {
                        return;
                    }
                    let p = from + (to - from) * (f64::from(i) / f64::from(STEPS));
                    self.read(|s| s.carry_panel(p));
                    self.sleep(self.pace).await
                }
            }
        }
        // The next step may ask where the panels are now.
        self.sleep(60).await
    }
    fn button(&mut self, down: bool, click_count: usize) {
        let run = self.run;
        let state = self.with(|r| {
            if r.run != run {
                return None;
            }
            let (p, pressed) = r.pointer.as_mut()?;
            *pressed = down;
            Some((*p, r.held))
        });
        let Some((p, modifiers)) = state.flatten() else {
            return;
        };
        let Some(position) = self.read(|s| s.window_position(p)) else {
            return;
        };
        let button = MouseButton::Left;
        self.send(if down {
            PlatformInput::MouseDown(MouseDownEvent {
                button,
                position,
                modifiers,
                click_count,
                first_mouse: false,
            })
        } else {
            PlatformInput::MouseUp(MouseUpEvent {
                button,
                position,
                modifiers,
                click_count,
            })
        })
    }
    fn check(&mut self, test: impl FnOnce(&Studio) -> Option<String>) {
        self.read(|s| {
            if let Some(message) = test(s) {
                s.fail(message)
            }
        });
    }
    async fn shoot(&mut self, label: &str) {
        // Let the last change reach the screen.
        self.sleep(150).await;
        let folder = self.with(|r| Path::new(OUTPUT).join(&r.scenes[r.at].name));
        let Some(folder) = folder else { return };
        let out = folder.join(format!("{label}.png"));
        let result = self
            .cx
            .background_executor()
            .spawn(async move { take_picture(&out) })
            .await;
        if let Err(e) = result {
            self.read(|s| s.fail(format!("{label}: {e}")));
        }
    }
    /// False once the scene was restarted or the window closed.
    async fn play(&mut self, steps: Vec<Step>) -> bool {
        for step in steps {
            if self.with(|r| r.run) != Some(self.run) {
                return false;
            }
            match step {
                Step::Key(key) => {
                    self.with(|r| r.pressed = shown_key(&key));
                    if let Ok(keystroke) = Keystroke::parse(&key) {
                        self.send(PlatformInput::KeyDown(KeyDownEvent {
                            keystroke,
                            is_held: false,
                        }))
                    }
                }
                Step::Hold(names) => {
                    self.with(|r| {
                        r.pressed = if names == "none" {
                            String::new()
                        } else {
                            shown_key(&names)
                        }
                    });
                    let modifiers = modifiers(&names).unwrap_or_default();
                    self.with(|r| r.held = modifiers);
                }
                Step::Move(p) => self.pointer_to(p, false).await,
                Step::Drag(p) => self.pointer_to(p, true).await,
                Step::Down(p) => {
                    self.pointer_to(p, false).await;
                    self.button(true, 1)
                }
                Step::Up => self.button(false, 1),
                Step::Hint(k) => {
                    self.with(|r| {
                        r.hint = k;
                        if k > 0 {
                            r.scroll.scroll_to_item(k - 1);
                        }
                    });
                }
                Step::Say(text) => {
                    let pause = 1200 + 40 * text.chars().count() as u64;
                    self.with(|r| {
                        r.caption = text;
                        r.pressed.clear()
                    });
                    if !self.capture {
                        self.sleep(pause).await
                    }
                }
                Step::Twice(p) => {
                    self.pointer_to(p, false).await;
                    for count in [1, 2] {
                        self.button(true, count);
                        self.sleep(60).await;
                        self.button(false, count)
                    }
                    let run = self.run;
                    self.with(|r| {
                        if r.run == run {
                            r.pressed = "ダブルクリック".into();
                        }
                    });
                }
                Step::Lift(step) => self.lift(step).await,
                Step::Wheel(notches) => {
                    self.with(|r| r.pressed = "ホイール".into());
                    let at = self
                        .read(|s| {
                            let r = s.review.as_ref()?;
                            Some((s.window_position(r.pointer?.0), r.held))
                        })
                        .flatten();
                    if let Some((position, modifiers)) = at {
                        self.send(PlatformInput::ScrollWheel(ScrollWheelEvent {
                            position,
                            // Windows reports three lines for each notch.
                            delta: gpui::ScrollDelta::Lines(point(0., notches as f32 * 3.)),
                            modifiers,
                            touch_phase: Default::default(),
                        }))
                    }
                }
                Step::Shot(label) => {
                    if self.capture {
                        self.shoot(&label).await
                    }
                }
                Step::Shapes(n) => self.check(|s| {
                    let shapes = s.editor.doc().items().filter(|i| !i.kind.frame());
                    let found = shapes.count();
                    (found != n).then(|| format!("expected {n} shapes, found {found}"))
                }),
                Step::Selected(n) => self.check(|s| {
                    let found = s.editor.selected().len();
                    (found != n).then(|| format!("expected {n} selected shapes, found {found}"))
                }),
                Step::Handles(n) => self.check(|s| {
                    let found = s.editor.selected_handles().len();
                    (found != n).then(|| format!("expected {n} selected handles, found {found}"))
                }),
                Step::Serifs(n) => self.check(|s| {
                    let found: usize = s.editor.doc().items().map(|i| i.serifs().len()).sum();
                    (found != n).then(|| format!("expected {n} serifs, found {found}"))
                }),
                Step::SwapSerif | Step::SerifStyle(_) | Step::CurlMode(_) => {
                    let done = self.read(|s| match step {
                        Step::SerifStyle(style) => s.editor.set_serif_style(style),
                        Step::CurlMode(mode) => s.editor.set_curl_mode(mode),
                        _ => s.editor.swap_serifs(),
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Points(n) => self.check(|s| {
                    let found = s.editor.anchors().len();
                    (found != n).then(|| format!("expected {n} selected points, found {found}"))
                }),
                Step::Anchors(n) => self.check(|s| {
                    let found = s.editor.point_count().unwrap_or(0);
                    (found != n).then(|| format!("expected {n} anchors, found {found}"))
                }),
                Step::SetAnchors(n) => {
                    self.read(|s| s.editor.command(Command::Set(Field::Points, n)));
                }
                Step::SetField(field, n) => {
                    self.read(|s| s.editor.command(Command::Set(field, n)));
                }
                Step::Blend(action) => {
                    let done = self.read(|s| {
                        s.hover = None;
                        match action {
                            BlendStep::Create => s.editor.morph(),
                            BlendStep::Release => s.editor.release_morph().map_err(String::from),
                            BlendStep::Expand => s.editor.expand_morph().map_err(String::from),
                            BlendStep::Spread => s.editor.spread_morph(5).map_err(String::from),
                        }
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why))
                    }
                }
                Step::Curve(step) => {
                    let done = self.read(|s| match step {
                        CurveStep::Kind(kind) => s.editor.set_anchor_kind(kind),
                        CurveStep::Balance => s.editor.balance(None),
                        CurveStep::Problem(step) => s.problem_step(step),
                        CurveStep::Edits(EditsStep::Reset) => s.editor.reset_edits(),
                        CurveStep::Edits(EditsStep::Discard) => s.editor.discard_edits(),
                        CurveStep::Edits(EditsStep::MakePath) => s.editor.make_path(),
                        CurveStep::SmoothTurn(on) => {
                            s.editor.set_smooth_turn(on);
                            Ok(())
                        }
                        CurveStep::Turn(angle) => {
                            s.prepare_turn();
                            s.editor.command(Command::Set(Field::Turn, angle));
                            (s.editor.turn_value() == Some(angle))
                                .then_some(())
                                .ok_or("the angle did not change")
                        }
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Tie(step) => {
                    let done = self.read(|s| {
                        s.hover = None;
                        let place = match step {
                            TieStep::Strength(k, _)
                            | TieStep::Value(k, _)
                            | TieStep::Remove(k)
                            | TieStep::Join(k) => k,
                            _ => 0,
                        };
                        let tie = s.editor.selected_relations().nth(place).map(|t| t.id);
                        let none = "no such relation";
                        let done = match step {
                            TieStep::Relate(kind) => s.editor.relate(kind),
                            TieStep::Strength(_, v) => {
                                tie.ok_or(none).and_then(|t| s.editor.set_strength(t, v))
                            }
                            TieStep::Value(_, v) => tie.ok_or(none).map(|t| {
                                s.editor.command(Command::Set(Field::Relation(t), v));
                            }),
                            TieStep::Remove(_) => {
                                tie.ok_or(none).map(|t| s.editor.remove_relation(t))
                            }
                            TieStep::Join(_) => tie
                                .ok_or(none)
                                .and_then(|t| s.editor.join_or_leave(t).map(|_| ())),
                            TieStep::Shape(kind) => {
                                s.shaping = Some(kind);
                                Ok(())
                            }
                            TieStep::ReleaseSymmetry => {
                                s.editor.release_symmetry();
                                Ok(())
                            }
                        };
                        // Relations may refuse, and a scene can show that.
                        if let Err(msg) = done {
                            s.note = msg.into()
                        }
                        done.err().filter(|&e| e == none)
                    });
                    if let Some(Some(why)) = done {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Relations(n) => self.check(|s| {
                    let found = s.editor.doc().relations().len();
                    (found != n).then(|| format!("expected {n} relations, found {found}"))
                }),
                Step::Problems(n) => self.check(|s| {
                    let report = s.editor.report().flatten();
                    let found = report.map(|r| r.problems.iter().filter(|p| !p.kept).count());
                    (found != Some(n)).then(|| format!("expected {n} problems, found {found:?}"))
                }),
                Step::Edits(n) => self.check(|s| {
                    let item = s.editor.primary().map(|id| s.editor.item(id));
                    let found = item.and_then(|i| i.point_edits()).map(|e| e.0);
                    (found != Some(n)).then(|| format!("expected {n} edits, found {found:?}"))
                }),
                Step::Fill(color) => {
                    self.read(|s| s.editor.command(Command::Fill(Some(color))));
                }
                Step::Parts(n) => self.check(|s| {
                    let found = s.editor.doc().parts().len();
                    (found != n).then(|| format!("expected {n} parts, found {found}"))
                }),
                Step::Part(PartStep::Place(p)) => {
                    let done = self.read(|s| {
                        let part = s.editor.doc().parts().keys().next().copied();
                        s.cursor = p;
                        s.hover = None;
                        part.is_some_and(|part| s.editor.press_part(part, p, s.camera.zoom))
                    });
                    self.check(|_| (done != Some(true)).then(|| "no part to place".into()))
                }
                Step::Part(action) => {
                    let done = self.read(|s| match action {
                        PartStep::Unique => s.editor.make_unique(),
                        PartStep::Detach => s.editor.detach(),
                        _ => s.editor.reset_look(),
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::AddEffect => {
                    self.read(|s| s.show_effects());
                }
                Step::Effect(edit) => {
                    let done = self.read(|s| s.editor.edit_effects(edit));
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::SetSide(align) => {
                    self.read(|s| s.editor.command(Command::LineAlign(align)));
                }
                Step::Arrange(how) => {
                    if let Some(Err(why)) = self.read(|s| s.editor.arrange(how)) {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Angle(n) => self.check(|s| {
                    let found = s.editor.handle_value().map(|v| v.0);
                    found
                        .is_none_or(|v| (v - n).abs() > 0.01)
                        .then(|| format!("expected a handle at {n}°, found {found:?}"))
                }),
                Step::Type(text, marked) => {
                    self.read(|s| s.type_scripted(&text, marked));
                }
                Step::Font(serif, style) => {
                    if let Some(Err(why)) = self.read(|s| s.script_font(serif, &style)) {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Letters(step) => {
                    if let Some(Err(why)) = self.read(|s| s.letter_step(step)) {
                        self.check(|_| Some(why.into()))
                    }
                }
                Step::Content(text) => self.check(|s| {
                    let found = s.editor.letters().0.content;
                    (found != text).then(|| format!("expected the text {text}, found {found}"))
                }),
                Step::OrnamentTool => {
                    self.read(|s| {
                        s.pick_tool(Tool::Ornament);
                        s.leave_tools()
                    });
                }
                Step::Ornament(a) => {
                    let done = self.read(|s| {
                        s.hover = None;
                        let done = s.run_ornament(a);
                        s.leave_tools();
                        done
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why))
                    }
                }
                Step::Brush(key) => {
                    let done = self.read(|s| {
                        s.hover = None;
                        let k = presets().iter().position(|p| p.key == key).unwrap();
                        s.run_ornament(OrnamentAction::Apply(library::BrushKey::Preset(k)))
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why))
                    }
                }
                Step::BrushFile(name) => {
                    self.read(|s| s.take_brush_files(&[Path::new(FOLDER).join(name)]));
                }
                Step::Reload => {
                    let done = self.read(|s| {
                        let doc = Document::decode(&s.editor.doc().encode()?)?;
                        let (camera, tool) = (s.camera, s.tool);
                        s.replace(doc, None);
                        (s.camera, s.tool) = (camera, tool);
                        Ok::<_, String>(())
                    });
                    if let Some(Err(why)) = done {
                        self.check(|_| Some(why))
                    }
                }
                Step::Theme => {
                    self.read(|s| s.dark = !s.dark);
                }
                Step::Menu(step) => {
                    self.read(|s| match step {
                        MenuStep::Context(q) => {
                            let p = s.view.center() + s.camera.screen(q).to_vec2();
                            s.open_context_menu(p, false);
                        }
                        MenuStep::Sub(sub) => {
                            if let Some(ctx) = s.menus.context.as_mut() {
                                ctx.submenu = Some(sub);
                            }
                        }
                        MenuStep::Radial(q) => {
                            let p = s.view.center() + s.camera.screen(q).to_vec2();
                            s.open_radial(p);
                        }
                        MenuStep::Flick(d) => {
                            if let Some(r) = s.menus.radial.as_mut() {
                                r.pointer = r.center + d;
                            }
                        }
                        MenuStep::Close => {
                            s.close_menus();
                        }
                    });
                }
                Step::Panel(y) => {
                    self.read(|s| {
                        let at = point(px(0.), px(-y as f32));
                        s.inspector.set_offset(at);
                        s.scroll_panels(y)
                    });
                }
                Step::Dock(step) => self.dock(step).await,
                Step::Panels(all) => {
                    self.sleep(60).await;
                    self.check(|s| {
                        let shown = PanelKind::ALL.into_iter().filter(|&k| s.panel_shown(k));
                        let shown: Vec<_> = shown.collect();
                        (shown != all).then(|| format!("expected panels {all:?}, found {shown:?}"))
                    })
                }
                Step::Ornaments(n) => self.check(|s| {
                    let item = s.editor.primary().map(|id| s.editor.item(id));
                    let found = item.and_then(|i| i.decor()).map_or(0, |d| d.layers.len());
                    (found != n).then(|| format!("expected {n} ornaments, found {found}"))
                }),
                Step::Copies(n) => self.check(|s| {
                    let shown = s
                        .editor
                        .primary()
                        .and_then(|id| s.editor.eval(id).decorated());
                    let found = shown.map_or(0, |d| d.spots.iter().filter(|s| !s.hidden).count());
                    (found != n).then(|| format!("expected {n} copies, found {found}"))
                }),
                Step::Changed(n) => self.check(|s| {
                    let shown = s
                        .editor
                        .primary()
                        .and_then(|id| s.editor.eval(id).decorated());
                    let found = shown.map_or(0, |d| d.spots.iter().filter(|s| s.edited).count());
                    (found != n).then(|| format!("expected {n} changed copies, found {found}"))
                }),
                Step::Brushes(n) => self.check(|s| {
                    let found = s.editor.doc().brushes().len();
                    (found != n).then(|| format!("expected {n} brushes, found {found}"))
                }),
                Step::Unchanged => self.check(|s| {
                    let r = s.review.as_ref()?;
                    (r.original != *s.editor.doc())
                        .then(|| "the document differs from the start".into())
                }),
            }
            self.sleep(self.pause).await;
        }
        true
    }
}
#[cfg(target_os = "windows")]
fn take_picture(out: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let result = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(Path::new(FOLDER).join("capture.ps1"))
        .arg(std::process::id().to_string())
        .arg(out)
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if result.status.success() && out.exists() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&result.stderr).trim().to_string())
    }
}
#[cfg(not(target_os = "windows"))]
fn take_picture(_: &Path) -> Result<(), String> {
    Err("pictures need Windows".into())
}
/// Keep the last pictures beside the new ones for comparison.
fn rotate(name: &str) -> std::io::Result<()> {
    let folder = Path::new(OUTPUT).join(name);
    let before = Path::new(OUTPUT).join(format!("{name}-before"));
    if folder.exists() {
        if before.exists() {
            std::fs::remove_dir_all(&before)?
        }
        std::fs::rename(&folder, &before)?
    }
    std::fs::create_dir_all(&folder)
}

impl Studio {
    /// Only interactive playback yields to the user. Injected events and
    /// automated captures must run to completion without interrupting themselves.
    pub(crate) fn interrupt_review(&mut self, w: &Window, cx: &mut Context<Self>) -> bool {
        let Some(r) = self.review.as_mut() else {
            return false;
        };
        if !r.playing || r.injecting || r.capture || r.demo {
            return false;
        }
        r.run += 1;
        r.playing = false;
        r.pointer = None;
        r.held = Modifiers::default();
        r.hint = 0;
        r.caption.clear();
        r.pressed.clear();

        // Roll back only the gesture still in progress, keeping completed edits.
        if self.pen.pressing() {
            self.pen.undo();
        }
        if self.editor.dragging() || self.pan.is_some() || self.carried.is_some() {
            self.abort();
            self.target = None;
        }
        self.shaping = None;
        self.cursor = self.world(pt(w.mouse_position()));
        self.hover = None;
        self.hot = None;
        self.curve_hover = None;
        self.note = "Demoを止めました。続きから操作できます。Resetで最初の状態に戻ります。".into();
        cx.notify();
        true
    }

    /// Ignore unrelated input while a script still owns the editor.
    pub(crate) fn scripted(&self) -> bool {
        self.review
            .as_ref()
            .is_some_and(|r| r.playing && !r.injecting)
    }
    /// Modifiers held on the keyboard, or by the running script.
    pub(crate) fn held(&self, w: &Window) -> Modifiers {
        self.review
            .as_ref()
            .filter(|r| r.playing)
            .map_or_else(|| w.modifiers(), |r| r.held)
    }
    fn window_position(&self, p: Point) -> gpui::Point<Pixels> {
        let p = self.view.center() + self.camera.screen(p).to_vec2();
        point(px(p.x as f32), px(p.y as f32))
    }
    fn fail(&mut self, message: String) {
        if let Some(r) = &mut self.review {
            r.failures
                .push(format!("{}: {message}", r.scenes[r.at].name));
            self.note = format!("Review failed   ·   {message}");
        }
    }
    /// Reload the artwork of a scene and block real input until its script ends.
    fn stage(&mut self, at: usize) -> Option<(u64, Scene)> {
        let scene = self.review.as_ref()?.scenes.get(at)?.clone();
        self.abort();
        let art = read_art(&Path::new(FOLDER).join(&scene.art));
        self.panels = Default::default();
        self.adding = false;
        let r = self.review.as_mut()?;
        r.at = at;
        r.menu = false;
        r.shortcuts = false;
        r.scroll.scroll_to_top_of_item(0);
        r.run += 1;
        r.playing = true;
        r.held = Modifiers::default();
        r.pointer = None;
        r.caption.clear();
        r.hint = 0;
        r.pressed.clear();
        let run = r.run;
        match art {
            Ok(doc) => {
                r.original = doc.clone();
                self.replace(doc, None);
                self.title = scene.title.clone();
            }
            Err(e) => self.fail(e),
        }
        Some((run, scene))
    }
    /// Load a scene, then hand it to the reviewer or replay its demo first.
    fn begin_review(&mut self, at: usize, demo: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some((run, scene)) = self.stage(at) else {
            return;
        };
        self.focus.focus(w);
        cx.notify();
        if !demo && scene.setup.is_empty() {
            if let Some(r) = &mut self.review {
                r.playing = false;
            }
            return;
        }
        cx.spawn_in(w, async move |this, cx| {
            let mut player = Player {
                studio: &this,
                cx,
                run,
                pace: 3,
                pause: 30,
                capture: false,
            };
            player.sleep(80).await;
            if player.play(scene.setup).await && demo {
                (player.pace, player.pause) = (28, 550);
                player.play(scene.demo).await;
                if player.with(|r| r.demo) == Some(true) {
                    let failures = player.with(|r| std::mem::take(&mut r.failures));
                    player.sleep(800).await;
                    for f in failures.iter().flatten() {
                        eprintln!("{f}")
                    }
                    std::process::exit(i32::from(failures.is_none_or(|f| !f.is_empty())))
                }
            }
            player.with(|r| {
                if r.run == run {
                    r.playing = false;
                    r.hint = 0;
                    r.pointer = None
                }
            });
        })
        .detach();
    }
    pub(crate) fn start_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &self.review else { return };
        if !r.capture {
            self.begin_review(r.at, r.demo, w, cx);
            return;
        }
        let range = if r.capture_one {
            r.at..r.at + 1
        } else {
            0..r.scenes.len()
        };
        let count = range.len();
        cx.spawn_in(w, async move |this, cx| {
            let mut player = Player {
                studio: &this,
                cx,
                run: 0,
                pace: 4,
                pause: 50,
                capture: true,
            };
            for at in range {
                let Some((run, scene)) = player.read(|s| s.stage(at)).flatten() else {
                    break;
                };
                player.run = run;
                if let Err(e) = rotate(&scene.name) {
                    player.read(|s| s.fail(format!("output folder: {e}")));
                }
                player.sleep(200).await;
                if scene.name == "56-direct" {
                    player.with(|r| r.shortcuts = true);
                    player.shoot("shortcuts").await;
                    player.with(|r| r.shortcuts = false);
                }
                player.play([scene.setup, scene.demo].concat()).await;
            }
            let failures = player
                .with(|r| std::mem::take(&mut r.failures))
                .unwrap_or_else(|| vec!["window closed early".into()]);
            let report = if failures.is_empty() {
                format!("OK. {count} scenes. Pictures: {OUTPUT}")
            } else {
                format!("FAILED\n{}", failures.join("\n"))
            };
            println!("{report}");
            let _ = std::fs::write(Path::new(OUTPUT).join("report.txt"), report + "\n");
            std::process::exit(i32::from(!failures.is_empty()))
        })
        .detach();
    }
    /// The system pointer does not follow a script, so show where it acts.
    pub(crate) fn draw_script_pointer(&self, w: &mut Window, cx: &mut App) {
        if let Some(r) = self.review.as_ref().filter(|r| r.playing && !r.capture) {
            let mut y = self.view.y0 + 14.;
            for (text, back) in [(&r.caption, 0x24262e), (&r.pressed, 0xe0218a)] {
                if text.is_empty() {
                    continue;
                }
                let width: f64 = text
                    .chars()
                    .map(|c| if c.is_ascii() { 8.6 } else { 16. })
                    .sum::<f64>()
                    + 28.;
                let at = Point::new(self.view.center().x - width / 2., y);
                w.paint_quad(
                    gpui::fill(
                        gpui::Bounds::new(paint::pos(at), gpui::size(px(width as f32), px(32.))),
                        rgb(back),
                    )
                    .corner_radii(px(7.)),
                );
                let at = at + Vec2::new(14., 4.);
                paint::label_sized(w, cx, at, text.clone(), 0xffffff, 16.);
                y += 38.
            }
        }
        let pointer = self.review.as_ref().filter(|r| r.playing);
        let Some((p, pressed)) = pointer.and_then(|r| r.pointer) else {
            return;
        };
        // A demo marks the press by its color. Pictures show the real thing.
        let marked = pressed && self.review.as_ref().is_some_and(|r| !r.capture);
        self.pointer(w)
            .paint(w, pt(self.window_position(p)), marked)
    }
    pub(crate) fn review_card(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let r = self.review.as_ref()?;
        let t = self.theme();
        let scene = &r.scenes[r.at];
        if scene.tool.is_empty() {
            return None;
        }
        let count = r.scenes.len();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(if r.shortcuts {
                        "Shortcuts".to_string()
                    } else {
                        format!("Tutorial {} / {count}", r.at + 1)
                    }),
            )
            .child(
                div()
                    .id("tutorial-keys")
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.panel)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.interrupt_review(w, cx);
                        if let Some(r) = &mut s.review {
                            r.shortcuts = !r.shortcuts;
                        }
                        s.focus.focus(w);
                        cx.notify();
                    }))
                    .child(if r.shortcuts { "Back" } else { "Shortcuts" }),
            )
            .child(
                div()
                    .id("close-tutorial")
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.panel)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.abort();
                        s.review = None;
                        s.close_ok = false;
                        s.variations = None;
                        s.glide = None;
                        s.replace(Document::sample(), None);
                        s.title = "Symbol studies".into();
                        s.focus.focus(w);
                        cx.notify();
                    }))
                    .child("Close"),
            );
        let picker = div()
            .id("tutorial-picker")
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(32.))
            .px(px(9.))
            .rounded(px(5.))
            .bg(rgb(t.panel))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(t.field)))
            .on_click(cx.listener(|s, _, _, cx| {
                if let Some(r) = &mut s.review {
                    r.menu = !r.menu;
                }
                cx.notify();
            }))
            .child(scene.tool.clone())
            .child(if r.menu { "▴" } else { "▾" });
        let mut buttons = div().flex().flex_none().gap(px(5.));
        for (name, at, demo) in [
            ("Prev", (r.at + count - 1) % count, false),
            ("Next", (r.at + 1) % count, true),
            ("Reset", r.at, false),
            ("Demo", r.at, true),
        ] {
            buttons = buttons.child(
                div()
                    .id(name)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(29.))
                    .rounded(px(5.))
                    .bg(rgb(t.panel))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.field)))
                    .on_click(cx.listener(move |s, _, w, cx| s.begin_review(at, demo, w, cx)))
                    .child(name),
            )
        }
        let card = div()
            .on_mouse_down_out(cx.listener(|s, _, w, cx| {
                s.interrupt_review(w, cx);
            }))
            .flex_none()
            .flex()
            .flex_col()
            .max_h(gpui::relative(0.55))
            .gap(px(6.))
            .px(px(15.))
            .py(px(13.))
            .border_b_1()
            .border_color(rgb(t.edge))
            .bg(rgb(t.selected))
            .text_size(px(12.))
            .child(header);
        if r.shortcuts {
            let mut list = div()
                .id("shortcut-list")
                .flex()
                .flex_col()
                .min_h_0()
                .overflow_y_scroll();
            for line in include_str!("../../../reviews/shortcuts.tsv").lines() {
                let mut columns = line.split('\t');
                let key = columns.next().unwrap();
                let row = div().flex_none().py(px(4.));
                list = list.child(if let Some(label) = columns.next() {
                    row.flex()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(rgb(t.edge))
                        .child(div().px(px(4.)).bg(rgb(t.panel)).rounded(px(4.)).child(key))
                        .child(label)
                } else {
                    row.mt(px(6.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(key)
                });
            }
            return Some(card.child(list));
        }
        let card = card.child(picker).child(buttons);
        if r.menu {
            let mut menu = div()
                .id("tutorial-menu")
                .flex()
                .flex_col()
                .min_h_0()
                .overflow_y_scroll()
                .bg(rgb(t.panel))
                .rounded(px(5.));
            let mut genre = "";
            for (at, entry) in r.scenes.iter().enumerate() {
                if genre != entry.genre {
                    genre = &entry.genre;
                    menu = menu.child(
                        div()
                            .flex_none()
                            .px(px(8.))
                            .py(px(5.))
                            .text_color(rgb(t.muted))
                            .child(entry.genre.clone()),
                    );
                }
                menu = menu.child(
                    div()
                        .id(("tutorial", at))
                        .flex_none()
                        .px(px(15.))
                        .py(px(5.))
                        .when(at == r.at, |d| d.text_color(rgb(t.accent)))
                        .cursor_pointer()
                        .hover(move |d| d.bg(rgb(t.field)))
                        .on_click(cx.listener(move |s, _, w, cx| s.begin_review(at, false, w, cx)))
                        .child(entry.tool.clone()),
                );
            }
            return Some(card.child(menu));
        }
        let hints = div()
            .id("tutorial-hints")
            .flex()
            .flex_col()
            .gap(px(5.))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&r.scroll)
            .children(scene.hints.iter().enumerate().map(|(i, hint)| {
                let (text, keys) = marked(&format!("{}.  {hint}", i + 1));
                let (ink, back) = if r.hint == i + 1 {
                    (t.accent, 0xffffff)
                } else {
                    (t.accent, t.surface)
                };
                div()
                    .flex_none()
                    .px(px(3.))
                    .rounded(px(5.))
                    .when(r.hint == i + 1, |s| {
                        s.bg(rgb(t.accent)).text_color(rgb(0xffffff))
                    })
                    .child(StyledText::new(text).with_highlights(keys.into_iter().map(
                        move |range| {
                            let key = HighlightStyle {
                                color: Some(rgb(ink).into()),
                                background_color: Some(rgb(back).into()),
                                font_weight: Some(gpui::FontWeight::BOLD),
                                ..Default::default()
                            };
                            (range, key)
                        },
                    )))
            }));
        Some(
            card.child(
                div()
                    .flex_none()
                    .mt(px(4.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(scene.title.clone()),
            )
            .child(hints),
        )
    }
}

#[cfg(test)]
pub(super) fn test_demo_input(s: &mut Studio, w: &mut Window, cx: &mut Context<Studio>) {
    let start = |s: &mut Studio| {
        s.review = Some(Review {
            playing: true,
            hint: 1,
            pointer: Some((Point::ZERO, true)),
            ..Review::default()
        });
    };
    let key = |name| KeyDownEvent {
        keystroke: Keystroke::parse(name).unwrap(),
        is_held: false,
    };
    start(s);
    let selected = s.editor.primary();
    let before = s.editor.doc().clone();
    s.editor.begin_scrub(Field::Twist, 0.);
    s.editor.drag_to(Point::new(0.3, 0.), false, 0.);
    assert!(s.editor.dragging());
    assert_ne!(s.editor.doc(), &before);
    s.key(&key("tab"), w, cx);
    assert!(s.scripted());
    s.key(&key("escape"), w, cx);
    let r = s.review.as_ref().unwrap();
    assert!(!r.playing && r.pointer.is_none() && r.hint == 0 && r.run == 1);
    assert!(!s.editor.dragging());
    assert_eq!(s.editor.doc(), &before);
    assert_eq!(s.editor.primary(), selected);

    start(s);
    s.review.as_mut().unwrap().injecting = true;
    s.key(&key("p"), w, cx);
    assert!(s.tool == Tool::Pen);
    s.review.as_mut().unwrap().injecting = false;
    assert!(s.scripted());
    s.pen.push(Point::new(10., 10.));
    s.pen.release();
    s.pen.push(Point::new(20., 20.));
    s.key(&key("escape"), w, cx);
    assert!(s.tool == Tool::Pen && !s.pen.pressing());
    assert_eq!(s.pen.nodes().len(), 1);
    s.pen = Pen::default();
    start(s);
    s.key(&key("v"), w, cx);
    assert!(s.tool == Tool::Select && !s.scripted());

    start(s);
    let wheel = ScrollWheelEvent {
        position: s.window_position(s.world(s.view.center())),
        delta: gpui::ScrollDelta::Lines(point(0., 3.)),
        modifiers: Default::default(),
        touch_phase: Default::default(),
    };
    s.review.as_mut().unwrap().capture = true;
    s.wheel(&wheel, w, cx);
    assert!(s.scripted() && s.glide.is_none());
    s.review.as_mut().unwrap().capture = false;
    s.wheel(&wheel, w, cx);
    assert!(!s.scripted() && s.goal().zoom > s.camera.zoom);
    s.glide = None;
    s.review = None;
    s.editor.select(selected, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_has_artwork_hints_and_pictures() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reviews");
        for file in std::fs::read_dir(&folder).unwrap() {
            let path = file.unwrap().path();
            if !path.extension().is_some_and(|ext| ext == "review") {
                continue;
            }
            let scene = read_scene(&folder, path.file_stem().unwrap().to_str().unwrap()).unwrap();
            let doc = read_art(&folder.join(&scene.art)).unwrap();
            assert!(doc.items().next().is_some(), "{}", scene.name);
            assert!(!scene.hints.is_empty(), "{}", scene.name);
            assert!(scene.demo.iter().any(|s| matches!(s, Step::Shot(_))));
            // Someone who follows the hints has to be told about every tool and selection.
            assert!(scene.setup.is_empty(), "{}", scene.name);
            assert!(matches!(scene.demo[0], Step::Hint(1)), "{}", scene.name);
            for hint in &scene.hints {
                assert!(hint.matches('`').count() % 2 == 0, "{hint}");
            }
        }
    }
    #[test]
    fn tutorial_order_and_legacy_names() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reviews");
        let (list, at) = tutorials(&folder, Some("12-modal"), false).unwrap();
        assert_eq!(list.len(), 18);
        assert_eq!(list[0].tool, "Select");
        assert_eq!(at, 2);
        assert_eq!(list[at].name, "56-direct");
        assert_eq!(list.last().unwrap().tool, "Variation Grid");
        let (old, _) = tutorials(&folder, Some("12-modal"), true).unwrap();
        assert_eq!(old[0].name, "12-modal");
        let (list, at) = tutorials(&folder, Some("55-text"), false).unwrap();
        assert_eq!((list.len(), list[at].tool.as_str()), (18, "Text"));
    }
    #[test]
    fn mistakes_name_the_line() {
        let parse = |line: &str| Scene::parse("x", &format!("title T\nopen a.svg\n{line}"));
        assert_eq!(parse("click 1 2").unwrap().setup.len(), 2);
        for bad in [
            "clik 1 2",
            "move 1",
            "expect shapes many",
            "hold hyper",
            "step 1",
        ] {
            assert!(parse(bad).unwrap_err().contains("line 3"), "{bad}");
        }
    }
}

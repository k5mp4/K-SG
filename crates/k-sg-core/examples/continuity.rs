//! Rebuild the three editable continuity exercises in examples/continuity.ksg.
use k_sg_core::*;
use kurbo::Affine;
use std::path::Path;

fn main() -> Result<(), String> {
    let mut e = Editor::default();
    let wave = "M30 202 C40 78 108 150 150 150 C192 150 260 246 270 98";
    let mut frames = vec![];
    for (x, name, data, color, lock) in [
        (0., "01   /   G1 tangent", wave, 0xc2621a, false),
        (330., "02   /   G2 locked", wave, 0x008578, true),
        (
            660.,
            "03   /   Round corners",
            "M46 218 L46 86 L150 86 L150 214 L254 214 L254 82",
            BLUE,
            false,
        ),
    ] {
        e.create(Point::new(x, 0.), Kind::Frame { clip: true }, 0xfffdf7);
        e.drag_to(Point::new(x + 300., 300.), false, 0.);
        e.finish();
        e.command(Command::Rename(name.into()));
        frames.push(e.primary().unwrap());
        let curve = Affine::scale(1. / 300.) * BezPath::from_svg(data).unwrap();
        let mut item = Item::new(Kind::Path(curve), Rect::new(x, 0., x + 300., 300.), INK);
        item.name = name.split_once('/').unwrap().1.trim().to_owned();
        item.fill = None;
        item.stroke = Some(color);
        item.width = 8.;
        e.insert(vec![item], Vec2::ZERO);
        e.command(Command::LineCap(Cap::Round));
        if lock {
            e.press_curve(Point::new(x + 150., 150.), 2., false, false);
            e.finish();
            e.toggle_g2()?;
            assert_eq!(e.selected_junctions()[0].continuity, Continuity::Smooth);
        }
    }
    let text = e.doc().encode()?;
    let reopened = Editor::new(Document::decode(&text)?);
    for frame in frames {
        assert_eq!(reopened.children(frame).len(), 1);
        import_svg(&reopened.svg(Some(frame))?)?;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/continuity.ksg");
    if path.exists() {
        return Err("Example already exists".into());
    }
    save_atomic(&path, &text)
}

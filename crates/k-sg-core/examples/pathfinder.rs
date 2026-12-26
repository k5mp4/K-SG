//! Build three small, editable exercises and check their SVG output.
use k_sg_core::*;
use std::path::Path;

fn add(e: &mut Editor, kind: Kind, rect: Rect, color: u32, name: &str) -> Id {
    e.create(rect.origin(), kind, color);
    e.drag_to(Point::new(rect.x1, rect.y1), false, 0.);
    e.finish();
    e.command(Command::Rename(name.into()));
    e.primary().unwrap()
}

fn main() -> Result<(), String> {
    let mut e = Editor::default();
    let mut frames = vec![];
    for (x, name) in [
        (0., "01   /   Union + XOR"),
        (330., "02   /   Subtract + Intersect"),
        (660., "03   /   Join + Curvature"),
    ] {
        frames.push(add(
            &mut e,
            Kind::Frame { clip: true },
            Rect::new(x, 0., x + 300., 300.),
            0xfffdf7,
            name,
        ));
    }
    let a = add(
        &mut e,
        Kind::Ellipse,
        Rect::new(53., 53., 207., 207.),
        BLUE,
        "A  ·  Indigo",
    );
    add(
        &mut e,
        Kind::Ellipse,
        Rect::new(93., 93., 247., 247.),
        0x00ae85,
        "B  ·  Mint",
    );
    e.select(Some(a), true);
    e.command(Command::Stroke(Some(INK)));
    e.command(Command::Set(Field::Width, 24.));
    e.pathfinder(Channel::Fill, Some(Operation::Union))?;
    e.pathfinder(Channel::Stroke, Some(Operation::Xor))?;

    let c = add(
        &mut e,
        Kind::Radial(Radial {
            count: 9,
            inner: 0.58,
            roundness: 0.65,
            twist: 0.25,
            ..Default::default()
        }),
        Rect::new(346., 16., 614., 284.),
        ORANGE,
        "C  ·  Petals",
    );
    add(
        &mut e,
        Kind::Ellipse,
        Rect::new(402., 72., 558., 228.),
        INK,
        "D  ·  Aperture",
    );
    e.select(Some(c), true);
    e.command(Command::Stroke(Some(BLUE)));
    e.command(Command::Set(Field::Width, 18.));
    e.pathfinder(Channel::Fill, Some(Operation::Subtract))?;
    e.pathfinder(Channel::Stroke, Some(Operation::Intersect))?;

    for (name, points) in [
        (
            "E  ·  Left",
            [
                (700., 169., 0., -52.),
                (752., 82., 42., 0.),
                (802., 150., 16., 40.),
            ],
        ),
        (
            "F  ·  Right",
            [
                (818., 150., 16., 40.),
                (868., 218., 42., 0.),
                (920., 131., 0., -52.),
            ],
        ),
    ] {
        let mut pen = Pen::default();
        for (x, y, dx, dy) in points {
            pen.push(Point::new(x, y));
            pen.drag(Point::new(x + dx, y + dy), 1., false);
            pen.release();
        }
        e.add_path(&pen, false).ok_or("Invalid pen draft")?;
        e.command(Command::Rename(name.into()));
        e.command(Command::Set(Field::Width, 14.));
        e.command(Command::LineCap(Cap::Round));
        e.command(Command::Stroke(Some(0x008578)));
    }
    let text = e.doc().encode()?;
    let reopened = Editor::new(Document::decode(&text)?);
    assert_eq!(reopened.effects().len(), 4);
    for frame in frames {
        assert_eq!(reopened.children(frame).len(), 2);
        import_svg(&reopened.svg(Some(frame))?)?;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/pathfinder.ksg");
    if path.exists() {
        return Err("Example already exists".into());
    }
    save_atomic(&path, &text)
}

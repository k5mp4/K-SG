//! Drag layers to another place in the list.
use Layer::{Group, Item as Shape};
use k_sg_core::*;
use std::collections::HashSet;

type Rows = Vec<(Layer, usize)>;

fn square(e: &mut Editor, x: f64) -> Id {
    let r = Rect::new(x, 0., x + 100., 100.);
    let item = Item::new(Kind::Rectangle { radius: 0. }, r, INK);
    e.insert(vec![item], Vec2::ZERO);
    e.primary().unwrap()
}
fn squares<const N: usize>(e: &mut Editor) -> [Id; N] {
    std::array::from_fn(|k| square(e, k as f64 * 150.))
}
fn choose(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        if !e.selected().contains(&id) {
            e.select(Some(id), true)
        }
    }
}
fn group(e: &mut Editor, ids: &[Id]) -> Id {
    choose(e, ids);
    e.group().unwrap();
    e.selected_group().unwrap()
}
fn frame(e: &mut Editor, r: Rect) -> Id {
    let item = Item::new(Kind::Frame { clip: false }, r, 0xffffff);
    e.insert(vec![item], Vec2::ZERO);
    e.primary().unwrap()
}
/// All lines, with the content of frames below them.
fn rows(e: &Editor) -> Rows {
    let mut all = vec![];
    for (l, depth) in e.layers(None, &HashSet::new()) {
        all.push((l, depth));
        if let Shape(id) = l
            && e.item(id).kind.frame()
        {
            let inside = e.layers(Some(id), &HashSet::new());
            all.extend(inside.iter().map(|&(l, d)| (l, d + 1)))
        }
    }
    all
}
/// The lines that stay in the list during a drag.
fn others(e: &Editor, moved: &[Layer]) -> Rows {
    let mut skip = usize::MAX;
    let mut left = rows(e);
    left.retain(|&(l, depth)| {
        if depth > skip {
            return false;
        }
        skip = if moved.contains(&l) {
            depth
        } else {
            usize::MAX
        };
        skip == usize::MAX
    });
    left
}
#[track_caller]
fn drop(e: &mut Editor, l: Layer, gap: usize, depth: usize) -> Result<(), &'static str> {
    let moved = e.lifted(l);
    let (gap, depth, to) = e.land_at(&moved, &others(e, &moved), gap, depth);
    let result = e.move_layers(&moved, to);
    if result.is_ok() {
        assert_eq!(rows(e)[gap], (moved[0], depth), "shown where it lands");
    }
    result
}

#[test]
fn a_shape_goes_to_any_place_in_one_step() {
    let mut e = Editor::default();
    let [a, b, c, d] = squares(&mut e);
    let before = e.doc().clone();
    e.select(Some(a), false);
    drop(&mut e, Shape(a), 1, 0).unwrap();
    let shown = |e: &Editor| rows(e).iter().map(|r| r.0).collect::<Vec<_>>();
    assert_eq!(shown(&e), [d, a, c, b].map(Shape));
    assert_eq!(e.selected(), [a]);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.redo();
    assert_eq!(shown(&e), [d, a, c, b].map(Shape));
}
#[test]
fn nothing_happens_at_the_same_place() {
    let mut e = Editor::default();
    let [a, b, c] = squares(&mut e);
    // The members do not lie next to each other in the stored order.
    let g = group(&mut e, &[a, c]);
    let doc = e.doc().clone();
    let undo = e.revision();
    for (l, gap, depth) in [(Group(g), 0, 0), (Shape(b), 3, 0), (Shape(a), 2, 1)] {
        e.select(None, false);
        drop(&mut e, l, gap, depth).unwrap();
        assert_eq!((e.doc(), e.revision()), (&doc, undo))
    }
}
#[test]
fn depth_chooses_between_a_group_and_its_surroundings() {
    let mut e = Editor::default();
    let [a, b, c, d] = squares(&mut e);
    let g = group(&mut e, &[b, c]);
    // d, g(c, b), a
    e.select_item(d, false);
    drop(&mut e, Shape(d), 3, 1).unwrap();
    let inside = [
        (Group(g), 0),
        (Shape(c), 1),
        (Shape(b), 1),
        (Shape(d), 1),
        (Shape(a), 0),
    ];
    assert_eq!(rows(&e), inside);
    drop(&mut e, Shape(d), 3, 0).unwrap();
    let below = [
        (Group(g), 0),
        (Shape(c), 1),
        (Shape(b), 1),
        (Shape(d), 0),
        (Shape(a), 0),
    ];
    assert_eq!(rows(&e), below);
    // Between two members there is only one choice.
    drop(&mut e, Shape(d), 2, 0).unwrap();
    assert_eq!(e.item(d).group, Some(g));
    // The last ones take their group with them.
    for id in [b, c, d] {
        e.select_item(id, false);
        drop(&mut e, Shape(id), 0, 0).unwrap()
    }
    assert!(e.doc().groups().is_empty());
    // A group into another one, and never into itself.
    let inner = group(&mut e, &[a, b]);
    let outer = group(&mut e, &[c, d]);
    e.select_group(inner, false);
    let to = Landing {
        group: Some(outer),
        ..Default::default()
    };
    e.move_layers(&[Group(inner)], to).unwrap();
    assert_eq!(e.doc().groups()[&inner].parent, Some(outer));
    let to = Landing {
        group: Some(inner),
        ..Default::default()
    };
    assert!(e.move_layers(&[Group(outer)], to).is_err());
}
#[test]
fn selected_layers_move_together() {
    let mut e = Editor::default();
    let [a, b, c, d, f] = squares(&mut e);
    let g = group(&mut e, &[a, b]);
    choose(&mut e, &[f, a]);
    assert_eq!(e.lifted(Group(g)), [Shape(f), Group(g)]);
    assert_eq!(e.lifted(Shape(c)), [Shape(c)]);
    // One line inside of a selected group goes alone.
    assert_eq!(e.lifted(Shape(b)), [Shape(b)]);
    drop(&mut e, Shape(f), 1, 0).unwrap();
    let all = [
        (Shape(d), 0),
        (Shape(f), 0),
        (Group(g), 0),
        (Shape(b), 1),
        (Shape(a), 1),
        (Shape(c), 0),
    ];
    assert_eq!(rows(&e), all);
    assert_eq!(e.selected().len(), 3)
}
#[test]
fn shapes_stay_in_place_in_another_frame() {
    let mut e = Editor::default();
    let one = frame(&mut e, Rect::new(1000., 500., 1400., 900.));
    let two = frame(&mut e, Rect::new(2000., 0., 2400., 400.));
    let [a, b] = squares(&mut e);
    let g = group(&mut e, &[a, b]);
    let place = e.eval(a).rect;
    let into = |frame| Landing {
        frame: Some(frame),
        ..Default::default()
    };
    e.move_layers(&[Group(g)], into(one)).unwrap();
    assert_eq!((e.item(a).parent, e.eval(a).rect), (Some(one), place));
    e.move_layers(&[Shape(a)], into(two)).unwrap();
    assert_eq!((e.item(a).parent, e.eval(a).rect), (Some(two), place));
    assert_eq!((e.item(b).parent, e.item(b).group), (Some(one), Some(g)));
    assert!(e.move_layers(&[Shape(one)], into(two)).is_err());
    // A frame only stops between others, and brings its content.
    e.select(Some(one), false);
    let moved = e.lifted(Shape(one));
    let left = others(&e, &moved);
    assert_eq!(left, [(Shape(two), 0), (Shape(a), 1)]);
    let (gap, depth, to) = e.land_at(&moved, &left, 1, 1);
    assert_eq!((gap, depth, to), (0, 0, Landing::default()));
    e.move_layers(&moved, to).unwrap();
    assert_eq!(e.eval(b).rect, Rect::new(150., 0., 250., 100.));
    Document::decode(&e.doc().encode().unwrap()).unwrap();
}
#[test]
fn what_belongs_together_is_not_torn_apart() {
    let mut e = Editor::default();
    let host = frame(&mut e, Rect::new(1000., 0., 1400., 400.));
    let [a, b, c, d] = squares(&mut e);
    choose(&mut e, &[a, b]);
    e.pathfinder(Channel::Fill, Some(Operation::Union)).unwrap();
    let into = Landing {
        frame: Some(host),
        ..Default::default()
    };
    assert!(e.move_layers(&[Shape(a)], into).is_err());
    e.move_layers(&[Shape(b), Shape(a)], into).unwrap();
    choose(&mut e, &[c]);
    e.make_part().unwrap();
    let copy = e.selected_group().unwrap();
    let inside = Landing {
        group: Some(copy),
        ..Default::default()
    };
    assert!(e.move_layers(&[Shape(d)], inside).is_err());
    // The copy itself goes anywhere.
    let place = e.eval(c).rect;
    e.move_layers(&[Group(copy)], into).unwrap();
    assert_eq!(e.eval(c).rect, place);
    assert_eq!(
        e.doc()
            .copies(e.doc().parts().keys().next().copied().unwrap())
            .count(),
        1
    );
    // A clip ends without its mask.
    let [x, y] = squares(&mut e);
    choose(&mut e, &[x, y]);
    e.mask().unwrap();
    assert!(e.is_mask(y));
    e.move_layers(&[Shape(y)], Landing::default()).unwrap();
    assert!(!e.is_mask(y) && e.masked_by(x).is_none());
}
#[test]
fn relations_take_shapes_from_the_list() {
    let mut e = Editor::default();
    let [a, b, c] = squares(&mut e);
    choose(&mut e, &[a, b]);
    e.relate(RelationKind::EqualWidth).unwrap();
    let id = e.doc().relations()[0].id;
    e.relate(RelationKind::Distance).unwrap();
    let gap = e.doc().relations()[1].id;
    choose(&mut e, &[c]);
    e.command(Command::Set(Field::W, 40.));
    let before = e.doc().clone();
    e.join(id, &[c]).unwrap();
    assert_eq!(e.eval(c).rect.width(), 100.);
    assert_eq!(e.selected(), [c]);
    assert!(e.can_join(id, &[c]).is_err() && e.can_join(gap, &[c]).is_err());
    e.undo();
    assert_eq!(e.doc(), &before);
    e.redo();
    assert!(e.can_leave(id, &[a]) && !e.can_leave(gap, &[a]));
    e.leave(id, &[a]).unwrap();
    assert_eq!(e.relation(id).unwrap().members(), 2);
    assert!(e.leave(id, &[b]).is_err());
}

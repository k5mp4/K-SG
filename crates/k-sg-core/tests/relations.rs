//! Relations between shapes, their strength, and what happens when they clash.
use RelationKind::*;
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
#[track_caller]
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-5, "{a} vs {b}")
}
fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, 0x112233)], Vec2::ZERO);
    e.primary().unwrap()
}
fn bar(e: &mut Editor, x: f64, y: f64, w: f64, h: f64) -> Id {
    let r = Rect::new(x, y, x + w, y + h);
    add(e, Kind::Rectangle { radius: 0. }, r)
}
fn circle(e: &mut Editor, x: f64, y: f64, r: f64) -> Id {
    add(e, Kind::Ellipse, Rect::new(x - r, y - r, x + r, y + r))
}
fn draw(e: &mut Editor, points: &[Point], close: bool) -> Id {
    let mut pen = Pen::default();
    for &p in points {
        pen.push(p);
        pen.release()
    }
    e.add_path(&pen, close).unwrap()
}
fn choose(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        e.select(Some(id), true)
    }
}
fn relate(e: &mut Editor, kind: RelationKind, ids: &[Id]) -> Id {
    choose(e, ids);
    e.relate(kind).unwrap();
    e.doc().relations().last().unwrap().id
}
fn set(e: &mut Editor, id: Id, f: Field, v: f64) {
    choose(e, &[id]);
    e.command(Command::Set(f, v))
}
fn drag(e: &mut Editor, id: Id, from: Point, to: Point) {
    choose(e, &[id]);
    e.press(from, 1., false);
    e.drag_to(to, false, 0.);
}
fn ends(e: &Editor, id: Id) -> [Point; 2] {
    let el = e.eval(id).path.elements();
    [el[0].end_point().unwrap(), el[1].end_point().unwrap()]
}
fn rect(e: &Editor, id: Id) -> Rect {
    e.eval(id).rect
}
fn text(e: &Editor) -> String {
    e.doc().encode().unwrap()
}

#[test]
fn equal_width_follows_around_its_center() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 50., 300.);
    let b = bar(&mut e, 200., 0., 70., 300.);
    relate(&mut e, EqualWidth, &[a, b]);
    // The first one stays, and the second keeps its middle.
    assert_eq!(rect(&e, a), Rect::new(0., 0., 50., 300.));
    close(rect(&e, b).x0, 210.);
    close(rect(&e, b).x1, 260.);
    let before = text(&e);
    choose(&mut e, &[a]);
    e.press(p(50., 300.), 1., false);
    e.drag_to(p(90., 310.), false, 0.);
    close(rect(&e, a).x0, 0.);
    close(rect(&e, a).width(), 90.);
    close(rect(&e, b).width(), 90.);
    close(rect(&e, b).center().x, 235.);
    // The height is not part of it.
    close(rect(&e, b).height(), 300.);
    e.drag_to(p(70., 300.), false, 0.);
    close(rect(&e, b).width(), 70.);
    e.cancel();
    assert_eq!(text(&e), before);
    drag(&mut e, a, p(50., 300.), p(90., 300.));
    e.finish();
    close(rect(&e, b).width(), 90.);
    e.undo();
    assert_eq!(text(&e), before);
    e.redo();
    close(rect(&e, b).width(), 90.);
    // A number does the same.
    set(&mut e, b, Field::W, 64.);
    close(rect(&e, a).width(), 64.);
    close(rect(&e, a).center().x, 45.);
}
#[test]
fn a_limit_stops_the_edit_and_is_named() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 50., 300.);
    let b = bar(&mut e, 200., 0., 50., 300.);
    let equal = relate(&mut e, EqualWidth, &[a, b]);
    let limit = relate(&mut e, MaxWidth, &[b]);
    e.command(Command::Set(Field::Relation(limit), 72.));
    assert_eq!(e.relation(limit).unwrap().value, 72.);
    drag(&mut e, a, p(50., 300.), p(104., 300.));
    close(rect(&e, a).x0, 0.);
    close(rect(&e, a).width(), 72.);
    close(rect(&e, b).width(), 72.);
    let mut clash = e.clashing().to_vec();
    clash.sort_unstable();
    assert_eq!(clash, [equal, limit]);
    // Below the limit nothing is in the way.
    e.drag_to(p(60., 300.), false, 0.);
    close(rect(&e, b).width(), 60.);
    assert!(e.clashing().is_empty());
    e.drag_to(p(104., 300.), false, 0.);
    e.finish();
    assert_eq!(e.clashing().len(), 2);
    // Without the link, only one of them changes.
    e.set_strength(equal, Strength::Off).unwrap();
    set(&mut e, a, Field::W, 104.);
    close(rect(&e, a).width(), 104.);
    close(rect(&e, b).width(), 72.);
    // Back on, the limit wins again.
    e.set_strength(equal, Strength::Hard).unwrap();
    close(rect(&e, a).width(), rect(&e, b).width());
    assert!(rect(&e, a).width() < 72.001);
    // A smaller limit makes both thinner.
    choose(&mut e, &[b]);
    e.command(Command::Set(Field::Relation(limit), 40.));
    close(rect(&e, a).width(), 40.);
    close(rect(&e, b).width(), 40.);
}
#[test]
fn equal_spacing_keeps_the_ends() {
    let mut e = Editor::default();
    let bars = [0., 90., 260.].map(|y| bar(&mut e, 0., y, 300., 50.));
    // The order of the selection does not matter.
    relate(&mut e, EqualSpacing, &[bars[1], bars[2], bars[0]]);
    close(rect(&e, bars[0]).y0, 0.);
    close(rect(&e, bars[1]).y0, 130.);
    close(rect(&e, bars[2]).y0, 260.);
    drag(&mut e, bars[2], p(150., 285.), p(150., 345.));
    e.finish();
    close(rect(&e, bars[0]).y0, 0.);
    close(rect(&e, bars[1]).y0, 160.);
    close(rect(&e, bars[1]).height(), 50.);
    close(rect(&e, bars[2]).y0, 320.);
    // A thicker bar takes the space from both gaps.
    set(&mut e, bars[1], Field::H, 90.);
    let gaps = [0, 1].map(|k| rect(&e, bars[k + 1]).y0 - rect(&e, bars[k]).y1);
    close(gaps[0], gaps[1]);
}
#[test]
fn a_circle_stays_on_a_turning_line() {
    let mut e = Editor::default();
    let line = draw(&mut e, &[p(0., 200.), p(400., 200.)], false);
    let ball = circle(&mut e, 180., 100., 40.);
    relate(&mut e, Tangent, &[line, ball]);
    close(rect(&e, ball).center().y, 200. - 40. - 1.5);
    close(rect(&e, ball).center().x, 180.);
    // A parallel line at a fixed distance.
    let below = draw(&mut e, &[p(0., 300.), p(400., 320.)], false);
    relate(&mut e, Parallel, &[line, below]);
    let length = 400_f64.hypot(20.);
    let [a, b] = ends(&e, below);
    close(a.y, b.y);
    close(a.distance(b), length);
    let distance = relate(&mut e, Distance, &[line, below]);
    choose(&mut e, &[line]);
    e.press_points(p(400., 200.), 1., false, false, false);
    e.drag_to(p(380., 60.), false, 0.);
    let [a, b] = ends(&e, line);
    assert!(a.distance(p(0., 200.)) < 1e-6 && b.distance(p(380., 60.)) < 1e-6);
    let along = (b - a).normalize();
    let c = rect(&e, ball).center();
    close(along.cross(c - a).abs(), 41.5);
    close(rect(&e, ball).width(), 80.);
    close(rect(&e, ball).height(), 80.);
    let [c, d] = ends(&e, below);
    close(along.cross((d - c).normalize()), 0.);
    close(c.distance(d), length);
    let gap = e.relation(distance).unwrap().value;
    close(along.cross(c.midpoint(d) - a).abs(), gap + 3.);
    e.finish();
    e.undo();
    close(ends(&e, line)[1].y, 200.);
    close(rect(&e, ball).center().y, 158.5);
}
#[test]
fn a_fixed_line_lets_the_circle_slide() {
    let mut e = Editor::default();
    let line = draw(&mut e, &[p(0., 200.), p(400., 200.)], false);
    let ball = circle(&mut e, 180., 158.5, 40.);
    relate(&mut e, Tangent, &[line, ball]);
    let fixed = relate(&mut e, Fixed, &[line]);
    drag(&mut e, ball, p(180., 158.), p(260., 90.));
    close(rect(&e, ball).center().x, 260.);
    close(rect(&e, ball).center().y, 158.5);
    close(rect(&e, ball).width(), 80.);
    assert!(e.clashing().is_empty());
    // Straight up it goes nowhere, and the reason is shown.
    e.drag_to(p(180., 20.), false, 0.);
    close(rect(&e, ball).center().y, 158.5);
    assert_eq!(e.clashing().len(), 2);
    e.cancel();
    drag(&mut e, line, p(20., 200.), p(20., 240.));
    close(ends(&e, line)[0].y, 200.);
    assert_eq!(e.clashing(), [fixed]);
    e.finish();
    assert_eq!(e.clashing(), [fixed]);
    close(ends(&e, line)[0].y, 200.);
}
#[test]
fn a_blocked_drag_leaves_nothing_to_undo() {
    let mut e = Editor::default();
    let a = bar(&mut e, 720., 160., 100., 100.);
    let b = bar(&mut e, 700., 460., 140., 80.);
    relate(&mut e, Distance, &[a, b]);
    relate(&mut e, Fixed, &[b]);
    let doc = e.doc().clone();
    for to in [120., 133.7, 290.1] {
        drag(&mut e, a, p(770., 210.), p(770., to));
        e.finish();
        assert_eq!(e.doc(), &doc);
    }
    // The last entry is still the one that fixed the second shape.
    e.undo();
    assert_eq!(e.doc().relations().len(), 1);
}
#[test]
fn soft_gives_way_and_guides_do_nothing() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 40., 100.);
    let b = bar(&mut e, 100., 0., 40., 100.);
    let c = bar(&mut e, 240., 0., 40., 100.);
    let gap = relate(&mut e, Distance, &[a, b]);
    close(e.relation(gap).unwrap().value, 60.);
    relate(&mut e, Fixed, &[b]);
    // Two hard ones leave no way.
    set(&mut e, a, Field::X, 30.);
    close(rect(&e, a).x0, 0.);
    assert_eq!(e.clashing().len(), 2);
    e.set_strength(gap, Strength::Soft).unwrap();
    set(&mut e, a, Field::X, 30.);
    close(rect(&e, a).x0, 30.);
    close(rect(&e, b).x0, 100.);
    // Between free shapes, a soft one works as well.
    let soft = relate(&mut e, Distance, &[b, c]);
    e.set_strength(soft, Strength::Guide).unwrap();
    set(&mut e, c, Field::X, 300.);
    close(rect(&e, c).x0, 300.);
    e.set_strength(soft, Strength::Soft).unwrap();
    close(rect(&e, c).x0, 240.);
}
#[test]
fn a_clash_leaves_everything_as_it_was() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 40., 100.);
    let b = bar(&mut e, 100., 0., 60., 100.);
    relate(&mut e, Fixed, &[a]);
    relate(&mut e, Fixed, &[b]);
    let before = text(&e);
    choose(&mut e, &[a, b]);
    assert!(e.relate(EqualWidth).is_err());
    assert_eq!(text(&e), before);
    assert_eq!(e.clashing().len(), 2);
}
#[test]
fn stems_of_one_letter_share_their_width() {
    let mut e = Editor::default();
    let h = [
        (0., 0.),
        (50., 0.),
        (50., 150.),
        (200., 150.),
        (200., 0.),
        (270., 0.),
        (270., 350.),
        (200., 350.),
        (200., 190.),
        (50., 190.),
        (50., 350.),
        (0., 350.),
    ];
    let id = draw(&mut e, &h.map(|(x, y)| p(x, y)), true);
    e.select_all_anchors();
    assert!(e.can_relate(EqualWidth) && !e.can_relate(EqualSpacing) && !e.can_relate(Tangent));
    e.relate(EqualWidth).unwrap();
    let xs = |e: &Editor| {
        let el = e.eval(id).path.elements();
        [0, 1, 4, 5, 6, 7, 8, 9, 10, 11].map(|k| el[k].end_point().unwrap().x)
    };
    let [a, b, c, d, ..] = xs(&e);
    close(b - a, 50.);
    close(d - c, 50.);
    close((c + d) * 0.5, 235.);
    // Pull the inner side of the left stem. It consists of two lines.
    choose(&mut e, &[id]);
    e.press_points(p(50., 20.), 1., false, false, false);
    e.finish();
    e.press_points(p(50., 340.), 1., false, false, true);
    e.finish();
    e.nudge_points(Vec2::new(10., 0.), false);
    let v = xs(&e);
    close(v[0], 0.);
    close(v[1] - v[0], 60.);
    close(v[3] - v[2], 60.);
    close((v[2] + v[3]) * 0.5, 235.);
    // Both parts of each side move together.
    close(v[1], v[7]);
    close(v[2], v[6]);
    // A new point does not confuse the sides.
    e.press_points(p(100., 150.), 1., true, false, false);
    e.finish();
    assert_eq!(e.doc().relations().len(), 1);
    e.press_points(p(0., 100.), 1., false, false, false);
    e.drag_to(p(-20., 100.), false, 0.);
    e.finish();
    let r = rect(&e, id);
    close(r.x0, -20.);
    close(r.x1, 235. + 40.);
    let copy = Document::decode(&text(&e)).unwrap();
    assert_eq!(&copy, e.doc());
}
#[test]
fn sides_become_level_and_square() {
    let mut e = Editor::default();
    let id = draw(
        &mut e,
        &[p(0., 0.), p(200., 10.), p(220., 150.), p(10., 160.)],
        true,
    );
    e.press_points(p(100., 5.), 1., false, false, false);
    e.finish();
    assert!(e.can_relate(Horizontal) && !e.can_relate(Vertical));
    e.relate(Horizontal).unwrap();
    let at = |e: &Editor, k: usize| e.eval(id).path.elements()[k].end_point().unwrap();
    close(at(&e, 0).y, at(&e, 1).y);
    choose(&mut e, &[id]);
    e.press_points(p(100., 5.), 1., false, false, false);
    e.finish();
    e.press_points(at(&e, 2), 1., false, false, true);
    e.finish();
    e.relate(Perpendicular).unwrap();
    close(at(&e, 1).x, at(&e, 2).x);
    close(at(&e, 0).y, at(&e, 1).y);
    // Moving a corner keeps both.
    e.press_points(at(&e, 1), 1., false, false, false);
    e.drag_to(at(&e, 1) + Vec2::new(30., -20.), false, 0.);
    e.finish();
    close(at(&e, 1).x, at(&e, 2).x);
    close(at(&e, 0).y, at(&e, 1).y);
}
#[test]
fn ends_meet_and_centers_align() {
    let mut e = Editor::default();
    let a = draw(&mut e, &[p(0., 0.), p(100., 0.)], false);
    let b = draw(&mut e, &[p(110., 10.), p(110., 100.)], false);
    relate(&mut e, Coincident, &[a, b]);
    assert!(ends(&e, b)[0].distance(p(100., 0.)) < 1e-6);
    assert!(ends(&e, b)[1].distance(p(100., 90.)) < 1e-6);
    let c = bar(&mut e, 300., 0., 40., 40.);
    let d = bar(&mut e, 400., 30., 40., 80.);
    relate(&mut e, Horizontal, &[c, d]);
    close(rect(&e, c).y0, 0.);
    close(rect(&e, d).center().y, 20.);
    drag(&mut e, d, p(420., 20.), p(450., 70.));
    e.finish();
    close(rect(&e, c).center().y, 70.);
    close(rect(&e, c).x0, 300.);
}
#[test]
fn equal_radius_and_length() {
    let mut e = Editor::default();
    let a = circle(&mut e, 0., 0., 40.);
    let b = circle(&mut e, 200., 0., 60.);
    relate(&mut e, EqualRadius, &[a, b]);
    close(rect(&e, b).width(), 80.);
    close(rect(&e, b).center().x, 200.);
    set(&mut e, b, Field::W, 50.);
    close(rect(&e, b).height(), 50.);
    close(rect(&e, a).width(), 50.);
    close(rect(&e, a).height(), 50.);
    let c = draw(&mut e, &[p(0., 100.), p(100., 100.)], false);
    let d = draw(&mut e, &[p(0., 200.), p(30., 240.)], false);
    relate(&mut e, EqualLength, &[c, d]);
    let [u, v] = ends(&e, d);
    close(u.distance(v), 100.);
    close((v - u).cross(Vec2::new(3., 4.)), 0.);
}
#[test]
fn copies_and_deletion_take_relations_along() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 50., 300.);
    let b = bar(&mut e, 200., 0., 50., 300.);
    let c = bar(&mut e, 400., 0., 50., 300.);
    relate(&mut e, EqualWidth, &[a, b, c]);
    choose(&mut e, &[a, b, c]);
    e.copy();
    e.paste();
    assert_eq!(e.doc().relations().len(), 2);
    let new = e.selected().to_vec();
    set(&mut e, new[0], Field::W, 80.);
    close(rect(&e, new[2]).width(), 80.);
    close(rect(&e, a).width(), 50.);
    choose(&mut e, &[c]);
    e.command(Command::Delete);
    assert_eq!(e.doc().relations()[0].members(), 2);
    choose(&mut e, &[b]);
    e.command(Command::Delete);
    assert_eq!(e.doc().relations().len(), 1);
    e.undo();
    e.undo();
    assert_eq!(e.doc().relations()[0].members(), 3);
    // A copy of a part cannot have relations.
    choose(&mut e, &[a]);
    e.make_part().unwrap();
    assert_eq!(e.doc().relations()[0].members(), 2);
}
#[test]
fn moving_everything_changes_nothing_else() {
    let mut e = Editor::default();
    let a = bar(&mut e, 0., 0., 50., 300.);
    let b = bar(&mut e, 200., 0., 50., 300.);
    relate(&mut e, Distance, &[a, b]);
    choose(&mut e, &[a, b]);
    e.press(p(20., 20.), 1., false);
    e.drag_to(p(50., 40.), false, 0.);
    e.finish();
    assert_eq!(rect(&e, a), Rect::new(30., 20., 80., 320.));
    assert_eq!(rect(&e, b), Rect::new(230., 20., 280., 320.));
    // One alone takes the other along.
    set(&mut e, b, Field::X, 300.);
    close(rect(&e, a).x0, 100.);
    // Asking again takes it away.
    choose(&mut e, &[a, b]);
    assert!(e.related(Distance).is_some());
    e.relate(Distance).unwrap();
    assert!(e.doc().relations().is_empty());
}
#[test]
fn a_sign_lets_one_shape_go() {
    let mut e = Editor::default();
    let bars = [0., 100., 200.].map(|x| bar(&mut e, x, 0., 40., 300.));
    let id = relate(&mut e, EqualWidth, &bars);
    choose(&mut e, &[bars[1]]);
    let mark = e.relation_marks().remove(0);
    assert_eq!(mark.signs.len(), 3);
    let second = mark.signs.iter().position(|s| (s.x - 120.).abs() < 1.);
    e.press_mark(id, second.unwrap()).unwrap();
    assert_eq!(e.relation(id).unwrap().members(), 2);
    set(&mut e, bars[0], Field::W, 60.);
    close(rect(&e, bars[1]).width(), 40.);
    close(rect(&e, bars[2]).width(), 60.);
    // The last two only pause.
    e.press_mark(id, 0).unwrap();
    assert_eq!(e.relation(id).unwrap().strength, Strength::Off);
    set(&mut e, bars[0], Field::W, 30.);
    close(rect(&e, bars[2]).width(), 60.);
    e.press_mark(id, 0).unwrap();
    assert_eq!(e.relation(id).unwrap().strength, Strength::Hard);
    close(rect(&e, bars[0]).width(), rect(&e, bars[2]).width());
    e.select_related(id);
    assert_eq!(e.selected().len(), 2);
}
#[test]
fn a_drawn_circle_counts_as_one() {
    let art = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400">
        <circle cx="100" cy="100" r="40"/><ellipse cx="250" cy="100" rx="40" ry="30"/></svg>"#;
    let mut e = Editor::new(import_svg(art).unwrap());
    let shapes = e.doc().items().filter(|i| !i.kind.frame());
    let shapes: Vec<Id> = shapes.map(|i| i.id).collect();
    choose(&mut e, &shapes);
    assert!(e.can_relate(Tangent) && !e.can_relate(EqualRadius));
    e.relate(Tangent).unwrap();
    let (a, b) = (rect(&e, shapes[0]), rect(&e, shapes[1]));
    close(a.width(), a.height());
    close(b.width() / b.height(), 4. / 3.);
}
#[test]
fn shapes_join_and_leave_later() {
    let mut e = Editor::default();
    let bars = [0., 100., 200., 300.].map(|x| bar(&mut e, x, 0., 40. + x / 10., 300.));
    let id = relate(&mut e, EqualWidth, &bars[..2]);
    let before = text(&e);
    // A member alone says what it is in, but two cannot do without it.
    choose(&mut e, &bars[..1]);
    assert_eq!(e.joining(id), None);
    // The new ones take the width that is there, in either order of selection.
    choose(&mut e, &[bars[3], bars[0], bars[2]]);
    assert_eq!(e.joining(id), Some(Joining::Add(2)));
    assert_eq!(e.join_or_leave(id), Ok(Joining::Add(2)));
    assert_eq!(e.relation(id).unwrap().members(), 4);
    for b in bars {
        close(rect(&e, b).width(), 40.)
    }
    close(rect(&e, bars[3]).center().x, 335.);
    assert_eq!(e.doc().relations().len(), 1);
    let joined = text(&e);
    e.undo();
    assert_eq!(text(&e), before);
    e.redo();
    assert_eq!(text(&e), joined);
    set(&mut e, bars[2], Field::W, 60.);
    close(rect(&e, bars[1]).width(), 60.);
    // Out again, with its shape as it is.
    choose(&mut e, &bars[..2]);
    assert_eq!(e.join_or_leave(id), Ok(Joining::TakeOut(2)));
    set(&mut e, bars[3], Field::W, 30.);
    close(rect(&e, bars[2]).width(), 30.);
    close(rect(&e, bars[0]).width(), 60.);
    let by = e.relations_by_shape();
    assert!(!by.contains_key(&bars[0]));
    assert_eq!(by[&bars[2]][0].id, id);
    Document::decode(&text(&e)).unwrap();
}
#[test]
fn a_row_takes_shapes_in_order() {
    let mut e = Editor::default();
    let row = [0., 100., 300.].map(|y| bar(&mut e, 0., y, 200., 40.));
    let id = relate(&mut e, EqualSpacing, &row);
    close(rect(&e, row[1]).y0, 150.);
    // Far to the side, and still in the direction of the row.
    let new = bar(&mut e, 900., 200., 200., 40.);
    choose(&mut e, &[row[0], new]);
    e.join_or_leave(id).unwrap();
    let tops = [row[0], row[1], new, row[2]].map(|b| rect(&e, b).y0);
    for (top, goal) in tops.into_iter().zip([0., 100., 200., 300.]) {
        close(top, goal)
    }
    close(rect(&e, new).x0, 900.);
    // The rest closes the gap.
    choose(&mut e, &[row[1]]);
    e.join_or_leave(id).unwrap();
    close(rect(&e, new).y0, 150.);
    close(rect(&e, row[2]).y0, 300.);
    choose(&mut e, &[new]);
    assert_eq!(e.joining(id), None);
}
#[test]
fn only_what_fits_can_join() {
    let mut e = Editor::default();
    let (a, b) = (circle(&mut e, 0., 0., 50.), circle(&mut e, 200., 0., 50.));
    let c = bar(&mut e, 400., 0., 40., 40.);
    let radius = relate(&mut e, EqualRadius, &[a, b]);
    let gap = relate(&mut e, Distance, &[a, b]);
    choose(&mut e, &[a, c]);
    assert_eq!(e.joining(radius), None);
    // Two at most.
    assert_eq!(e.joining(gap), None);
    let before = text(&e);
    assert!(e.join_or_leave(gap).is_err());
    assert_eq!(text(&e), before);
    // The one that the others are square to has to stay.
    let line = |e: &mut Editor, a, b| draw(e, &[a, b], false);
    let base = line(&mut e, p(0., 300.), p(300., 300.));
    let up = [50., 150.].map(|x| line(&mut e, p(x, 310.), p(x, 500.)));
    let square = relate(&mut e, Perpendicular, &[base, up[0]]);
    choose(&mut e, &[base, up[1]]);
    e.join_or_leave(square).unwrap();
    choose(&mut e, &[base]);
    assert_eq!(e.joining(square), None);
    choose(&mut e, &[up[0]]);
    assert_eq!(e.joining(square), Some(Joining::TakeOut(1)));
}
#[test]
fn a_clash_keeps_the_members_as_they_were() {
    let mut e = Editor::default();
    let bars = [0., 100., 200.].map(|x| bar(&mut e, x, 0., 40. + x, 300.));
    let id = relate(&mut e, EqualWidth, &bars[..2]);
    let fixed = [bars[0], bars[2]].map(|b| relate(&mut e, Fixed, &[b]));
    choose(&mut e, &[bars[0], bars[2]]);
    let before = text(&e);
    assert!(e.join_or_leave(id).is_err());
    assert_eq!(text(&e), before);
    assert!(e.clashing().iter().any(|c| *c == id || fixed.contains(c)));
}
#[test]
fn stems_and_shapes_share_a_relation() {
    let mut e = Editor::default();
    let h = [
        (0., 0.),
        (40., 0.),
        (40., 100.),
        (160., 100.),
        (160., 0.),
        (220., 0.),
        (220., 300.),
        (160., 300.),
        (160., 140.),
        (40., 140.),
        (40., 300.),
        (0., 300.),
    ];
    let h = draw(&mut e, &h.map(|(x, y)| p(x, y)), true);
    choose(&mut e, &[h]);
    e.select_all_anchors();
    e.relate(EqualWidth).unwrap();
    let id = e.doc().relations()[0].id;
    let b = bar(&mut e, 400., 0., 90., 300.);
    choose(&mut e, &[h, b]);
    e.join_or_leave(id).unwrap();
    assert_eq!(e.relation(id).unwrap().members(), 3);
    close(rect(&e, b).width(), 40.);
    // The shape takes all of its stems along, which would leave one alone.
    choose(&mut e, &[h]);
    assert_eq!(e.joining(id), None);
    choose(&mut e, &[b]);
    assert_eq!(e.joining(id), Some(Joining::TakeOut(1)));
}

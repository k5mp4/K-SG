//! A tiny font for tests, so that they do not depend on installed ones.
//! Every letter is one em wide, and 1000 units make one em.
#![allow(dead_code)]

/// Squares by letter. `x` is built of two that overlap, and `o` has a hole.
const LETTERS: [(char, &[[i16; 4]]); 6] = [
    ('A', &[[100, 0, 900, 700]]),
    ('B', &[[100, 0, 900, 700], [100, 750, 900, 800]]),
    ('o', &[[100, 0, 900, 700], [700, 200, 300, 500]]),
    ('x', &[[100, 0, 600, 700], [400, 100, 900, 600]]),
    ('あ', &[[100, -100, 900, 800]]),
    ('字', &[[50, -100, 950, 850]]),
];
fn be(out: &mut Vec<u8>, v: &[i32]) {
    for v in v {
        out.extend((*v as i16).to_be_bytes())
    }
}
fn long(out: &mut Vec<u8>, v: &[u32]) {
    for v in v {
        out.extend(v.to_be_bytes())
    }
}
/// A square may be given from right to left, which turns its direction.
fn glyph(boxes: &[[i16; 4]]) -> Vec<u8> {
    let mut out = vec![];
    be(&mut out, &[boxes.len() as i32, 0, -200, 1000, 1000]);
    for k in 0..boxes.len() {
        be(&mut out, &[k as i32 * 4 + 3])
    }
    be(&mut out, &[0]);
    out.extend(vec![1u8; boxes.len() * 4]);
    let points: Vec<_> = boxes
        .iter()
        .flat_map(|&[a, b, c, d]| [(a, b), (a, d), (c, d), (c, b)])
        .collect();
    for axis in 0..2 {
        let mut last = 0;
        for p in &points {
            let v = i32::from(if axis == 0 { p.0 } else { p.1 });
            be(&mut out, &[v - last]);
            last = v
        }
    }
    out
}
/// The letters AA stand 200 units closer together.
pub fn build() -> Vec<u8> {
    let count = LETTERS.len() as i32 + 1;
    let (mut glyf, mut loca) = (vec![], vec![0u32, 0]);
    for (_, boxes) in LETTERS {
        glyf.extend(glyph(boxes));
        while !glyf.len().is_multiple_of(4) {
            glyf.push(0)
        }
        loca.push(glyf.len() as u32)
    }
    let mut head = vec![];
    long(&mut head, &[0x10000, 0x10000, 0, 0x5f0f3cf5]);
    be(&mut head, &[0, 1000]);
    long(&mut head, &[0; 4]);
    be(&mut head, &[0, -200, 1000, 1000, 0, 8, 2, 1, 0]);
    let mut hhea = vec![];
    long(&mut hhea, &[0x10000]);
    be(
        &mut hhea,
        &[880, -120, 0, 1000, 0, 0, 1000, 1, 0, 0, 0, 0, 0, 0, 0],
    );
    be(&mut hhea, &[count]);
    let mut maxp = vec![];
    long(&mut maxp, &[0x10000]);
    be(&mut maxp, &[count]);
    be(&mut maxp, &[64; 13]);
    let mut hmtx = vec![];
    (0..count).for_each(|_| be(&mut hmtx, &[1000, 0]));
    let mut groups: Vec<_> = LETTERS
        .iter()
        .enumerate()
        .map(|(k, l)| (l.0 as u32, k as u32 + 1))
        .collect();
    groups.sort();
    let mut cmap = vec![];
    be(&mut cmap, &[0, 1, 3, 10]);
    long(&mut cmap, &[12]);
    be(&mut cmap, &[12, 0]);
    long(
        &mut cmap,
        &[16 + 12 * groups.len() as u32, 0, groups.len() as u32],
    );
    for (c, id) in groups {
        long(&mut cmap, &[c, c, id])
    }
    let mut kern = vec![];
    be(&mut kern, &[0, 1, 0, 20, 1, 1, 6, 0, 0, 1, 1, -200]);
    let mut offsets = vec![];
    long(&mut offsets, &loca);
    let tables: [(&[u8; 4], Vec<u8>); 8] = [
        (b"cmap", cmap),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"kern", kern),
        (b"loca", offsets),
        (b"maxp", maxp),
    ];
    let mut font = vec![];
    long(&mut font, &[0x10000]);
    be(&mut font, &[tables.len() as i32, 0, 0, 0]);
    let mut at = font.len() + tables.len() * 16;
    let mut body = vec![];
    for (tag, data) in tables {
        font.extend(tag);
        long(&mut font, &[0, at as u32, data.len() as u32]);
        body.extend(&data);
        at += data.len();
        while !at.is_multiple_of(4) {
            body.push(0);
            at += 1
        }
    }
    font.extend(body);
    font
}
/// Register the font as "Test Regular".
pub fn add() {
    k_sg_core::add_font("Test", "Regular", build(), 0).unwrap()
}

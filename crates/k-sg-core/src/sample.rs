use super::*;

pub const ORANGE: u32 = 0xff572e;
pub const INK: u32 = 0x1b1c21;
pub const BLUE: u32 = 0x4147eb;

impl Document {
    pub fn sample() -> Self {
        let mut d = Self::default();
        let mut frame = Item::new(
            Kind::Frame { clip: true },
            Rect::new(0., 0., 840., 580.),
            0xfffefb,
        );
        frame.name = "01  /  Symbol studies".into();
        let parent = Some(d.push(frame));
        let mut add = |name: &str, x: f64, y: f64, size: f64, kind: Kind, fill: u32| {
            let mut i = Item::new(kind, Rect::from_center_size((x, y), (size, size)), fill);
            i.name = name.into();
            i.parent = parent;
            d.push(i)
        };
        let radial = |count, inner, roundness, outer_tension, inner_tension, twist, rotation| {
            Kind::Radial(Radial {
                count,
                inner,
                roundness,
                outer_tension,
                inner_tension,
                twist,
                rotation,
                outer: 1.,
            })
        };
        add(
            "Burst",
            170.,
            164.,
            216.,
            radial(20, 0.52, 0., 0., 0., 0., 0.),
            INK,
        );
        add(
            "Bloom",
            420.,
            164.,
            218.,
            radial(8, 0.51, 0.96, 0.99, 0.15, 0., 0.),
            ORANGE,
        );
        add(
            "Spark",
            670.,
            164.,
            222.,
            radial(4, 0.29, 0.89, 1., 0.25, 0., 0.),
            BLUE,
        );
        add("Orbit", 170., 416., 200., Kind::Ellipse, BLUE);
        for j in 1..=5 {
            add(
                "Orbit",
                170.,
                416.,
                200. - j as f64 * 32.,
                Kind::Ellipse,
                if j % 2 == 1 { 0xfffefb } else { BLUE },
            );
        }
        add(
            "Pinwheel",
            420.,
            416.,
            220.,
            radial(12, 0.32, 0.63, 0.95, 0.28, 0.84, 12.),
            INK,
        );
        add(
            "Clover",
            670.,
            416.,
            246.,
            radial(4, 0.32, 1., 1., 0.06, 0., 45.),
            ORANGE,
        );
        add("Counter", 670., 416., 42., Kind::Ellipse, 0xfffefb);
        d
    }
}

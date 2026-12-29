use super::*;
pub const DIRECT: &str = "M5 3L20 13L13 14L10 21ZM13 14L18 21";
pub const PEN: &str = "M3 3L16 6L20 14L14 20L6 16ZM3 3L10 10M11 9A2 2 0 1 0 11.1 9M13 21L21 13";
pub const CURVE: &str = "M3 18C4 3 20 21 21 6M2 16H5V19H2ZM19 4H22V7H19Z";
pub const EYE: &str = "M2 12Q12 -1 22 12Q12 25 2 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12";
pub const CLOSED: &str = "M3 8Q12 20 21 8M7 12L4 16M12 14V19M17 12L20 16";
pub const RAISE: &str = "M5 12L12 5L19 12M12 5V21";
pub const LOWER: &str = "M5 12L12 19L19 12M12 19V3";
pub const DUPLICATE: &str = "M8 8H20V20H8ZM4 15H3V3H15V5";
pub const DOWN: &str = "M5 9L12 16L19 9";
pub const UP: &str = "M5 15L12 8L19 15";
pub const REMOVE: &str = "M6 6L18 18M18 6L6 18";
pub const NEXT: &str = "M9 5L16 12L9 19";
/// Two links of a chain.
pub const LINK: &str = "M9 15L15 9M10 7L13 4C15 2 18 2 20 4C22 6 22 9 20 11L17 14M14 17L11 20C9 22 6 22 4 20C2 18 2 15 4 13L7 10";
pub const STACK: &str = "M2 8L12 3L22 8L12 13ZM2 12L12 17L22 12M2 16L12 21L22 16";
pub const MASK: &str = "M3 3H16V16H3ZM21 15A6 6 0 1 1 9 15A6 6 0 1 1 21 15";
pub const PART: &str =
    "M12 2L16 6L12 10L8 6ZM18 8L22 12L18 16L14 12ZM12 14L16 18L12 22L8 18ZM6 8L10 12L6 16L2 12Z";
pub const METABALL: &str =
    "M7 4C12 4 11 9 14.5 9C18 9 22 11 22 15.5C22 24 11 23 11 17C11 13 2 15 2 9C2 6 4 4 7 4Z";
pub const POINTER: &str = "M4 3L20 13L13 14L10 21Z";
pub const FRAME: &str = "M7 2V22M17 2V22M2 7H22M2 17H22";
pub const RECT: &str = "M4 4H20V20H4Z";
pub const ELLIPSE: &str = "M12 3C24 3 24 21 12 21C0 21 0 3 12 3Z";
pub const RADIAL: &str = "M12 1L14.4 6.5L20 4L17.5 9.6L23 12L17.5 14.4L20 20L14.4 17.5L12 23L9.6 17.5L4 20L6.5 14.4L1 12L6.5 9.6L4 4L9.6 6.5Z";
pub const SUPER: &str = "M12 3C19 3 21 5 21 12S19 21 12 21S3 19 3 12S5 3 12 3Z";
pub const HAND: &str = "M6 13V6Q7.6 3.5 9.2 6V11V3.6Q11 1 12.5 3.6V11V4.5Q14.3 2 16 4.5V12V7Q17.8 4.5 19.5 7V15C19.5 23 10 24 6.4 18L2 12Q2 9 4 10Z";
pub const UNDO: &str = "M8 5L3 10L8 15M4 10H14C19 10 21 13 21 18";
pub const REDO: &str = "M16 5L21 10L16 15M20 10H10C5 10 3 13 3 18";
pub const EXPORT: &str = "M4 14V20H20V14M12 15V3M6 9L12 3L18 9";
pub const THEME: &str = "M19 16A9 9 0 0 1 8 4A9 9 0 1 0 19 16Z";
pub const GRID: &str = "M4 4H8V8H4ZM16 4H20V8H16ZM4 16H8V20H4ZM16 16H20V20H16Z";
pub const SNAP: &str = "M4 4V13C4 23 20 23 20 13V4H15V13C15 17 9 17 9 13V4ZM4 9H9M15 9H20";
pub const BUILD: &str = "M9 3A6 6 0 1 0 9.1 3M15 9A6 6 0 1 0 15.1 9M19 2V7M16.5 4.5H21.5";
pub const PIVOT: &str =
    "M12 15C3 8 2 24 12 15C22 8 22 24 12 15M5 8A8 8 0 0 1 18 6M18.5 1.5V6.5H13.5";
pub const SERIF: &str = "M2 6C6 6 8 7 8 12V21H16V12C16 7 18 6 22 6L20 3H4Z";
pub const WIDTH: &str =
    "M3 12C6 4 10 4 12 10C14 16 18 16 21 12M3 12C6 20 10 20 12 14C14 8 18 8 21 12M9 4V20M15 8V16";
pub const ALIGN_LEFT: &str = "M3 2V22M7 5H21V10H7ZM7 14H15V19H7Z";
pub const ALIGN_CENTER: &str = "M12 2V5M12 10V14M12 19V22M4 5H20V10H4ZM8 14H16V19H8Z";
pub const ALIGN_RIGHT: &str = "M21 2V22M3 5H17V10H3ZM9 14H17V19H9Z";
pub const ALIGN_TOP: &str = "M2 3H22M5 7H10V21H5ZM14 7H19V15H14Z";
pub const ALIGN_MIDDLE: &str = "M2 12H5M10 12H14M19 12H22M5 4H10V20H5ZM14 8H19V16H14Z";
pub const ALIGN_BOTTOM: &str = "M2 21H22M5 3H10V17H5ZM14 9H19V17H14Z";
pub const SPREAD_X: &str = "M3 2V22M21 2V22M9 6H15V18H9Z";
pub const SPREAD_Y: &str = "M2 3H22M2 21H22M6 9H18V15H6Z";
pub const LOGO: &str = "M2 2H8V22H2ZM9 12L16 2H23L16 12L23 22H16Z";
/// GPUI rasterizes these static glyphs once per size and DPI into its sprite atlas.
pub struct Icons;
impl gpui::AssetSource for Icons {
    fn load(&self, key: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let (data, solid) = if let Some(tool) = PRESETS.iter().find(|t| t.name() == key) {
            let Some(shape) = tool.shape() else {
                return Ok(None);
            };
            (shape.path(Rect::new(1., 1., 23., 23.)).to_svg(), true)
        } else if key.starts_with('M')
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " .,-".contains(c))
        {
            (key.to_string(), matches!(key, LOGO | POINTER))
        } else {
            return Ok(None);
        };
        let style = if solid {
            r#"fill="black""#
        } else {
            r#"fill="none" stroke="black" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round""#
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{data}" {style}/></svg>"#
        );
        Ok(Some(std::borrow::Cow::Owned(svg.into_bytes())))
    }
    fn list(&self, _: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        Ok(Vec::new())
    }
}
pub const PRESETS: [Tool; 7] = [
    Tool::Rect,
    Tool::Ellipse,
    Tool::Super,
    Tool::Star,
    Tool::Flower,
    Tool::Burst,
    Tool::Pinwheel,
];
pub fn icon(d: &'static str, color: u32, sz: f32) -> impl IntoElement {
    gpui::svg()
        .path(d)
        .size(px(sz))
        .flex_none()
        .text_color(gpui::rgb(color))
}

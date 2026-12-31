// Draws the part of the map that is seen.

use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint,
    Rect, SpreadMode, Stroke, Transform,
};

use super::world::{place, Line, BORDERS, LAKES, LAND, RIVERS, WORLD};

/// What is seen: the middle, how near (0 the whole world in 256 pixels, each step twice as large), and the size of the picture.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub lon: f64,
    pub lat: f64,
    pub zoom: f64,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// The side of the whole world in pixels.
    pub fn side(&self) -> f64 {
        256.0 * self.zoom.exp2()
    }

    /// The upper left corner on the map of the world, in pixels.
    pub fn corner(&self) -> (f64, f64) {
        let ((x, y), side) = (place(self.lon, self.lat), self.side());
        (x * side - f64::from(self.width) / 2.0, y * side - f64::from(self.height) / 2.0)
    }
}

pub struct Colours {
    pub water: Color,
    pub land: Color,
    pub river: Color,
    pub border: Color,
}

/// "#rrggbb"
pub fn colour(text: &str, usual: [u8; 3]) -> Color {
    let part = |at: usize| u8::from_str_radix(text.strip_prefix('#')?.get(at..at + 2)?, 16).ok();
    let [r, g, b] = part(0).zip(part(2)).zip(part(4)).map_or(usual, |((r, g), b)| [r, g, b]);
    Color::from_rgba8(r, g, b, 255)
}

/// These lines as one path. The world goes on at its left and right edge.
fn path(lines: &[Line], view: &View, closed: bool) -> Option<tiny_skia::Path> {
    let (side, (left, top)) = (view.side(), view.corner());
    let (right, bottom) = (left + f64::from(view.width), top + f64::from(view.height));
    let mut path = PathBuilder::new();
    for line in lines.iter().filter(|line| f64::from(line.from) <= view.zoom + 1.0) {
        for turn in [-1.0, 0.0, 1.0] {
            let edge = |at: usize, turn: f64| (line.frame[at] + turn) * side;
            if edge(0, turn) > right || edge(2, turn) < left || edge(1, 0.0) > bottom || edge(3, 0.0) < top {
                continue;
            }
            // (A lake that is smaller than a point.)
            if closed && (line.frame[2] - line.frame[0]) * side < 1.0 {
                continue;
            }
            let mut last: Option<(f64, f64)> = None;
            let end = line.points.len() - 1;
            for (index, (x, y)) in line.points.iter().enumerate() {
                let (x, y) = ((x + turn) * side - left, y * side - top);
                // (Points that nobody could tell apart.)
                let near = last.is_some_and(|(a, b)| (a - x).abs() < 0.6 && (b - y).abs() < 0.6);
                match last {
                    None => path.move_to(x as f32, y as f32),
                    Some(_) if near && index != end => continue,
                    Some(_) => path.line_to(x as f32, y as f32),
                }
                last = Some((x, y));
            }
            if closed {
                path.close();
            }
        }
    }
    path.finish()
}

fn paint(colour: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.anti_alias = true;
    paint
}

/// The simple map. None: no picture has this size.
pub fn simple(view: &View, colours: &Colours) -> Option<Pixmap> {
    let mut picture = Pixmap::new(view.width, view.height)?;
    picture.fill(colours.water);
    let fill = |picture: &mut Pixmap, layer: usize, colour: Color| {
        if let Some(path) = path(&WORLD[layer], view, true) {
            // (Islands are holes in a lake.)
            picture.fill_path(&path, &paint(colour), FillRule::EvenOdd, Transform::identity(), None);
        }
    };
    let line = |picture: &mut Pixmap, layer: usize, colour: Color, width: f32| {
        if let Some(path) = path(&WORLD[layer], view, false) {
            let stroke =
                Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            picture.stroke_path(&path, &paint(colour), &stroke, Transform::identity(), None);
        }
    };
    fill(&mut picture, LAND, colours.land);
    // (A river goes into a lake, not across it.)
    line(&mut picture, RIVERS, colours.river, 1.2);
    fill(&mut picture, LAKES, colours.water);
    line(&mut picture, BORDERS, colours.border, 1.4);
    Some(picture)
}

/// Puts a square of OpenStreetMap into the picture.
pub fn put(picture: &mut Pixmap, tile: &Pixmap, x: f64, y: f64, side: f64) {
    let scale = (side / f64::from(tile.width())) as f32;
    let quality = if (scale - 1.0).abs() < 0.001 { FilterQuality::Nearest } else { FilterQuality::Bilinear };
    let paint = PixmapPaint { quality, ..PixmapPaint::default() };
    let to = Transform::from_row(scale, 0.0, 0.0, scale, x as f32, y as f32);
    picture.draw_pixmap(0, 0, tile.as_ref(), &paint, to, None);
}

/// Puts a part of another square where the right one is still missing: `part` is x, y and side of it in that square (0 to 1), and it
/// becomes `side` large at x, y.
pub fn put_part(picture: &mut Pixmap, tile: &Pixmap, part: (f64, f64, f64), (x, y, side): (f64, f64, f64)) {
    let scale = side / (part.2 * f64::from(tile.width()));
    let whole = f64::from(tile.width()) * scale;
    let (left, top) = (x - part.0 * whole, y - part.1 * whole);
    let to = Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, left as f32, top as f32);
    let shader = Pattern::new(tile.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, to);
    let paint = Paint { shader, anti_alias: false, ..Paint::default() };
    if let Some(place) = Rect::from_xywh(x as f32, y as f32, side as f32, side as f32) {
        picture.fill_rect(place, &paint, Transform::identity(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_the_square_above() {
        // Four quarters in four colours: the lower right one fills the place, and nothing beside it.
        let mut tile = Pixmap::new(256, 256).unwrap();
        for (n, pixel) in tile.pixels_mut().iter_mut().enumerate() {
            let (right, low) = (n % 256 >= 128, n / 256 >= 128);
            *pixel = Color::from_rgba8(if right { 200 } else { 20 }, if low { 200 } else { 20 }, 0, 255)
                .premultiply()
                .to_color_u8();
        }
        let mut picture = Pixmap::new(300, 300).unwrap();
        put_part(&mut picture, &tile, (0.5, 0.5, 0.5), (20.0, 30.0, 256.0));
        let at = |x, y| picture.pixel(x, y).map(|p| (p.red(), p.green(), p.alpha())).unwrap();
        assert_eq!((at(100, 100), at(270, 280)), ((200, 200, 255), (200, 200, 255)));
        assert_eq!((at(10, 100), at(290, 100), at(100, 10)), ((0, 0, 0), (0, 0, 0), (0, 0, 0)));
    }

    fn seen(lon: f64, lat: f64, zoom: f64) -> [u8; 3] {
        let view = View { lon, lat, zoom, width: 41, height: 31 };
        let colours = Colours {
            water: Color::from_rgba8(0, 0, 200, 255),
            land: Color::from_rgba8(0, 200, 0, 255),
            river: Color::from_rgba8(0, 0, 255, 255),
            border: Color::from_rgba8(255, 0, 0, 255),
        };
        let pixel = simple(&view, &colours).unwrap().pixel(20, 15).unwrap();
        [pixel.red(), pixel.green(), pixel.blue()]
    }

    #[test]
    fn land_and_water() {
        const WATER: [u8; 3] = [0, 0, 200];
        const GROUND: [u8; 3] = [0, 200, 0];
        // The Atlantic, the Hungarian plain, the middle of Lake Balaton, and the Pacific on both sides of the edge of the map.
        assert_eq!(seen(-40.0, 40.0, 4.0), WATER);
        assert_eq!(seen(20.6, 46.9, 9.0), GROUND);
        assert_eq!(seen(17.75, 46.83, 11.0), WATER);
        assert_eq!((seen(179.9, 0.0, 3.0), seen(-179.9, 0.0, 3.0)), (WATER, WATER));
    }

    #[test]
    fn colours_as_text() {
        assert_eq!(colour("#102030", [1, 2, 3]), Color::from_rgba8(16, 32, 48, 255));
        for wrong in ["", "#12", "102030", "#zz2030", "#ő2030"] {
            assert_eq!(colour(wrong, [1, 2, 3]), Color::from_rgba8(1, 2, 3, 255), "{wrong}");
        }
    }
}

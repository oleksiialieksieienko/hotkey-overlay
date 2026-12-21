//! Text rendering on the CPU: `cosmic-text` shapes and rasterises, `tiny-skia`
//! holds the canvas. The only font is Inter, built into the binary.

use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap, fontdb,
};
use tiny_skia::Pixmap;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_FAMILY: &str = "Inter";

/// Font size and line height in logical pixels.
const FONT_SIZE: f32 = 32.0;
const LINE_HEIGHT: f32 = 40.0;
/// Outline radius in logical pixels; the outline keeps text readable on any background.
/// A stand-in made of offset copies: the vector outline and the shadow of ADR 0002
/// come with the Overlay look (ticket 21).
const OUTLINE: i32 = 2;

const TEXT_COLOR: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const OUTLINE_COLOR: Color = Color::rgba(0x00, 0x00, 0x00, 0xC0);

/// A premultiplied RGBA image, row by row, without padding.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl Image {
    /// The premultiplied `[r, g, b, a]` of one pixel.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        self.pixels[i..i + 4].try_into().expect("4 bytes")
    }
}

/// Holds the loaded font and the glyph cache between renders.
pub struct Renderer {
    fonts: FontSystem,
    glyphs: SwashCache,
}

impl Renderer {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_source(fontdb::Source::Binary(Arc::new(INTER_REGULAR)));
        Self {
            // System fonts are never scanned: Inter is the only font.
            fonts: FontSystem::new_with_locale_and_db("en-US".into(), db),
            glyphs: SwashCache::new(),
        }
    }

    /// Renders `text` at `scale` physical pixels per logical pixel. The image is
    /// as small as the text allows, and its sides are multiples of `scale`.
    pub fn render(&mut self, text: &str, scale: u32) -> Image {
        let scale = scale.max(1);
        let s = scale as f32;
        let mut buffer = Buffer::new(
            &mut self.fonts,
            Metrics::new(FONT_SIZE * s, LINE_HEIGHT * s),
        );
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        buffer.set_text(
            text,
            &Attrs::new().family(Family::Name(FONT_FAMILY)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.fonts, false);

        let (text_w, text_h) = buffer.layout_runs().fold((0.0f32, 0.0f32), |(w, h), run| {
            (w.max(run.line_w), h.max(run.line_top + run.line_height))
        });

        let pad = OUTLINE * scale as i32 + 1;
        let width = round_up(text_w.ceil() as u32 + 2 * pad as u32, scale);
        let height = round_up(text_h.ceil() as u32 + 2 * pad as u32, scale);
        let mut pixmap = Pixmap::new(width, height).expect("text image is never empty");

        let outline = OUTLINE * scale as i32;
        let mut offsets = Vec::new();
        for dy in -outline..=outline {
            for dx in -outline..=outline {
                if (dx, dy) != (0, 0) && dx * dx + dy * dy <= outline * outline {
                    offsets.push((dx, dy));
                }
            }
        }
        for (dx, dy) in offsets {
            self.draw(&mut buffer, &mut pixmap, OUTLINE_COLOR, pad + dx, pad + dy);
        }
        self.draw(&mut buffer, &mut pixmap, TEXT_COLOR, pad, pad);

        Image {
            width,
            height,
            pixels: pixmap.take(),
        }
    }

    /// Draws the shaped text in one colour at an offset, blending source-over.
    fn draw(&mut self, buffer: &mut Buffer, pixmap: &mut Pixmap, color: Color, ox: i32, oy: i32) {
        let (pw, ph) = (pixmap.width() as i32, pixmap.height() as i32);
        let data = pixmap.data_mut();
        buffer.draw(&mut self.fonts, &mut self.glyphs, color, |x, y, w, h, c| {
            let a = c.a() as u32;
            if a == 0 {
                return;
            }
            let src = [
                c.r() as u32 * a / 255,
                c.g() as u32 * a / 255,
                c.b() as u32 * a / 255,
                a,
            ];
            for py in (y + oy).max(0)..(y + oy + h as i32).min(ph) {
                for px in (x + ox).max(0)..(x + ox + w as i32).min(pw) {
                    let i = ((py * pw + px) * 4) as usize;
                    for (k, s) in src.iter().enumerate() {
                        let d = data[i + k] as u32;
                        data[i + k] = (s + d * (255 - a) / 255) as u8;
                    }
                }
            }
        });
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

fn round_up(value: u32, multiple: u32) -> u32 {
    value.div_ceil(multiple) * multiple
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_drawn_on_a_transparent_background() {
        let image = Renderer::new().render("Hotkey Overlay", 1);
        assert_eq!(
            image.pixels.len(),
            (image.width * image.height * 4) as usize
        );
        assert_eq!(image.pixel(0, 0)[3], 0, "corner is transparent");
        let opaque = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .count();
        assert!(opaque > 100, "text has opaque pixels, found {opaque}");
        let white = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == [255, 255, 255, 255])
            .count();
        assert!(white > 50, "text fill is white, found {white}");
    }

    #[test]
    fn pixels_are_premultiplied() {
        let image = Renderer::new().render("Hotkey Overlay", 1);
        for p in image.pixels.as_chunks::<4>().0.iter() {
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "{p:?}");
        }
    }

    #[test]
    fn longer_text_gives_wider_image() {
        let mut renderer = Renderer::new();
        let short = renderer.render("Ab", 1);
        let long = renderer.render("Abcdefghijkl", 1);
        assert!(long.width > short.width);
        assert_eq!(long.height, short.height);
    }

    #[test]
    fn two_lines_are_taller_than_one() {
        let mut renderer = Renderer::new();
        let one = renderer.render("Line", 1);
        let two = renderer.render("Line\nLine", 1);
        assert!(two.height > one.height);
    }

    #[test]
    fn scale_multiplies_size() {
        let mut renderer = Renderer::new();
        let x1 = renderer.render("Hotkey Overlay", 1);
        let x2 = renderer.render("Hotkey Overlay", 2);
        assert_eq!(x2.width % 2, 0);
        assert_eq!(x2.height % 2, 0);
        assert!(x2.width > x1.width * 3 / 2);
    }
}

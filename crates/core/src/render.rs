//! Text rendering on the CPU: `cosmic-text` shapes and rasterises, `tiny-skia`
//! holds the canvas. The only font is Inter, built into the binary.
//!
//! Every line gets an outline and, under it, a soft shadow of the same colour,
//! both as thick as a fixed share of its font size, so the text reads on any
//! background.

use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap, fontdb,
};
use tiny_skia::Pixmap;

use crate::Scale;
use crate::layout::{
    Layout, Measure, OUTLINE, Palette, Rgb, SHADOW_BLUR, SHADOW_OFFSET, line_height, reach,
};

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_FAMILY: &str = "Inter";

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

/// A coverage mask, one byte per pixel, placed at `(x, y)` in the image.
struct Mask {
    x: i32,
    y: i32,
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

impl Mask {
    fn new(x: i32, y: i32, width: usize, height: usize) -> Self {
        Self {
            x,
            y,
            width,
            height,
            alpha: vec![0; width * height],
        }
    }

    /// Each pixel becomes the largest within `radius` of it across and down:
    /// a square, which at one or two pixels looks like a round pen.
    fn dilate(&self, radius: usize) -> Mask {
        let mut out = Mask::new(self.x, self.y, self.width, self.height);
        out.alpha = max_filter(&self.alpha, self.width, self.height, radius, 1, self.width);
        out.alpha = max_filter(&out.alpha, self.height, self.width, radius, self.width, 1);
        out
    }

    /// Moved by `(dx, dy)` and blurred by two box passes of `radius` each way.
    fn shadow(&self, dx: i32, dy: i32, radius: usize) -> Mask {
        let mut out = Mask {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width,
            height: self.height,
            alpha: self.alpha.clone(),
        };
        for _ in 0..2 {
            out.alpha = box_blur(&out.alpha, out.width, out.height, radius, 1, out.width);
            out.alpha = box_blur(&out.alpha, out.height, out.width, radius, out.width, 1);
        }
        out
    }

    /// Lays this mask into `target` (image-sized), keeping the larger value.
    fn max_into(&self, target: &mut [u8], width: usize, height: usize) {
        for y in 0..self.height {
            let ty = self.y + y as i32;
            if ty < 0 || ty >= height as i32 {
                continue;
            }
            for x in 0..self.width {
                let tx = self.x + x as i32;
                if tx < 0 || tx >= width as i32 {
                    continue;
                }
                let t = &mut target[ty as usize * width + tx as usize];
                *t = (*t).max(self.alpha[y * self.width + x]);
            }
        }
    }
}

/// The largest value within `radius` along lines of `length` pixels, `step`
/// apart within a line and `stride` apart between `lines` lines.
fn max_filter(
    src: &[u8],
    length: usize,
    lines: usize,
    radius: usize,
    step: usize,
    stride: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    for line in 0..lines {
        let at = |i: usize| line * stride + i * step;
        for i in 0..length {
            let a = src[at(i)];
            if a == 0 {
                continue;
            }
            for j in i.saturating_sub(radius)..(i + radius + 1).min(length) {
                let o = &mut out[at(j)];
                *o = (*o).max(a);
            }
        }
    }
    out
}

/// A box blur along lines of `length` pixels, `step` apart within a line and
/// `stride` apart between `lines` lines; edges count as transparent.
fn box_blur(
    src: &[u8],
    length: usize,
    lines: usize,
    radius: usize,
    step: usize,
    stride: usize,
) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    let window = (2 * radius + 1) as u32;
    for line in 0..lines {
        let at = |i: usize| line * stride + i * step;
        let mut sum: u32 = (0..radius.min(length)).map(|i| src[at(i)] as u32).sum();
        for i in 0..length {
            if i + radius < length {
                sum += src[at(i + radius)] as u32;
            }
            if i > radius {
                sum -= src[at(i - radius - 1)] as u32;
            }
            out[at(i)] = (sum / window) as u8;
        }
    }
    out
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

    /// One line of `text`, shaped at `size` pixels.
    fn shape(&mut self, text: &str, size: f32) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line_height(size)));
        buffer.set_wrap(Wrap::None);
        buffer.set_size(None, None);
        buffer.set_text(
            text,
            &Attrs::new().family(Family::Name(FONT_FAMILY)),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    /// Draws `layout` at `scale`, in the colours of `palette`. The image covers
    /// `layout.rect`.
    pub fn render(&mut self, layout: &Layout, palette: Palette, scale: Scale) -> Image {
        let s = scale.factor();
        let width = scale.physical_length(layout.rect.width.max(1));
        let height = scale.physical_length(layout.rect.height.max(1));
        let (w, h) = (width as usize, height as usize);
        let mut fill = Pixmap::new(width, height).expect("rect is never empty");
        let mut outline = vec![0u8; w * h];
        let mut shadow = vec![0u8; w * h];

        for run in &layout.runs {
            let size = run.size * s;
            let pad = (reach(run.size) * s).ceil() as i32;
            let mut coverage = Mask::new(
                ((run.x - layout.rect.x as f32) * s).round() as i32 - pad,
                ((run.y - layout.rect.y as f32) * s).round() as i32 - pad,
                (run.width * s).ceil() as usize + 2 * pad as usize,
                (line_height(run.size) * s).ceil() as usize + 2 * pad as usize,
            );
            let mut buffer = self.shape(&run.text, size);
            let (mw, mh) = (coverage.width as i32, coverage.height as i32);
            buffer.draw(
                &mut self.fonts,
                &mut self.glyphs,
                Color::rgb(255, 255, 255),
                |x, y, gw, gh, c| {
                    for py in (y + pad).max(0)..(y + pad + gh as i32).min(mh) {
                        for px in (x + pad).max(0)..(x + pad + gw as i32).min(mw) {
                            let a = &mut coverage.alpha[(py * mw + px) as usize];
                            *a = (*a).max(c.a());
                        }
                    }
                },
            );
            let edge = coverage.dilate((OUTLINE * size).round().max(1.0) as usize);
            edge.shadow(
                (SHADOW_OFFSET.0 * size).round() as i32,
                (SHADOW_OFFSET.1 * size).round() as i32,
                (SHADOW_BLUR * size).round().max(1.0) as usize,
            )
            .max_into(&mut shadow, w, h);
            edge.max_into(&mut outline, w, h);

            let Rgb(color) = palette.color(run.role);
            blend(&coverage, color, fill.data_mut(), w, h);
        }
        // Shadow, then outline, then the text: source-over, premultiplied.
        let Rgb(oc) = palette.outline;
        let mut pixels = fill.take();
        for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (o, sh) = (outline[i] as u32, shadow[i] as u32);
            if o == 0 && sh == 0 {
                continue;
            }
            let under = o + sh * (255 - o) / 255;
            let rest = 255 - px[3] as u32;
            for k in 0..3 {
                px[k] = (px[k] as u32 + oc[k] as u32 * under / 255 * rest / 255) as u8;
            }
            px[3] = (px[3] as u32 + under * rest / 255) as u8;
        }
        Image {
            width,
            height,
            pixels,
        }
    }
}

/// Paints `color` through `mask` onto premultiplied RGBA `data`, source-over.
fn blend(mask: &Mask, color: [u8; 3], data: &mut [u8], width: usize, height: usize) {
    for y in 0..mask.height {
        let ty = mask.y + y as i32;
        if ty < 0 || ty >= height as i32 {
            continue;
        }
        for x in 0..mask.width {
            let tx = mask.x + x as i32;
            let a = mask.alpha[y * mask.width + x] as u32;
            if a == 0 || tx < 0 || tx >= width as i32 {
                continue;
            }
            let i = (ty as usize * width + tx as usize) * 4;
            let src = [
                color[0] as u32 * a / 255,
                color[1] as u32 * a / 255,
                color[2] as u32 * a / 255,
                a,
            ];
            for (k, s) in src.iter().enumerate() {
                let d = data[i + k] as u32;
                data[i + k] = (s + d * (255 - a) / 255) as u8;
            }
        }
    }
}

impl Measure for Renderer {
    fn width(&mut self, text: &str, size: f32) -> f32 {
        self.shape(text, size)
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rect;
    use crate::layout::{Layout, Palette, Rgb, Role, Run, line_height, reach};

    /// Two lines, one ordinary and one Highlight, in a rectangle that holds them.
    fn two_lines(renderer: &mut Renderer) -> Layout {
        let size = 34.0;
        let mut runs = Vec::new();
        let mut y = reach(size);
        for (text, role) in [
            ("Hotkey Overlay", Role::Normal),
            ("Highlight", Role::Highlight),
        ] {
            let width = renderer.width(text, size);
            runs.push(Run {
                text: text.into(),
                x: 100.0 + reach(size),
                y: 50.0 + y,
                size,
                width,
                role,
            });
            y += line_height(size);
        }
        let width = runs.iter().map(|r| r.width).fold(0.0, f32::max) + 2.0 * reach(size);
        Layout {
            runs,
            rect: Rect {
                x: 100,
                y: 50,
                width: width.ceil() as u32,
                height: (y + reach(size)).ceil() as u32,
            },
        }
    }

    fn count(image: &Image, pixel: [u8; 4]) -> usize {
        image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == pixel)
            .count()
    }

    #[test]
    fn the_buffer_is_the_rect_times_the_scale() {
        let mut renderer = Renderer::new();
        let layout = two_lines(&mut renderer);
        for scale in [1, 2] {
            let image = renderer.render(&layout, Palette::default(), Scale::whole(scale));
            assert_eq!(image.width, layout.rect.width * scale);
            assert_eq!(image.height, layout.rect.height * scale);
            assert_eq!(
                image.pixels.len(),
                (image.width * image.height * 4) as usize
            );
        }
    }

    #[test]
    fn each_line_has_its_colour_with_an_outline_on_a_transparent_background() {
        let mut renderer = Renderer::new();
        let layout = two_lines(&mut renderer);
        let image = renderer.render(&layout, Palette::default(), Scale::whole(1));
        assert_eq!(image.pixel(0, 0)[3], 0, "corner is transparent");
        assert!(count(&image, [255, 255, 255, 255]) > 50, "white text");
        assert!(
            count(&image, [0xff, 0xd2, 0x3f, 255]) > 50,
            "yellow Highlight"
        );
        assert!(count(&image, [0, 0, 0, 255]) > 100, "black outline");
        let shadow = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 0 && p[3] < 200 && p[..3] == [0, 0, 0])
            .count();
        assert!(
            shadow > 100,
            "a soft shadow of the outline colour, found {shadow}"
        );
    }

    #[test]
    fn the_palette_sets_the_colours() {
        let mut renderer = Renderer::new();
        let layout = two_lines(&mut renderer);
        let palette = Palette {
            normal: Rgb([0x20, 0x40, 0x60]),
            highlight: Rgb([0xff, 0x00, 0x00]),
            outline: Rgb([0xff, 0xff, 0xff]),
        };
        let image = renderer.render(&layout, palette, Scale::whole(1));
        assert!(count(&image, [0x20, 0x40, 0x60, 255]) > 50);
        assert!(count(&image, [0xff, 0x00, 0x00, 255]) > 50);
        assert!(count(&image, [255, 255, 255, 255]) > 100, "white outline");
        assert_eq!(count(&image, [0xff, 0xd2, 0x3f, 255]), 0);
    }

    #[test]
    fn pixels_are_premultiplied() {
        let mut renderer = Renderer::new();
        let layout = two_lines(&mut renderer);
        let image = renderer.render(&layout, Palette::default(), Scale::whole(2));
        for p in image.pixels.as_chunks::<4>().0.iter() {
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "{p:?}");
        }
    }

    #[test]
    fn the_measured_width_grows_with_the_text_and_the_size() {
        let mut renderer = Renderer::new();
        let short = renderer.width("Ab", 17.0);
        let long = renderer.width("Abcdefghijkl", 17.0);
        assert!(long > short * 3.0);
        let double = renderer.width("Abcdefghijkl", 34.0);
        assert!((double - 2.0 * long).abs() < 2.0, "{double} vs {long}");
    }
}

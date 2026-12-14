use bootloader_api::info::{FrameBufferInfo, PixelFormat};
use core::{
    fmt::{self, Write},
    ops::Range,
};
use font8x8::legacy::BASIC_LEGACY;
use snafu::Snafu;

pub(crate) const COLUMNS: usize = 80;
const ROWS: usize = 25;
const GLYPH_SIZE: usize = 8;
pub(crate) const CYAN: [u8; 3] = [0x7d, 0xc6, 0xeb];
pub(crate) const GREEN: [u8; 3] = [0x55, 0xff, 0x55];
pub(crate) const RED: [u8; 3] = [0xff, 0x55, 0x55];

/// Why the supplied framebuffer cannot hold the text grid.
#[derive(Debug, Snafu, PartialEq, Eq)]
pub enum ScreenError {
    #[snafu(display("Framebuffer too small ({width}x{height})"))]
    TooSmall { width: usize, height: usize },
    #[snafu(display("Unsupported framebuffer format ({format:?}, {bytes} bytes per pixel)"))]
    Unsupported { format: PixelFormat, bytes: usize },
    #[snafu(display("Framebuffer stride or length is invalid"))]
    InvalidLayout,
}

/// An 80 by 25 text grid over a borrowed framebuffer.
pub struct Screen<'a> {
    buffer: &'a mut [u8],
    pub(crate) info: FrameBufferInfo,
    scale_x: usize,
    scale_y: usize,
    x_pixels: usize,
    row: usize,
    color: [u8; 3],
    // before the first clear the bootloader may have written anywhere
    painted: Option<[Range<usize>; ROWS]>,
}

impl<'a> Screen<'a> {
    /// Checks that the complete text grid fits the reported pixel layout.
    pub fn new(info: FrameBufferInfo, buffer: &'a mut [u8]) -> Result<Self, ScreenError> {
        let scale_x = info.width / (COLUMNS * GLYPH_SIZE);
        let scale_y = (info.height / (ROWS * GLYPH_SIZE)).min(scale_x * 2);
        if scale_x == 0 || scale_y == 0 {
            return Err(ScreenError::TooSmall {
                width: info.width,
                height: info.height,
            });
        }
        if !matches!(info.pixel_format, PixelFormat::Rgb | PixelFormat::Bgr)
            || !(3..=4).contains(&info.bytes_per_pixel)
        {
            return Err(ScreenError::Unsupported {
                format: info.pixel_format,
                bytes: info.bytes_per_pixel,
            });
        }
        let required = info
            .stride
            .checked_mul(info.height)
            .and_then(|pixels| pixels.checked_mul(info.bytes_per_pixel))
            .ok_or(ScreenError::InvalidLayout)?;
        if info.stride < info.width || required > info.byte_len || required > buffer.len() {
            return Err(ScreenError::InvalidLayout);
        }
        Ok(Self {
            buffer: &mut buffer[..required],
            info,
            scale_x,
            scale_y,
            x_pixels: 0,
            row: 0,
            color: GREEN,
            painted: None,
        })
    }

    pub(crate) fn clear(&mut self) {
        let Some(rows) = self.painted.as_mut() else {
            clear_bytes(self.buffer);
            self.painted = Some(core::array::from_fn(|_| 0..0));
            return;
        };

        let height = GLYPH_SIZE * self.scale_y;
        let top = (self.info.height - ROWS * height) / 2;
        let stride_bytes = self.info.stride * self.info.bytes_per_pixel;
        for (row, span) in rows.iter_mut().enumerate() {
            if Range::is_empty(span) {
                continue;
            }
            let start = span.start * self.info.bytes_per_pixel;
            let end = span.end * self.info.bytes_per_pixel;
            let y = top + row * height;
            for dy in 0..height {
                let offset = (y + dy) * stride_bytes;
                clear_bytes(&mut self.buffer[offset + start..offset + end]);
            }
            *span = 0..0;
        }
    }

    pub(crate) fn set_color(&mut self, rgb: [u8; 3]) {
        self.color = rgb;
        if self.info.pixel_format == PixelFormat::Bgr {
            self.color.reverse();
        }
    }

    pub(crate) fn center(&mut self, row: usize, text: &str) {
        let width = text.len().min(COLUMNS) * GLYPH_SIZE * self.scale_x;
        self.x_pixels = (self.info.width - width) / 2;
        self.row = row;
        self.write_str(text).expect("glyph writes are infallible");
    }

    pub(crate) fn print(&mut self, column: usize, row: usize, text: fmt::Arguments<'_>) {
        self.position(column, row);
        self.write_fmt(text)
            .expect("screen writes clip at the end of the line");
    }

    fn position(&mut self, column: usize, row: usize) {
        let width = GLYPH_SIZE * self.scale_x;
        self.x_pixels = (self.info.width - COLUMNS * width) / 2 + column.min(COLUMNS) * width;
        self.row = row;
    }

    pub(crate) fn cursor(&mut self, column: usize, row: usize, byte: Option<u8>) {
        if column >= COLUMNS || row >= ROWS {
            return;
        }
        self.position(column, row);
        match byte {
            Some(ch) => self.draw_glyph(&BASIC_LEGACY[usize::from(ch)].map(|bits| !bits)),
            None => self.draw_glyph(&BASIC_LEGACY[usize::from(b'_')]),
        }
    }

    // spans use pixels because centered text can start half a cell off the grid
    fn mark_glyph(&mut self, width: usize, has_ink: bool) -> bool {
        let Some(rows) = &mut self.painted else {
            return true;
        };
        let span = &mut rows[self.row];
        let end = self.x_pixels + width;
        let overlaps = span.start < end && self.x_pixels < span.end;
        if has_ink {
            span.start = if Range::is_empty(span) {
                self.x_pixels
            } else {
                span.start.min(self.x_pixels)
            };
            span.end = span.end.max(end);
        }
        overlaps
    }

    fn draw_glyph(&mut self, glyph: &[u8; GLYPH_SIZE]) {
        let width = GLYPH_SIZE * self.scale_x;
        let height = GLYPH_SIZE * self.scale_y;
        let y = (self.info.height - ROWS * height) / 2 + self.row * height;
        let bpp = self.info.bytes_per_pixel;
        let needs_erase = self.mark_glyph(width, *glyph != [0; GLYPH_SIZE]);

        for dy in 0..height {
            let bits = glyph[dy / self.scale_y];
            if !needs_erase && bits == 0 {
                continue;
            }
            let start = ((y + dy) * self.info.stride + self.x_pixels) * bpp;
            let line = &mut self.buffer[start..start + width * bpp];
            for (dx, pixel) in line.chunks_exact_mut(bpp).enumerate() {
                let lit = bits & (1 << (dx / self.scale_x)) != 0;
                if !needs_erase && !lit {
                    continue;
                }
                let rgb = if lit { self.color } else { [0; 3] };
                for (byte, value) in pixel.iter_mut().zip(rgb) {
                    // SAFETY: each byte belongs to the exclusive framebuffer slice.
                    unsafe { core::ptr::write_volatile(byte, value) };
                }
            }
        }
    }
}

fn clear_bytes(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: the bootloader grants exclusive access to this mapped framebuffer
        unsafe { core::ptr::write_volatile(byte, 0) };
    }
}

impl Write for Screen<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let width = GLYPH_SIZE * self.scale_x;
        let right = (self.info.width - COLUMNS * width) / 2 + COLUMNS * width;
        for byte in text.bytes() {
            if self.x_pixels + width > right || self.row >= ROWS {
                break;
            }
            if let Some(glyph) = BASIC_LEGACY.get(usize::from(byte)) {
                self.draw_glyph(glyph);
                self.x_pixels += width;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

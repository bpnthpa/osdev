/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/

use crate::serial_println;
use bootloader_api::info::FrameBuffer;
use conquer_once::spin::OnceCell;
use core::fmt::Write;
use noto_sans_mono_bitmap::{FontWeight, RasterHeight, get_raster, get_raster_width};
use spin::Mutex;

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::frame_buffer::_print(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}
/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/
/*
--------------------
* Writer
--------------------
*/
pub enum ColorCode {
    Black,
    White,
    Custom(Color),
}

impl From<ColorCode> for Color {
    fn from(code: ColorCode) -> Self {
        match code {
            ColorCode::Black => Color { r: 0, g: 0, b: 0 },
            ColorCode::White => Color {
                r: 255,
                g: 255,
                b: 255,
            },
            ColorCode::Custom(color) => color,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub fn as_pixel_bytes(&self) -> [u8; 4] {
        [self.r, self.g, self.b, 0]
    }
}

pub struct Colors {
    pub bg_color: Color,
    pub fg_color: Color,
}

struct Cursor {
    x: usize,
    y: usize,
}

pub struct Writer {
    frame_buffer: &'static mut [u8],
    frame_buffer_len: usize,

    bytes_per_pixel: usize,

    frame_stride_pixels: usize,
    // frame_width: usize,
    // frame_height: usize,
    font_weight: FontWeight,
    raster_height: RasterHeight,

    character_width: usize,
    character_height: usize,

    rows: usize,
    row_stride_pixels: usize,
    columns: usize,
    cursor: Cursor,

    bg_color: Color,
    fg_color: Color,
    tab_size: usize,
}

impl Writer {
    pub fn new(frame_buffer: FrameBuffer) -> Self {
        let frame_buffer_info = frame_buffer.info();

        serial_println!("Frame buffer info: {:?}", frame_buffer_info);

        let frame_buffer = frame_buffer.into_buffer();
        let frame_buffer_len = frame_buffer_info.byte_len;

        let bytes_per_pixel = frame_buffer_info.bytes_per_pixel;

        let frame_stride_pixels = frame_buffer_info.stride;
        let frame_width = frame_buffer_info.width;
        let frame_height = frame_buffer_info.height;

        let font_weight = FontWeight::Regular;
        let raster_height = RasterHeight::Size16;

        let character_height = raster_height.val();
        let character_width = get_raster_width(font_weight, raster_height);

        let rows = frame_height / character_height;
        let row_stride_pixels = frame_stride_pixels * character_height;
        let columns = frame_width / character_width;

        let bg_color = DEFAULT_BG_COLOR_CODE.into();
        let fg_color = DEFAULT_FG_COLOR_CODE.into();
        let tab_size = DEFAULT_TAB_SIZE;

        let cursor = Cursor { x: 0, y: rows };

        Self {
            frame_buffer,
            frame_buffer_len,
            frame_stride_pixels,
            // frame_width,
            // frame_height,
            font_weight,
            raster_height,
            character_height,
            character_width,
            rows,
            row_stride_pixels,
            columns,
            tab_size,
            bytes_per_pixel,
            bg_color,
            fg_color,
            cursor,
        }
    }

    pub fn clear_screen(&mut self) {
        let pixel_bytes = self.bg_color.as_pixel_bytes();
        for chunk in self.frame_buffer.chunks_exact_mut(self.bytes_per_pixel) {
            chunk.copy_from_slice(&pixel_bytes[..self.bytes_per_pixel]);
        }
        self.cursor.x = self.columns;
        self.cursor.y = self.rows;
    }

    pub fn scroll_up(&mut self) {
        // Move the framebuffer content up by one raster height
        self.frame_buffer
            .copy_within(1 * self.row_stride_pixels * self.bytes_per_pixel.., 0);

        // Clear the last raster height of the framebuffer
        let pixel_bytes = self.bg_color.as_pixel_bytes();
        for chunk in self.frame_buffer
            [self.frame_buffer_len - 1 * self.row_stride_pixels * self.bytes_per_pixel..]
            .chunks_exact_mut(self.bytes_per_pixel)
        {
            chunk.copy_from_slice(&pixel_bytes[..self.bytes_per_pixel]);
        }
    }

    pub fn carriage_return(&mut self) {
        self.cursor.x = 0;
    }

    pub fn newline(&mut self) {
        self.carriage_return();
        if self.cursor.y >= self.rows - 1 {
            self.scroll_up();
            self.cursor.y = self.rows - 1;
        } else {
            self.cursor.y += 1;
        }
    }

    pub fn set_colors(&mut self, colors: Colors) {
        self.bg_color = colors.bg_color;
        self.fg_color = colors.fg_color;
    }

    fn get_pixel_color_from_intensity(&self, intensity: u8) -> Color {
        let fg = &self.fg_color;
        let bg = &self.bg_color;

        let r = (fg.r as u16 * intensity as u16 + bg.r as u16 * (255 - intensity) as u16) / 255;
        let g = (fg.g as u16 * intensity as u16 + bg.g as u16 * (255 - intensity) as u16) / 255;
        let b = (fg.b as u16 * intensity as u16 + bg.b as u16 * (255 - intensity) as u16) / 255;

        Color {
            r: r as u8,
            g: g as u8,
            b: b as u8,
        }
    }

    pub fn draw_raster(&mut self, raster: &[&[u8]]) {
        let pixel_base_index = (self.cursor.y * self.row_stride_pixels * self.bytes_per_pixel)
            + self.cursor.x * self.character_width * self.bytes_per_pixel;

        for (row, columns) in raster.iter().enumerate() {
            let pixel_row_index =
                pixel_base_index + row * self.frame_stride_pixels * self.bytes_per_pixel;

            for (column, intensity) in columns.iter().enumerate() {
                let pixel_bytes = self
                    .get_pixel_color_from_intensity(*intensity)
                    .as_pixel_bytes();

                let frame_buffer_index = pixel_row_index + column * self.bytes_per_pixel;

                //   serial_println!(
                //       "Drawing pixel at ({}, {}) pixel_index({},{}) with intensity {} and color {:?}",
                //       self.cursor.x + column,
                //       self.cursor.y + row,
                //       frame_buffer_index,
                //       frame_buffer_index + self.bytes_per_pixel,
                //       intensity,
                //       pixel_bytes
                //   );

                self.frame_buffer[frame_buffer_index..frame_buffer_index + self.bytes_per_pixel]
                    .copy_from_slice(&pixel_bytes[..self.bytes_per_pixel]);
            }
        }
    }

    pub fn draw_solid_block(&mut self, color: Color) {
        let pixel_base_index = (self.cursor.y * self.row_stride_pixels * self.bytes_per_pixel)
            + self.cursor.x * self.character_width * self.bytes_per_pixel;
        let pixel_bytes = color.as_pixel_bytes();
        for row in 0..self.character_height {
            let pixel_row_index =
                pixel_base_index + row * self.frame_stride_pixels * self.bytes_per_pixel;
            for column in 0..self.character_width {
                let frame_buffer_index = pixel_row_index + column * self.bytes_per_pixel;
                self.frame_buffer[frame_buffer_index..frame_buffer_index + self.bytes_per_pixel]
                    .copy_from_slice(&pixel_bytes[..self.bytes_per_pixel]);
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor.x >= 1 {
            self.cursor.x -= 1;
            self.draw_solid_block(self.bg_color);
        }
    }

    pub fn set_tab_size(&mut self, tab_size: usize) {
        self.tab_size = tab_size;
    }
}

impl Write for Writer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for c in s.chars() {
            match c {
                '\n' => self.newline(),
                '\r' => self.carriage_return(),
                '\t' => {
                    let next_tab_stop = (self.cursor.x / self.tab_size + 1) * self.tab_size;
                    if next_tab_stop >= self.columns {
                        self.newline();
                    } else {
                        self.cursor.x = next_tab_stop;
                    }
                }
                '\x08' => self.backspace(),
                c => {
                    if self.cursor.x >= self.columns || self.cursor.y >= self.rows {
                        self.newline();
                    }

                    match get_raster(c, self.font_weight, self.raster_height) {
                        Some(rasterized_char) => {
                            // Render the character raster here
                            self.draw_raster(rasterized_char.raster());
                        }
                        None => {
                            // Render solid block for unsupported characters
                            self.draw_solid_block(self.fg_color);
                        }
                    }

                    self.cursor.x += 1;
                }
            }
        }
        Ok(())
    }
}

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/

pub static WRITER: OnceCell<Mutex<Writer>> = OnceCell::uninit();

const DEFAULT_BG_COLOR_CODE: ColorCode = ColorCode::Black;
const DEFAULT_FG_COLOR_CODE: ColorCode = ColorCode::White;
const DEFAULT_TAB_SIZE: usize = 4;

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
#[doc(hidden)]
pub fn _print(args: core::fmt::Arguments) {
    use core::fmt::Write;
    x86_64::instructions::interrupts::without_interrupts(|| {
        WRITER.get().unwrap().lock().write_fmt(args).unwrap();
    });
}

/*
--------------------
* Initializer
--------------------
*/

pub fn init(frame_buffer: FrameBuffer) {
    WRITER
        .try_init_once(|| Mutex::new(Writer::new(frame_buffer)))
        .expect("Failed to initialize WRITER");
}

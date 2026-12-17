#![no_std]
#![forbid(unsafe_code)]

//! Asynchronous, allocation-free driver for the GC9A01 240x240 round TFT.
//!
//! The driver uses RGB565 pixels, `embedded-hal-async` SPI and `embedded-hal`
//! output pins. It is hardware- and executor-agnostic: it can be used on any
//! embedded platform implementing the required HAL traits, including projects
//! built with Hasard or upstream Embassy.
//!
//! # Quick start
//!
//! ```ignore
//! use embedded_hal::digital::OutputPin;
//! use embedded_hal_async::spi::SpiDevice;
//! use hasard_gc9a01::{Color, Gc9a01};
//!
//! async fn draw<SPI, DC, RST>(
//!     mut display: Gc9a01<SPI, DC, RST>,
//! ) -> Result<(), hasard_gc9a01::Error<SPI::Error>>
//! where
//!     SPI: SpiDevice<u8>,
//!     DC: OutputPin<Error core::convert::Infallible>,
//!     RST: OutputPin<Error core::convert::Infallible>,
//! {
//!     display.init().await?;
//!     display.fill_screen(Color::BLACK).await?;
//!     display.draw_str(12, 12, b"HASARD", Color::WHITE, Color::BLACK).await?;
//!     Ok(())
//! }
//! ```
//!
//! # Notes
//!
//! * The display is 240x240 pixels. SPI must be configured for mode 0, MSB
//!   first. MISO is not used by the controller.
//! * The backlight (`BLK`) pin is **not** managed by this driver. Drive it high
//!   yourself (or wire it to 3V3), otherwise the screen stays black.
//! * `delay_ms` needs a running time driver / executor, otherwise `init()` never
//!   completes.

#[cfg(all(feature = "time-hasard", feature = "time-upstream"))]
compile_error!("select exactly one time backend: `time-hasard` or `time-upstream`");
#[cfg(not(any(feature = "time-hasard", feature = "time-upstream")))]
compile_error!("enable one time backend: `time-hasard` or `time-upstream`");

use core::convert::Infallible;

use embedded_hal::digital::OutputPin;
use embedded_hal_async::spi::SpiDevice;

pub const SCREEN_W: u16 = 240;
pub const SCREEN_H: u16 = 240;
pub const FRAME_PIXELS: usize = SCREEN_W as usize * SCREEN_H as usize;
pub const FRAME_BYTES: usize = FRAME_PIXELS * 2;

const CMD_SWRESET: u8 = 0x01;
const CMD_SLPOUT: u8 = 0x11;
const CMD_NORON: u8 = 0x13;
const CMD_INVOFF: u8 = 0x20;
const CMD_INVON: u8 = 0x21;
const CMD_DISPON: u8 = 0x29;
const CMD_CASET: u8 = 0x2A;
const CMD_RASET: u8 = 0x2B;
const CMD_RAMWR: u8 = 0x2C;
const CMD_TEON: u8 = 0x35;
const CMD_MADCTL: u8 = 0x36;
const CMD_COLMOD: u8 = 0x3A;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color(pub u16);

impl Color {
    pub const BLACK: Self = Self(0x0000);
    pub const WHITE: Self = Self(0xFFFF);
    pub const RED: Self = Self(0xF800);
    pub const GREEN: Self = Self(0x07E0);
    pub const BLUE: Self = Self(0x001F);
    pub const YELLOW: Self = Self(0xFFE0);
    pub const CYAN: Self = Self(0x07FF);
    pub const MAGENTA: Self = Self(0xF81F);
    pub const ORANGE: Self = Self(0xFD20);
    pub const PURPLE: Self = Self(0x801F);
    pub const GRAY: Self = Self(0x8410);

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self((((r as u16) & 0xF8) << 8) | (((g as u16) & 0xFC) << 3) | ((b as u16) >> 3))
    }

    pub const fn raw(self) -> u16 {
        self.0
    }

    pub const fn to_be_bytes(self) -> [u8; 2] {
        self.0.to_be_bytes()
    }
}

/// Errors returned by the display driver.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<SpiE> {
    Spi(SpiE),
}

impl<SpiE> From<SpiE> for Error<SpiE> {
    fn from(value: SpiE) -> Self {
        Self::Spi(value)
    }
}

/// Dummy output pin for displays whose RESET pin is tied high.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPin;

impl embedded_hal::digital::ErrorType for NoPin {
    type Error = Infallible;
}
impl OutputPin for NoPin {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Consumes the result of an output-pin operation whose error is uninhabited.
#[inline]
fn infallible(result: Result<(), Infallible>) {
    if let Err(never) = result {
        match never {}
    }
}

/// Display orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
    PortraitInverted,
    LandscapeInverted,
}

impl Orientation {
    const fn madctl(self) -> u8 {
        match self {
            Self::Portrait => 0x48,
            Self::Landscape => 0x28,
            Self::PortraitInverted => 0x88,
            Self::LandscapeInverted => 0xE8,
        }
    }
}

/// Async GC9A01 driver. `SPI` is an `SpiDevice`, `DC` is data/command,
/// and `RST` is the optional hardware reset pin.
pub struct Gc9a01<SPI, DC, RST = NoPin> {
    spi: SPI,
    dc: DC,
    rst: RST,
    orientation: Orientation,
    inverted: bool,
}

impl<SPI, DC> Gc9a01<SPI, DC, NoPin>
where
    SPI: SpiDevice<u8>,
    DC: OutputPin<Error = Infallible>,
{
    /// Creates a driver when RESET is not connected (RESET must be held high).
    pub const fn new_no_rst(spi: SPI, dc: DC) -> Self {
        Self {
            spi,
            dc,
            rst: NoPin,
            orientation: Orientation::Portrait,
            inverted: true,
        }
    }
}

impl<SPI, DC, RST> Gc9a01<SPI, DC, RST>
where
    SPI: SpiDevice<u8>,
    DC: OutputPin<Error = Infallible>,
    RST: OutputPin<Error = Infallible>,
{
    /// Creates a driver with a connected hardware RESET pin.
    pub const fn new(spi: SPI, dc: DC, rst: RST) -> Self {
        Self {
            spi,
            dc,
            rst,
            orientation: Orientation::Portrait,
            inverted: true,
        }
    }

    /// Returns the configured orientation.
    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    /// Initializes and wakes the GC9A01 controller.
    pub async fn init(&mut self) -> Result<(), Error<SPI::Error>> {
        self.hardware_reset().await?;
        self.command(CMD_SWRESET).await?;
        self.delay_ms(150).await;

        // GC9A01 vendor power, timing and gamma configuration.
        // 0xEF and 0xFE are command-only instructions.
        self.command(0xEF).await?;
        self.command_data(0xEB, &[0x14]).await?;
        self.command(0xFE).await?;
        self.command(0xEF).await?;
        self.command_data(0xEB, &[0x14]).await?;

        self.command_data(0x84, &[0x40]).await?;
        self.command_data(0x85, &[0xFF]).await?;
        self.command_data(0x86, &[0xFF]).await?;
        self.command_data(0x87, &[0xFF]).await?;
        self.command_data(0x88, &[0x0A]).await?;
        self.command_data(0x89, &[0x21]).await?;
        self.command_data(0x8A, &[0x00]).await?;
        self.command_data(0x8B, &[0x80]).await?;
        self.command_data(0x8C, &[0x01]).await?;
        self.command_data(0x8D, &[0x01]).await?;
        self.command_data(0x8E, &[0xFF]).await?;
        self.command_data(0x8F, &[0xFF]).await?;

        self.command_data(0xB6, &[0x00, 0x00]).await?;
        self.command_data(CMD_MADCTL, &[self.orientation.madctl()])
            .await?;
        self.command_data(CMD_COLMOD, &[0x05]).await?;
        self.command_data(0x90, &[0x08, 0x08, 0x08, 0x08]).await?;
        self.command_data(0xBD, &[0x06]).await?;
        self.command_data(0xBC, &[0x00]).await?;
        self.command_data(0xFF, &[0x60, 0x01, 0x04]).await?;
        self.command_data(0xC3, &[0x13]).await?;
        self.command_data(0xC4, &[0x13]).await?;
        self.command_data(0xC9, &[0x22]).await?;
        self.command_data(0xBE, &[0x11]).await?;
        self.command_data(0xE1, &[0x10, 0x0E]).await?;
        self.command_data(0xDF, &[0x21, 0x0C, 0x02]).await?;

        self.command_data(0xF0, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A])
            .await?;
        self.command_data(0xF1, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F])
            .await?;
        self.command_data(0xF2, &[0x45, 0x09, 0x08, 0x08, 0x26, 0x2A])
            .await?;
        self.command_data(0xF3, &[0x43, 0x70, 0x72, 0x36, 0x37, 0x6F])
            .await?;

        self.command_data(0xED, &[0x1B, 0x0B]).await?;
        self.command_data(0xAE, &[0x77]).await?;
        self.command_data(0xCD, &[0x63]).await?;
        self.command_data(
            0x70,
            &[0x07, 0x09, 0x04, 0x0E, 0x0F, 0x09, 0x07, 0x08, 0x03],
        )
        .await?;
        self.command_data(0xE8, &[0x34]).await?;
        self.command_data(
            0x62,
            &[
                0x18, 0x0D, 0x71, 0xED, 0x70, 0x70, 0x18, 0x0F, 0x71, 0xEF, 0x70, 0x70,
            ],
        )
        .await?;
        self.command_data(
            0x63,
            &[
                0x18, 0x11, 0x71, 0xF1, 0x70, 0x70, 0x18, 0x13, 0x71, 0xF3, 0x70, 0x70,
            ],
        )
        .await?;
        self.command_data(0x64, &[0x28, 0x29, 0xF1, 0x01, 0xF1, 0x00, 0x07])
            .await?;
        self.command_data(
            0x66,
            &[0x3C, 0x00, 0xCD, 0x67, 0x45, 0x45, 0x10, 0x00, 0x00, 0x00],
        )
        .await?;
        self.command_data(
            0x67,
            &[0x00, 0x3C, 0x00, 0x00, 0x00, 0x01, 0x54, 0x10, 0x32, 0x98],
        )
        .await?;
        self.command_data(0x74, &[0x10, 0x85, 0x80, 0x00, 0x00, 0x4E, 0x00])
            .await?;
        self.command_data(0x98, &[0x3E, 0x07]).await?;

        // Tearing effect line on (as in the reference init sequences).
        self.command_data(CMD_TEON, &[0x00]).await?;

        // Inversion state (most round GC9A01 modules need INVON).
        self.command(if self.inverted { CMD_INVON } else { CMD_INVOFF })
            .await?;
        self.command(CMD_NORON).await?;

        // Exit sleep and turn the display on only after vendor configuration.
        self.command(CMD_SLPOUT).await?;
        self.delay_ms(120).await;

        self.command(CMD_DISPON).await?;
        self.delay_ms(20).await;

        Ok(())
    }

    /// Performs a hardware reset followed by the controller reset delay.
    pub async fn hardware_reset(&mut self) -> Result<(), Error<SPI::Error>> {
        infallible(self.rst.set_high());
        self.delay_ms(10).await;
        infallible(self.rst.set_low());
        self.delay_ms(20).await;
        infallible(self.rst.set_high());
        self.delay_ms(120).await;
        Ok(())
    }

    /// Changes orientation. Reinitialization is not required.
    pub async fn set_orientation(
        &mut self,
        orientation: Orientation,
    ) -> Result<(), Error<SPI::Error>> {
        self.orientation = orientation;
        self.command_data(CMD_MADCTL, &[orientation.madctl()]).await
    }

    /// Enables or disables display inversion.
    pub async fn set_inverted(&mut self, inverted: bool) -> Result<(), Error<SPI::Error>> {
        self.inverted = inverted;
        self.command(if inverted { CMD_INVON } else { CMD_INVOFF })
            .await
    }

    pub const fn is_inverted(&self) -> bool {
        self.inverted
    }

    /// Fills the complete 240x240 screen.
    pub async fn fill_screen(&mut self, color: Color) -> Result<(), Error<SPI::Error>> {
        self.fill_rect(0, 0, SCREEN_W, SCREEN_H, color).await
    }

    /// Draws a pixel. Pixels outside the screen are ignored.
    pub async fn draw_pixel(
        &mut self,
        x: u16,
        y: u16,
        color: Color,
    ) -> Result<(), Error<SPI::Error>> {
        if x >= SCREEN_W || y >= SCREEN_H {
            return Ok(());
        }
        self.set_window(x, y, x, y).await?;
        self.write_repeated(color, 1).await
    }

    /// Fills a clipped rectangle.
    pub async fn fill_rect(
        &mut self,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        color: Color,
    ) -> Result<(), Error<SPI::Error>> {
        if w == 0 || h == 0 || x >= SCREEN_W || y >= SCREEN_H {
            return Ok(());
        }
        let x1 = x.saturating_add(w).min(SCREEN_W) - 1;
        let y1 = y.saturating_add(h).min(SCREEN_H) - 1;
        self.set_window(x, y, x1, y1).await?;
        self.write_repeated(
            color,
            (x1 as usize - x as usize + 1) * (y1 as usize - y as usize + 1),
        )
        .await
    }

    pub async fn draw_hline(
        &mut self,
        x: u16,
        y: u16,
        w: u16,
        color: Color,
    ) -> Result<(), Error<SPI::Error>> {
        self.fill_rect(x, y, w, 1, color).await
    }

    pub async fn draw_vline(
        &mut self,
        x: u16,
        y: u16,
        h: u16,
        color: Color,
    ) -> Result<(), Error<SPI::Error>> {
        self.fill_rect(x, y, 1, h, color).await
    }

    /// Draws a rectangle outline.
    pub async fn draw_rect(
        &mut self,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        color: Color,
    ) -> Result<(), Error<SPI::Error>> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        self.draw_hline(x, y, w, color).await?;
        if h > 1 {
            self.draw_hline(x, y.saturating_add(h - 1), w, color)
                .await?;
        }
        if h > 2 {
            self.draw_vline(x, y.saturating_add(1), h - 2, color)
                .await?;
            if w > 1 {
                self.draw_vline(x.saturating_add(w - 1), y.saturating_add(1), h - 2, color)
                    .await?;
            }
        }
        Ok(())
    }

    /// Draws an ASCII character using a compact 5x7 font.
    ///
    /// The glyph is sent in a single window (one SPI data transfer). Glyphs that
    /// do not fit entirely on the screen are skipped.
    pub async fn draw_char(
        &mut self,
        x: u16,
        y: u16,
        ch: u8,
        fg: Color,
        bg: Color,
    ) -> Result<(), Error<SPI::Error>> {
        if x as u32 + 5 > SCREEN_W as u32 || y as u32 + 7 > SCREEN_H as u32 {
            return Ok(());
        }
        let g = glyph(ch);
        let mut buf = [0u8; 5 * 7 * 2];
        let mut i = 0;
        for row in 0..7 {
            for byte in &g {
                let c = if byte & (1 << row) != 0 { fg } else { bg };
                buf[i..i + 2].copy_from_slice(&c.to_be_bytes());
                i += 2;
            }
        }
        self.set_window(x, y, x + 4, y + 6).await?;
        self.data(&buf).await
    }

    /// Draws an ASCII string using the built-in 5x7 font.
    pub async fn draw_str(
        &mut self,
        x: u16,
        y: u16,
        text: &[u8],
        fg: Color,
        bg: Color,
    ) -> Result<(), Error<SPI::Error>> {
        let mut cx = x;
        let mut cy = y;
        for &ch in text {
            if ch == b'\n' {
                cx = x;
                cy = cy.saturating_add(8);
                if cy >= SCREEN_H {
                    break;
                }
                continue;
            }
            self.draw_char(cx, cy, ch, fg, bg).await?;
            cx = cx.saturating_add(6);
            if cx >= SCREEN_W {
                break;
            }
        }
        Ok(())
    }

    /// Draws a 1-bit bitmap, MSB-first, where set bits use `fg`.
    ///
    /// With `bg == Some(..)` and a bitmap fully on screen, it is sent row by row
    /// in a single window. Otherwise it falls back to per-pixel drawing.
    #[allow(clippy::too_many_arguments)]
    pub async fn draw_bitmap(
        &mut self,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        bitmap: &[u8],
        fg: Color,
        bg: Option<Color>,
    ) -> Result<(), Error<SPI::Error>> {
        if width == 0 || height == 0 {
            return Ok(());
        }
        let stride = (width as usize).div_ceil(8);
        if bitmap.len() < stride.saturating_mul(height as usize) {
            return Ok(());
        }

        let fits = x as u32 + width as u32 <= SCREEN_W as u32
            && y as u32 + height as u32 <= SCREEN_H as u32;
        if let (Some(bg), true) = (bg, fits) {
            self.set_window(x, y, x + width - 1, y + height - 1).await?;
            let mut line = [0u8; SCREEN_W as usize * 2];
            for row in 0..height as usize {
                for col in 0..width as usize {
                    let set = bitmap[row * stride + col / 8] & (0x80 >> (col % 8)) != 0;
                    let c = if set { fg } else { bg };
                    line[col * 2..col * 2 + 2].copy_from_slice(&c.to_be_bytes());
                }
                self.data(&line[..width as usize * 2]).await?;
            }
            return Ok(());
        }

        for row in 0..height {
            for col in 0..width {
                let set =
                    bitmap[row as usize * stride + col as usize / 8] & (0x80 >> (col % 8)) != 0;
                if set {
                    self.draw_pixel(x.saturating_add(col), y.saturating_add(row), fg)
                        .await?;
                } else if let Some(bg) = bg {
                    self.draw_pixel(x.saturating_add(col), y.saturating_add(row), bg)
                        .await?;
                }
            }
        }
        Ok(())
    }

    async fn set_window(
        &mut self,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
    ) -> Result<(), Error<SPI::Error>> {
        self.command_data(
            CMD_CASET,
            &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8],
        )
        .await?;
        self.command_data(
            CMD_RASET,
            &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8],
        )
        .await?;
        self.command(CMD_RAMWR).await
    }

    async fn write_repeated(
        &mut self,
        color: Color,
        count: usize,
    ) -> Result<(), Error<SPI::Error>> {
        let bytes = color.to_be_bytes();
        let mut chunk = [0u8; 128];
        for pair in chunk.as_chunks_mut::<2>().0 {
            pair.copy_from_slice(&bytes);
        }
        let mut remaining = count;
        while remaining != 0 {
            let pixels = remaining.min(chunk.len() / 2);
            self.data(&chunk[..pixels * 2]).await?;
            remaining -= pixels;
        }
        Ok(())
    }

    async fn command(&mut self, command: u8) -> Result<(), Error<SPI::Error>> {
        infallible(self.dc.set_low());
        self.spi.write(&[command]).await.map_err(Error::Spi)
    }

    async fn data(&mut self, bytes: &[u8]) -> Result<(), Error<SPI::Error>> {
        infallible(self.dc.set_high());
        self.spi.write(bytes).await.map_err(Error::Spi)
    }

    async fn command_data(&mut self, command: u8, bytes: &[u8]) -> Result<(), Error<SPI::Error>> {
        self.command(command).await?;
        self.data(bytes).await
    }

    async fn delay_ms(&mut self, ms: u32) {
        #[cfg(feature = "time-hasard")]
        hasard_time::Timer::after_millis(ms as u64).await;
        #[cfg(feature = "time-upstream")]
        embassy_time::Timer::after_millis(ms as u64).await;
        #[cfg(not(any(feature = "time-hasard", feature = "time-upstream")))]
        let _ = ms;
    }
}

/// Full RGB565 framebuffer wrapper. Requires 115,200 bytes of RAM.
///
/// Do not create it on the stack: place it in a `static` (e.g. `StaticCell`).
pub struct Gc9a01Buffered<SPI, DC, RST = NoPin> {
    driver: Gc9a01<SPI, DC, RST>,
    buffer: [u16; FRAME_PIXELS],
}

impl<SPI, DC, RST> Gc9a01Buffered<SPI, DC, RST>
where
    SPI: SpiDevice<u8>,
    DC: OutputPin<Error = Infallible>,
    RST: OutputPin<Error = Infallible>,
{
    pub const fn new(driver: Gc9a01<SPI, DC, RST>) -> Self {
        Self {
            driver,
            buffer: [0; FRAME_PIXELS],
        }
    }

    pub fn driver(&mut self) -> &mut Gc9a01<SPI, DC, RST> {
        &mut self.driver
    }

    pub fn buffer(&self) -> &[u16] {
        &self.buffer
    }

    pub fn clear(&mut self, color: Color) {
        self.buffer.fill(color.0);
    }

    pub fn draw_pixel(&mut self, x: u16, y: u16, color: Color) {
        if x < SCREEN_W && y < SCREEN_H {
            self.buffer[y as usize * SCREEN_W as usize + x as usize] = color.0;
        }
    }

    pub fn fill_rect(&mut self, x: u16, y: u16, w: u16, h: u16, color: Color) {
        let x0 = x.min(SCREEN_W);
        let x1 = x.saturating_add(w).min(SCREEN_W);
        let y1 = y.saturating_add(h).min(SCREEN_H);
        for py in y.min(SCREEN_H)..y1 {
            let start = py as usize * SCREEN_W as usize + x0 as usize;
            let end = py as usize * SCREEN_W as usize + x1 as usize;
            self.buffer[start..end].fill(color.0);
        }
    }

    pub fn draw_str(&mut self, x: u16, y: u16, text: &[u8], fg: Color, bg: Color) {
        let mut cx = x;
        let mut cy = y;
        for &ch in text {
            if ch == b'\n' {
                cx = x;
                cy = cy.saturating_add(8);
                continue;
            }
            let bits = glyph(ch);
            for (col, column) in bits.iter().enumerate() {
                for row in 0..7 {
                    self.draw_pixel(
                        cx.saturating_add(col as u16),
                        cy.saturating_add(row as u16),
                        if column & (1 << row) != 0 { fg } else { bg },
                    );
                }
            }
            cx = cx.saturating_add(6);
        }
    }

    /// Sends the complete framebuffer over SPI. SPI errors are returned.
    pub async fn flush(&mut self) -> Result<(), Error<SPI::Error>> {
        self.driver
            .set_window(0, 0, SCREEN_W - 1, SCREEN_H - 1)
            .await?;
        infallible(self.driver.dc.set_high());
        let mut bytes = [0u8; 256];
        for chunk in self.buffer.chunks(bytes.len() / 2) {
            for (pixel, pair) in chunk.iter().zip(bytes.as_chunks_mut::<2>().0) {
                pair.copy_from_slice(&pixel.to_be_bytes());
            }
            self.driver
                .spi
                .write(&bytes[..chunk.len() * 2])
                .await
                .map_err(Error::Spi)?;
        }
        Ok(())
    }
}

const fn glyph(ch: u8) -> [u8; 5] {
    match ch {
        b'0' => [0x3E, 0x51, 0x49, 0x45, 0x3E],
        b'1' => [0x00, 0x42, 0x7F, 0x40, 0x00],
        b'2' => [0x42, 0x61, 0x51, 0x49, 0x46],
        b'3' => [0x21, 0x41, 0x45, 0x4B, 0x31],
        b'4' => [0x18, 0x14, 0x12, 0x7F, 0x10],
        b'5' => [0x27, 0x45, 0x45, 0x45, 0x39],
        b'6' => [0x3C, 0x4A, 0x49, 0x49, 0x30],
        b'7' => [0x01, 0x71, 0x09, 0x05, 0x03],
        b'8' => [0x36, 0x49, 0x49, 0x49, 0x36],
        b'9' => [0x06, 0x49, 0x49, 0x29, 0x1E],
        b'A' => [0x7E, 0x11, 0x11, 0x11, 0x7E],
        b'B' => [0x7F, 0x49, 0x49, 0x49, 0x36],
        b'C' => [0x3E, 0x41, 0x41, 0x41, 0x22],
        b'D' => [0x7F, 0x41, 0x41, 0x22, 0x1C],
        b'E' => [0x7F, 0x49, 0x49, 0x49, 0x41],
        b'F' => [0x7F, 0x09, 0x09, 0x09, 0x01],
        b'G' => [0x3E, 0x41, 0x49, 0x49, 0x7A],
        b'H' => [0x7F, 0x08, 0x08, 0x08, 0x7F],
        b'I' => [0x00, 0x41, 0x7F, 0x41, 0x00],
        b'J' => [0x20, 0x40, 0x41, 0x3F, 0x01],
        b'K' => [0x7F, 0x08, 0x14, 0x22, 0x41],
        b'L' => [0x7F, 0x40, 0x40, 0x40, 0x40],
        b'M' => [0x7F, 0x02, 0x0C, 0x02, 0x7F],
        b'N' => [0x7F, 0x04, 0x08, 0x10, 0x7F],
        b'O' => [0x3E, 0x41, 0x41, 0x41, 0x3E],
        b'P' => [0x7F, 0x09, 0x09, 0x09, 0x06],
        b'Q' => [0x3E, 0x41, 0x51, 0x21, 0x5E],
        b'R' => [0x7F, 0x09, 0x19, 0x29, 0x46],
        b'S' => [0x46, 0x49, 0x49, 0x49, 0x31],
        b'T' => [0x01, 0x01, 0x7F, 0x01, 0x01],
        b'U' => [0x3F, 0x40, 0x40, 0x40, 0x3F],
        b'V' => [0x1F, 0x20, 0x40, 0x20, 0x1F],
        b'W' => [0x3F, 0x40, 0x38, 0x40, 0x3F],
        b'X' => [0x63, 0x14, 0x08, 0x14, 0x63],
        b'Y' => [0x07, 0x08, 0x70, 0x08, 0x07],
        b'Z' => [0x61, 0x51, 0x49, 0x45, 0x43],
        b'a' => [0x20, 0x54, 0x54, 0x54, 0x78],
        b'b' => [0x7F, 0x48, 0x44, 0x44, 0x38],
        b'c' => [0x38, 0x44, 0x44, 0x44, 0x20],
        b'd' => [0x38, 0x44, 0x44, 0x48, 0x7F],
        b'e' => [0x38, 0x54, 0x54, 0x54, 0x18],
        b'f' => [0x08, 0x7E, 0x09, 0x01, 0x02],
        b'g' => [0x0C, 0x52, 0x52, 0x52, 0x3E],
        b'h' => [0x7F, 0x08, 0x04, 0x04, 0x78],
        b'i' => [0x00, 0x44, 0x7D, 0x40, 0x00],
        b'j' => [0x20, 0x40, 0x44, 0x3D, 0x00],
        b'k' => [0x7F, 0x10, 0x28, 0x44, 0x00],
        b'l' => [0x00, 0x41, 0x7F, 0x40, 0x00],
        b'm' => [0x7C, 0x04, 0x18, 0x04, 0x78],
        b'n' => [0x7C, 0x08, 0x04, 0x04, 0x78],
        b'o' => [0x38, 0x44, 0x44, 0x44, 0x38],
        b'p' => [0x7C, 0x14, 0x14, 0x14, 0x08],
        b'q' => [0x08, 0x14, 0x14, 0x18, 0x7C],
        b'r' => [0x7C, 0x08, 0x04, 0x04, 0x08],
        b's' => [0x48, 0x54, 0x54, 0x54, 0x20],
        b't' => [0x04, 0x3F, 0x44, 0x40, 0x20],
        b'u' => [0x3C, 0x40, 0x40, 0x20, 0x7C],
        b'v' => [0x1C, 0x20, 0x40, 0x20, 0x1C],
        b'w' => [0x3C, 0x40, 0x30, 0x40, 0x3C],
        b'x' => [0x44, 0x28, 0x10, 0x28, 0x44],
        b'y' => [0x0C, 0x50, 0x50, 0x50, 0x3C],
        b'z' => [0x44, 0x64, 0x54, 0x4C, 0x44],
        b'-' => [0x08, 0x08, 0x08, 0x08, 0x08],
        b'_' => [0x40, 0x40, 0x40, 0x40, 0x40],
        b'.' => [0x00, 0x60, 0x60, 0x00, 0x00],
        b':' => [0x00, 0x36, 0x36, 0x00, 0x00],
        b'!' => [0x00, 0x00, 0x5F, 0x00, 0x00],
        b'?' => [0x02, 0x01, 0x51, 0x09, 0x06],
        b' ' => [0; 5],
        _ => [0x02, 0x01, 0x51, 0x09, 0x06],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb565_conversion_is_correct() {
        assert_eq!(Color::from_rgb(255, 0, 0), Color::RED);
        assert_eq!(Color::from_rgb(0, 255, 0), Color::GREEN);
        assert_eq!(Color::from_rgb(0, 0, 255), Color::BLUE);
        assert_eq!(Color::WHITE.to_be_bytes(), [0xFF, 0xFF]);
    }

    #[test]
    fn dimensions_are_round_panel_dimensions() {
        assert_eq!(SCREEN_W, 240);
        assert_eq!(SCREEN_H, 240);
        assert_eq!(FRAME_BYTES, 115_200);
    }

    #[test]
    fn orientation_register_values_are_stable() {
        assert_eq!(Orientation::Portrait.madctl(), 0x48);
        assert_eq!(Orientation::Landscape.madctl(), 0x28);
        assert_eq!(Orientation::PortraitInverted.madctl(), 0x88);
        assert_eq!(Orientation::LandscapeInverted.madctl(), 0xE8);
    }
}

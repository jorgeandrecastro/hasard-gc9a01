# Changelog

## 0.4.1 - 2026-12-17

### Fixed

- Corrected display inversion behavior.

## 0.4.0 - 2026-12-08

### Changed

- `init()` now respects the configured inversion state (`INVON` / `INVOFF`) instead of always enabling inversion.
- Initialization sequence aligned with reference GC9A01 drivers: register `0xB6` is now `0x00, 0x00`, and `MADCTL` is sent before `COLMOD`.
- `draw_char` sends each glyph in a single address window (one SPI data transfer) instead of one transaction per pixel. Text rendering is much faster.
- `draw_char` skips glyphs that do not fit entirely on the screen.
- `draw_bitmap` sends opaque bitmaps (`bg = Some(..)`) fully on screen in a single window, row by row. Transparent bitmaps still use per-pixel drawing.

### Added

- Tearing-effect line command (`0x35`) in the initialization sequence.
- Documentation: backlight (`BL`) is not managed by the driver, SPI implementation requirements (transfer completion, FIFO size), hardware test sequence and troubleshooting table.

### Fixed

- `Gc9a01Buffered::fill_rect` now clips the left edge correctly.
- Overflow-safe arithmetic in `draw_rect` and bitmap bounds checks.
- Dependency versions in the README installation examples.

### Validated

- Hardware validation on ESP32-C3 (RISC-V) with the Hasard HAL and a custom async SPI driver.

## 0.1.0

- Initial asynchronous `no_std` GC9A01 240×240 SPI driver.
- RGB565 colors and named constants.
- Hardware reset and no-reset constructors.
- Controller initialization, orientation and inversion control.
- Pixel, line, rectangle, text and 1-bit bitmap drawing.
- Optional full-screen RGB565 framebuffer and SPI flush.
- Hasard and upstream Embassy time backends.
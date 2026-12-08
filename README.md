# hazard3-gc9a01

[![Crates.io](https://img.shields.io/crates/v/hazard3-gc9a01.svg)](https://crates.io/crates/hazard3-gc9a01)
[![docs.rs](https://docs.rs/hazard3-gc9a01/badge.svg)](https://docs.rs/hazard3-gc9a01)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](https://opensource.org/licenses/MIT)

An asynchronous, allocation-free `no_std` Rust driver for the **GC9A01 1.28-inch round TFT LCD (240×240)** using SPI.

Part of the independent **Hazard3 embedded Rust ecosystem**, maintained by Jorge Andre Castro.

Built on standard `embedded-hal` and `embedded-hal-async` interfaces, this driver is designed to work across multiple embedded architectures and asynchronous Rust environments.

It integrates with both the **Hazard3 fork of Embassy** and upstream Embassy, while remaining independent of either project.

## Overview

`hazard3-gc9a01` provides a lightweight interface for controlling GC9A01 round TFT displays without requiring heap allocation or a specific microcontroller.

The driver separates display-controller logic from hardware-specific implementations through standard embedded Rust HAL traits.

### Design principles

- Hardware-independent architecture.
- Asynchronous SPI communication.
- Runtime-independent asynchronous API.
- `no_std` and allocation-free operation.
- Compatible with RISC-V, ARM Cortex-M and other architectures implementing the required HAL traits.
- Integration with Hazard3 and upstream Embassy.
- Explicit memory management.
- No dependency on a specific microcontroller or vendor SDK.

## Features

- `#![no_std]` and `#![forbid(unsafe_code)]`.
- Asynchronous SPI using `embedded-hal-async` 1.0.
- GPIO control using `embedded-hal` 1.0.
- RGB565 color representation.
- GC9A01 controller initialization sequence.
- Hardware reset or `NoPin` operation.
- Portrait and landscape orientations.
- Display inversion control.
- Pixel drawing: `draw_pixel`.
- Horizontal and vertical lines: `draw_hline`, `draw_vline`.
- Rectangle drawing: `draw_rect`, `fill_rect`.
- Full-screen clearing: `fill_screen`.
- Built-in 5×7 ASCII font.
- Character and string rendering: `draw_char`, `draw_str`.
- 1-bit bitmap rendering with optional transparent background.
- Optional RGB565 framebuffer through `Gc9a01Buffered`.
- No heap allocation.
- No unsafe Rust.

## Architecture and compatibility

The driver is built on standard embedded HAL interfaces rather than platform-specific implementations.

This allows the same display API to be reused across different microcontrollers, CPU architectures and asynchronous embedded environments.

### Supported architectures

Compatibility depends on the availability of an appropriate HAL implementation.

| Architecture | Compatibility |
|---|---|
| RISC-V | HAL-dependent |
| ARM Cortex-M | HAL-dependent |
| Other embedded architectures | HAL-dependent |

The driver requires:

- `embedded-hal` 1.0.
- `embedded-hal-async` 1.0.
- An asynchronous SPI implementation supporting `SpiDevice`.
- GPIO output pin implementations.

The driver does not implement peripheral access, clock configuration, DMA management or interrupt handling itself. These responsibilities belong to the platform HAL.

### Runtime compatibility

The asynchronous API exposes Rust futures and does not directly depend on a particular executor.

It can be integrated into applications using:

- Hazard3 executor and time infrastructure.
- Upstream `embassy-executor` and `embassy-time`.
- Other compatible Rust async executors.

The initialization sequence requires a timer backend for hardware delays. The available built-in timer backends are described below.

## Hazard3 ecosystem

**Hazard3 is an independent fork of the Embassy project**, maintained by Jorge Andre Castro.

It extends and maintains an asynchronous embedded Rust ecosystem based on Embassy's architecture and components, with its own development direction, modifications and RISC-V support.

Official repository:

https://github.com/jorgeandrecastro/Hazard3

Hazard3 is a software ecosystem, not a microcontroller, CPU architecture or hardware platform.

The `hazard3-*` crates are designed to integrate with this ecosystem while remaining reusable independently wherever their underlying interfaces are supported.

### Hazard3 and upstream Embassy

| Component | Purpose |
|---|---|
| Hazard3 | Independent Embassy fork |
| Embassy upstream | Original Embassy project |
| `embedded-hal` | Hardware abstraction interfaces |
| `embedded-hal-async` | Asynchronous hardware abstraction interfaces |
| `hazard3-gc9a01` | Generic GC9A01 display driver |

The driver does not require the Hazard3 fork to operate.

Applications using upstream Embassy can use the same display API with the appropriate time backend.

## Hardware

The GC9A01 controller is commonly found in 1.28-inch round TFT LCD modules.

| Parameter | Specification |
|---|---|
| Controller | GC9A01 |
| Display type | Round TFT LCD |
| Diagonal | 1.28 inches |
| Resolution | 240 × 240 pixels |
| Interface | SPI |
| Color format | RGB565 |
| Pixel depth | 16 bits |
| Data direction | MOSI |
| Reset | Optional hardware pin |

The controller uses a 240×240 rectangular addressable pixel matrix. The physical visible display aperture is circular.

### Pin configuration

| Display pin | Function |
|---|---|
| VCC | Power supply |
| GND | Ground |
| SCL / SCK | SPI clock |
| SDA / MOSI | SPI data |
| CS | Chip select |
| DC | Data / command |
| RST / RES | Hardware reset |
| BL / LED | Backlight |

Check the electrical specifications of your particular module before connecting it to a microcontroller.

### SPI configuration

Recommended initial configuration:

- SPI mode 0 (CPOL = 0, CPHA = 0).
- MSB first.
- MOSI enabled.
- MISO not required.
- Start at 10 MHz when validating the hardware.

The driver uses `SpiDevice`, which handles chip-select management through the underlying HAL implementation.

## Installation

Add the following dependencies to your `Cargo.toml`:

```toml
[dependencies]
hazard3-gc9a01 = "0.2"
embedded-hal = "1.0"
embedded-hal-async = "1.0"
```

The driver exposes asynchronous operations and can be used with compatible embedded Rust runtimes.

### Time backends

The GC9A01 initialization sequence requires delays for hardware reset, sleep exit and display startup.

Two built-in time backends are available.

#### Hazard3 time backend

The default `time-hazard3` feature uses `hazard3-time`.

```toml
[dependencies]
hazard3-gc9a01 = "0.2"
```

This configuration is intended for applications using the Hazard3 fork and its compatible time infrastructure.

#### Upstream Embassy time backend

For applications using upstream Embassy, disable default features and select `time-upstream`.

```toml
[dependencies]
hazard3-gc9a01 = {
    version = "0.1",
    default-features = false,
    features = ["time-upstream"]
}
```

The application must initialize the corresponding upstream Embassy time driver.

#### Other async environments

The display API itself is executor-independent. However, the current initialization delay implementation provides the two built-in backends above.

Other environments require an appropriate timer backend to be integrated before using initialization.

Use only one time backend in a given driver configuration.

## Quick start

The following example illustrates the generic driver API.

```rust
use core::convert::Infallible;

use embedded_hal::digital::OutputPin;
use embedded_hal_async::spi::SpiDevice;

use hazard3_gc9a01::{
    Color,
    Error,
    Gc9a01,
};

async fn display_demo<SPI, DC, RST>(
    mut display: Gc9a01<SPI, DC, RST>,
) -> Result<(), Error<SPI::Error>>
where
    SPI: SpiDevice<u8>,
    DC: OutputPin<Error = Infallible>,
    RST: OutputPin<Error = Infallible>,
{
    // Initialize the GC9A01 controller.
    display.init().await?;

    // Clear the screen.
    display.fill_screen(Color::BLACK).await?;

    // Draw a blue rectangle.
    display.fill_rect(
        10,
        10,
        60,
        30,
        Color::BLUE,
    ).await?;

    // Draw text.
    display.draw_str(
        16,
        20,
        b"HAZARD3",
        Color::WHITE,
        Color::BLUE,
    ).await?;

    // Draw a red pixel.
    display.draw_pixel(
        120,
        120,
        Color::RED,
    ).await?;

    Ok(())
}
```

The example is independent of the executor. Call `display_demo` from an asynchronous task managed by your selected runtime.

### Without a reset pin

If the display's reset pin is permanently held high:

```rust
let mut display = Gc9a01::new_no_rst(
    spi_device,
    dc_pin,
);

display.init().await?;
```

## Display operations

### Colors

The driver uses RGB565.

```rust
use hazard3_gc9a01::Color;

let red = Color::RED;
let green = Color::GREEN;
let blue = Color::BLUE;

let custom = Color::from_rgb(120, 80, 200);
```

Available predefined colors:

| Color | Constant |
|---|---|
| Black | `Color::BLACK` |
| White | `Color::WHITE` |
| Red | `Color::RED` |
| Green | `Color::GREEN` |
| Blue | `Color::BLUE` |
| Yellow | `Color::YELLOW` |
| Cyan | `Color::CYAN` |
| Magenta | `Color::MAGENTA` |
| Orange | `Color::ORANGE` |
| Purple | `Color::PURPLE` |
| Gray | `Color::GRAY` |

### Orientation

Four orientations are available:

```rust
use hazard3_gc9a01::Orientation;

display.set_orientation(
    Orientation::Portrait
).await?;

display.set_orientation(
    Orientation::Landscape
).await?;
```

Available orientations:

- `Portrait`
- `Landscape`
- `PortraitInverted`
- `LandscapeInverted`

### Display inversion

```rust
display.set_inverted(true).await?;
display.set_inverted(false).await?;
```

### Drawing primitives

```rust
// Single pixel.
display.draw_pixel(
    120, 120, Color::RED
).await?;

// Horizontal line.
display.draw_hline(
    10, 30, 100, Color::GREEN
).await?;

// Vertical line.
display.draw_vline(
    30, 10, 100, Color::BLUE
).await?;

// Rectangle outline.
display.draw_rect(
    20, 20, 80, 60, Color::WHITE
).await?;

// Filled rectangle.
display.fill_rect(
    40, 40, 50, 50, Color::CYAN
).await?;

// Clear the entire display.
display.fill_screen(
    Color::BLACK
).await?;
```

Coordinates outside the screen are clipped or ignored by the drawing operations.

### Text rendering

A compact built-in 5×7 ASCII font is available.

```rust
display.draw_char(
    10,
    10,
    b'A',
    Color::WHITE,
    Color::BLACK,
).await?;

display.draw_str(
    10,
    30,
    b"Hello Hazard3!",
    Color::GREEN,
    Color::BLACK,
).await?;
```

The font is intended for basic embedded interfaces, diagnostics and simple status displays.

### Bitmap rendering

The driver supports 1-bit monochrome bitmaps.

Bitmap data is stored row-major, with the most significant bit representing the leftmost pixel.

```rust
let bitmap: &[u8] = &[
    0b1111_0000,
    0b1001_0000,
    0b1111_0000,
];

display.draw_bitmap(
    20,
    20,
    8,
    3,
    bitmap,
    Color::WHITE,
    Some(Color::BLACK),
).await?;
```

Use `None` for the background argument to preserve transparent pixels.

## Framebuffer mode

For applications requiring more complex drawing operations, `Gc9a01Buffered` provides a full RGB565 framebuffer.

```rust
use hazard3_gc9a01::{
    Color,
    Gc9a01,
    Gc9a01Buffered,
};

let driver = Gc9a01::new(
    spi_device,
    dc_pin,
    rst_pin,
);

let mut display = Gc9a01Buffered::new(driver);

// Draw synchronously into RAM.
display.clear(Color::BLACK);

display.fill_rect(
    20,
    20,
    80,
    40,
    Color::CYAN,
);

display.draw_str(
    24,
    30,
    b"GC9A01",
    Color::WHITE,
    Color::BLACK,
);

// Initialize the controller and transfer the framebuffer.
display.driver().init().await?;
display.flush().await?;
```

### Memory requirements

The framebuffer stores one 16-bit RGB565 value per pixel.

```text
240 × 240 × 2 = 115,200 bytes
```

| Parameter | Value |
|---|---:|
| Width | 240 pixels |
| Height | 240 pixels |
| Pixel format | RGB565 |
| Bytes per pixel | 2 |
| Total memory | 115,200 bytes |
| RAM requirement | 112.5 KiB |

Framebuffer mode is optional.

For memory-constrained microcontrollers, direct SPI drawing is generally preferable.

`flush()` transfers the complete framebuffer but does not guarantee tear-free updates.

## API overview

| API | Description |
|---|---|
| `Gc9a01::new()` | Creates a driver with hardware reset |
| `Gc9a01::new_no_rst()` | Creates a driver without reset |
| `init()` | Initializes the controller |
| `hardware_reset()` | Performs hardware reset |
| `orientation()` | Returns current orientation |
| `set_orientation()` | Changes display orientation |
| `set_inverted()` | Controls display inversion |
| `is_inverted()` | Returns inversion state |
| `draw_pixel()` | Draws a pixel |
| `draw_hline()` | Draws a horizontal line |
| `draw_vline()` | Draws a vertical line |
| `draw_rect()` | Draws a rectangle outline |
| `fill_rect()` | Draws a filled rectangle |
| `fill_screen()` | Clears the display |
| `draw_char()` | Draws an ASCII character |
| `draw_str()` | Draws an ASCII string |
| `draw_bitmap()` | Draws a 1-bit bitmap |
| `Gc9a01Buffered` | Full RGB565 framebuffer |
| `flush()` | Transfers framebuffer to display |

## Performance and memory considerations

The driver is designed for resource-constrained embedded systems.

- No dynamic memory allocation.
- No operating-system dependency.
- No vendor-specific peripheral SDK.
- Asynchronous SPI communication.
- Fixed-size internal transfer buffer.
- Direct drawing without a full framebuffer.
- Optional framebuffer for applications with sufficient RAM.

The direct drawing API prioritizes simplicity and predictable memory usage.

The built-in text and bitmap drawing paths currently perform individual pixel operations. They are suitable for basic interfaces but are not optimized for high-throughput graphical applications.

## Limitations

- The driver targets the GC9A01 controller.
- The display address space is 240×240; the physical visible aperture is circular.
- Initialization parameters may need adjustments for different module revisions.
- RGB color order and display orientation can vary between manufacturers.
- Backlight control is handled by the application.
- MISO is not required.
- Full framebuffer mode requires 115,200 bytes of RAM.
- The current built-in time backends are Hazard3 and upstream Embassy.

## Hazard3 ecosystem projects

The driver belongs to a broader collection of embedded Rust components maintained by Jorge Andre Castro.

- [Hazard3](https://github.com/jorgeandrecastro/Hazard3) — Independent fork of Embassy.
- [hazard3-st7789v](https://crates.io/crates/hazard3-st7789v) — ST7789V display driver.
- [hazard3-st7789v-graphics](https://crates.io/crates/hazard3-st7789v-graphics) — Graphics primitives.
- [hazard3-st7789v-sprite](https://crates.io/crates/hazard3-st7789v-sprite) — Sprite rendering.
- [hazard3-ssd1306](https://crates.io/crates/hazard3-ssd1306) — SSD1306 display driver.
- [hazard3-ssd1306-sprites](https://crates.io/crates/hazard3-ssd1306-sprites) — SSD1306 sprite utilities.

## Contributing

Contributions, bug reports and hardware validation reports are welcome.

When reporting a problem, include:

- GC9A01 module revision.
- Microcontroller and CPU architecture.
- HAL implementation.
- SPI frequency and mode.
- Runtime and time backend.
- Observed display behavior.

Testing across different embedded architectures and HAL implementations is particularly welcome.

## About

Developed and maintained by **Jorge Andre Castro**.

GitHub: https://github.com/jorgeandrecastro

Hazard3: https://github.com/jorgeandrecastro/Hazard3

Hazard3 is an independent fork of Embassy. This project is not affiliated with or endorsed by the upstream Embassy project.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
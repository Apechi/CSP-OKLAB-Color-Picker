#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod color;
mod csp;
mod platform;

use std::sync::Arc;

use eframe::egui;

use app::{PickerApp, WINDOW_H_BASE, WINDOW_W};

fn main() -> eframe::Result<()> {
    let position = platform::default_position(WINDOW_W, WINDOW_H_BASE);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OKLab Picker")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_active(true)
            .with_inner_size([WINDOW_W, WINDOW_H_BASE])
            .with_position(position)
            .with_icon(Arc::new(build_icon())),
        centered: false,
        persist_window: true,
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "OKLab Picker",
        options,
        Box::new(|cc| Ok(Box::new(PickerApp::new(cc)))),
    )
}

/// A flat blue squircle with a white ring, generated at 64 px with supersampling.
fn build_icon() -> egui::IconData {
    const SIZE: usize = 64;
    const SS: usize = 4;
    const HALF: f32 = 28.0;
    const CORNER: f32 = 15.0;
    const RING_OUTER: f32 = 15.0;
    const RING_INNER: f32 = 8.5;
    const CX: f32 = 32.0;
    const CY: f32 = 32.0;

    let blue = [0x3F as f32, 0x6D as f32, 0xE8 as f32];
    let white = [255.0_f32, 255.0, 255.0];

    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum_a = 0.0_f32;
            let mut sum_r = 0.0_f32;
            let mut sum_g = 0.0_f32;
            let mut sum_b = 0.0_f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32;

                    if !in_rounded_square(px, py, CX, CY, HALF, CORNER) {
                        continue;
                    }

                    let dx = px - CX;
                    let dy = py - CY;
                    let dist2 = dx * dx + dy * dy;
                    let color = if dist2 <= RING_INNER * RING_INNER {
                        blue
                    } else if dist2 <= RING_OUTER * RING_OUTER {
                        white
                    } else {
                        blue
                    };

                    sum_a += 1.0;
                    sum_r += color[0];
                    sum_g += color[1];
                    sum_b += color[2];
                }
            }

            let index = (y * SIZE + x) * 4;
            if sum_a > 0.0 {
                rgba[index] = (sum_r / sum_a).round() as u8;
                rgba[index + 1] = (sum_g / sum_a).round() as u8;
                rgba[index + 2] = (sum_b / sum_a).round() as u8;
                rgba[index + 3] = ((sum_a / (SS * SS) as f32) * 255.0).round() as u8;
            }
        }
    }

    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

fn in_rounded_square(px: f32, py: f32, cx: f32, cy: f32, half: f32, radius: f32) -> bool {
    let dx = (px - cx).abs();
    let dy = (py - cy).abs();
    if dx > half || dy > half {
        return false;
    }
    let inner = half - radius;
    if dx <= inner || dy <= inner {
        return true;
    }
    let ex = dx - inner;
    let ey = dy - inner;
    ex * ex + ey * ey <= radius * radius
}

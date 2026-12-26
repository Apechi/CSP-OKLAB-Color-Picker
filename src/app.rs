use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontFamily, FontId, Id, Key, Layout,
    Margin, Modifiers, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, ViewportCommand,
    WindowLevel,
};
use eframe::epaint::Shadow;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};

use crate::color::{max_chroma_srgb, oklch_to_rgb, parse_hex, rgb_to_hex, rgb_to_oklch, C_MAX};
use crate::csp::{self, CspCommand, CspEvent, CspStatus};
use crate::platform::{self, Event as PlatformEvent, HOTKEY_HINT};

// ---------------------------------------------------------------------------
// Design tokens
// ---------------------------------------------------------------------------

const RADIUS: f32 = 10.0;

const BG: Color32 = Color32::from_rgb(0x1E, 0x1F, 0x23);
const POPUP_BG: Color32 = Color32::from_rgb(0x2B, 0x2D, 0x33);
const SURFACE: Color32 = Color32::from_rgb(0x28, 0x2A, 0x2F);
const SURFACE_HOVER: Color32 = Color32::from_rgb(0x32, 0x35, 0x3B);
const SURFACE_PRESSED: Color32 = Color32::from_rgb(0x22, 0x24, 0x28);
const TAB_ACTIVE: Color32 = Color32::from_rgb(0x3A, 0x3D, 0x45);
const TAB_HOVER: Color32 = Color32::from_rgb(0x2F, 0x32, 0x38);
const TRACK: Color32 = Color32::from_rgb(0x3A, 0x3D, 0x44);
const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF3, 0xF5);
const TEXT_SOFT: Color32 = Color32::from_rgb(0xCE, 0xD2, 0xD9);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x92, 0x98, 0xA2);
const ACCENT: Color32 = Color32::from_rgb(0x3F, 0x6D, 0xE8);
const ACCENT_HOVER: Color32 = Color32::from_rgb(0x4E, 0x7C, 0xF4);
const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x34, 0x5E, 0xD0);
const ACCENT_ICON: Color32 = Color32::from_rgb(0x7D, 0xA5, 0xFF);
const SUCCESS: Color32 = Color32::from_rgb(0x7E, 0xD6, 0x99);
const DANGER: Color32 = Color32::from_rgb(0xF2, 0x85, 0x85);

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

const CARD_W: f32 = 300.0;
const SHADOW_X: f32 = 20.0;
const SHADOW_TOP: f32 = 12.0;
const SHADOW_BOTTOM: f32 = 28.0;

pub const WINDOW_W: f32 = CARD_W + 2.0 * SHADOW_X; // 340

const PAD_X: f32 = 16.0;
const PAD_TOP: f32 = 16.0;
const PAD_BOTTOM: f32 = 16.0;
const CONTENT_W: f32 = CARD_W - 2.0 * PAD_X; // 268

const HEADER_H: f32 = 30.0;
const TABS_H: f32 = 30.0;
const SWATCH_H: f32 = 92.0;
const HEX_H: f32 = 36.0;
const PICK_H: f32 = 38.0;
const BODY_H: f32 = 168.0;
const SLIDER_BLOCK_H: f32 = 48.0;
const OKLAB_H: f32 = 18.0;
const RECENT_LABEL_H: f32 = 16.0;
const RECENT_LABEL_GAP: f32 = 6.0;
const RECENT_CHIP: f32 = 38.0;
const RECENT_GAP: f32 = 8.0;
const RECENT_COLS: usize = 6;
const MAX_RECENT: usize = 12;
const COPY_W: f32 = 86.0;
const GAP_S: f32 = 10.0;
const GAP_M: f32 = 12.0;
const GAP_L: f32 = 16.0;

const Y_TABS: f32 = HEADER_H + GAP_S; // 40
const Y_SWATCH: f32 = Y_TABS + TABS_H + GAP_M; // 82
const Y_HEX: f32 = Y_SWATCH + SWATCH_H + GAP_M; // 186
const Y_PICK: f32 = Y_HEX + HEX_H + GAP_S; // 232
const Y_BODY: f32 = Y_PICK + PICK_H + GAP_L; // 286
const Y_RECENT: f32 = Y_BODY + BODY_H + GAP_M; // 466

const WHEEL_R_OUTER: f32 = 80.0;
const WHEEL_R_INNER: f32 = 64.0;
const WHEEL_SQUARE: f32 = 88.0;
const WHEEL_AREA: f32 = WHEEL_R_OUTER * 2.0 + 8.0; // 168

const COMPACT_CARD_W: f32 = WHEEL_AREA + 2.0 * PAD_X; // 200
const COMPACT_CARD_H: f32 = PAD_TOP + WHEEL_AREA + GAP_S + PICK_H + PAD_BOTTOM; // 248
const COMPACT_WINDOW_SIZE: Vec2 = Vec2::new(
    COMPACT_CARD_W + 2.0 * SHADOW_X,             // 240
    COMPACT_CARD_H + SHADOW_TOP + SHADOW_BOTTOM, // 288
);

const CARD_H_BASE: f32 = PAD_TOP + Y_BODY + BODY_H + PAD_BOTTOM; // 486

pub const WINDOW_H_BASE: f32 = CARD_H_BASE + SHADOW_TOP + SHADOW_BOTTOM; // 526

const STATE_KEY: &str = "oklab_picker_state";
const OFFSCREEN_POS: Pos2 = Pos2::new(20000.0, 200.0);

fn hex_id() -> Id {
    Id::new("oklab.hex_input")
}

// ---------------------------------------------------------------------------
// Persistence and tabs
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Saved {
    l: f32,
    chroma: f32,
    h: f32,
    #[serde(default)]
    recent: Vec<[u8; 3]>,
    #[serde(default = "default_true")]
    pinned: bool,
    #[serde(default = "default_true")]
    csp_sync: bool,
    #[serde(default)]
    tab: u8,
    #[serde(default)]
    compact: bool,
}

fn default_true() -> bool {
    true
}

fn tab_from_u8(value: u8) -> Tab {
    match value {
        1 => Tab::Wheel,
        2 => Tab::Csp,
        _ => Tab::OKLab,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    OKLab,
    Wheel,
    Csp,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::OKLab, Tab::Wheel, Tab::Csp];

    fn index(self) -> u8 {
        match self {
            Tab::OKLab => 0,
            Tab::Wheel => 1,
            Tab::Csp => 2,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tab::OKLab => "OKLab",
            Tab::Wheel => "Wheel",
            Tab::Csp => "CSP",
        }
    }
}

struct CopyFeedback {
    ok: bool,
    until: Instant,
}

/// Manual window drag state, measured in points for mouse/local paths and in
/// physical pixels for tracked pen input.
#[derive(Clone, Copy)]
struct WindowDrag {
    /// Mouse: cursor position minus the window's outer top-left.
    /// Touch/pen: window-local press position in points.
    /// Tracked pen: absolute pointer press minus the window position, in pixels.
    grab_offset: Vec2,
    last_target: Pos2,
    /// Touch/pen events carry window-local coordinates and do not move the OS cursor.
    touch: bool,
    /// Use the Win32 tracked absolute pen position and synchronous moves.
    absolute_pen: bool,
}

fn native_window_handle(
    handle: Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError>,
) -> isize {
    let Ok(handle) = handle else {
        return 0;
    };
    match handle.as_raw() {
        #[cfg(windows)]
        RawWindowHandle::Win32(window) => window.hwnd.get() as isize,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

pub struct PickerApp {
    // Requested OKLCH color. Sliders keep these exact values; conversion to
    // sRGB clips out-of-gamut requests so the swatch and hex stay displayable.
    l: f32,
    c: f32,
    h: f32,

    recent: Vec<[u8; 3]>,
    pinned: bool,
    active_tab: Tab,
    compact: bool,
    hotkey_ready: bool,
    picking: bool,
    pick_restore_pos: Option<Pos2>,
    hex_input: String,
    copy_feedback: Option<CopyFeedback>,

    csp_tx: Sender<CspCommand>,
    csp_rx: Receiver<CspEvent>,
    csp_status: CspStatus,
    csp_sync: bool,
    last_pushed_rgb: Option<[u8; 3]>,
    csp_awaiting: Option<[u8; 3]>,
    csp_awaiting_until: Option<Instant>,

    event_tx: Sender<PlatformEvent>,
    event_rx: Receiver<PlatformEvent>,
    hotkey_stop: Arc<AtomicBool>,
    window_level_applied: bool,
    window_handle: isize,
    last_fit_size: Option<Vec2>,
    window_drag: Option<WindowDrag>,
}

impl PickerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);

        let (def_l, def_c, def_h) = rgb_to_oklch([0x4C, 0x8D, 0xF6]);
        let (event_tx, event_rx) = mpsc::channel();
        let (csp_tx, csp_rx) = csp::spawn(cc.egui_ctx.clone());
        let window_handle = native_window_handle(cc.window_handle());
        platform::track_pointer(window_handle);

        let mut app = Self {
            l: def_l,
            c: def_c,
            h: def_h,
            recent: Vec::new(),
            pinned: true,
            active_tab: Tab::OKLab,
            compact: false,
            hotkey_ready: false,
            picking: false,
            pick_restore_pos: None,
            hex_input: rgb_to_hex([0x4C, 0x8D, 0xF6]),
            copy_feedback: None,
            csp_tx,
            csp_rx,
            csp_status: CspStatus::Disconnected,
            csp_sync: true,
            last_pushed_rgb: None,
            csp_awaiting: None,
            csp_awaiting_until: None,
            event_tx: event_tx.clone(),
            event_rx,
            hotkey_stop: Arc::new(AtomicBool::new(false)),
            window_level_applied: false,
            window_handle,
            last_fit_size: None,
            window_drag: None,
        };

        if let Some(saved) = cc
            .storage
            .and_then(|storage| eframe::get_value::<Saved>(storage, STATE_KEY))
        {
            app.apply_saved(saved);
        }

        app.hotkey_stop = platform::spawn_hotkey_listener(event_tx, cc.egui_ctx.clone());
        app
    }

    fn apply_saved(&mut self, saved: Saved) {
        let (def_l, def_c, def_h) = rgb_to_oklch([0x4C, 0x8D, 0xF6]);

        self.l = if saved.l.is_finite() {
            saved.l.clamp(0.0, 1.0)
        } else {
            def_l
        };
        self.h = if saved.h.is_finite() {
            saved.h.clamp(0.0, 360.0)
        } else {
            def_h
        };
        self.c = if saved.chroma.is_finite() {
            saved.chroma.clamp(0.0, C_MAX)
        } else {
            def_c
        };

        self.recent = saved.recent.into_iter().take(MAX_RECENT).collect();
        self.pinned = saved.pinned;
        self.csp_sync = saved.csp_sync;
        self.active_tab = tab_from_u8(saved.tab);
        self.compact = saved.compact;
        self.hex_input = self.current_hex();
    }

    fn current_rgb(&self) -> [u8; 3] {
        oklch_to_rgb(self.l, self.c, self.h)
    }

    fn current_hex(&self) -> String {
        rgb_to_hex(self.current_rgb())
    }

    fn apply_rgb(&mut self, rgb: [u8; 3]) {
        let (l, c, h) = rgb_to_oklch(rgb);
        self.l = l;
        self.c = c;
        self.h = h;
    }

    fn set_lightness(&mut self, l: f32) {
        if l.is_finite() {
            self.l = l.clamp(0.0, 1.0);
        }
    }

    fn set_chroma(&mut self, c: f32) {
        if c.is_finite() {
            self.c = c.clamp(0.0, C_MAX);
        }
    }

    fn set_hue(&mut self, h: f32) {
        if h.is_finite() {
            // 360 and 0 are the same hue; keeping 360 lets the thumb rest at the right end.
            self.h = h.clamp(0.0, 360.0);
        }
    }

    fn remember(&mut self, rgb: [u8; 3]) {
        self.recent.retain(|c| *c != rgb);
        self.recent.insert(0, rgb);
        self.recent.truncate(MAX_RECENT);
    }

    fn copy_current(&mut self, ctx: &egui::Context) {
        let hex = self.current_hex();
        let ok = platform::copy_text(&hex);
        if ok {
            self.remember(self.current_rgb());
        }
        let until = Instant::now() + Duration::from_millis(1400);
        self.copy_feedback = Some(CopyFeedback { ok, until });
        ctx.request_repaint_after(Duration::from_millis(1400));
    }

    fn start_pick(&mut self, ctx: &egui::Context) {
        if self.picking {
            return;
        }
        self.picking = true;
        blur_hex(ctx);

        // Do not use `Visible(false)`: winit stops delivering redraws to hidden
        // windows, so the event that ends the pick would never be processed.
        // Instead park the window off-screen and make it click-through, which
        // keeps the event loop alive.
        let current = ctx.input(|input| input.viewport().outer_rect.map(|rect| rect.min));
        self.pick_restore_pos = Some(current.unwrap_or(Pos2::new(0.0, 0.0)));
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(true));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(OFFSCREEN_POS));
        ctx.request_repaint();

        platform::spawn_picker(self.event_tx.clone(), ctx.clone());
    }

    fn restore_after_pick(&mut self, ctx: &egui::Context) {
        if let Some(pos) = self.pick_restore_pos.take() {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
        }
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                PlatformEvent::HotkeyRegistered(registered) => {
                    self.hotkey_ready = registered;
                }
                PlatformEvent::Hotkey => {
                    if !self.picking {
                        self.start_pick(ctx);
                    }
                }
                PlatformEvent::Picked(result) => {
                    self.picking = false;
                    self.restore_after_pick(ctx);

                    if let Some(rgb) = result {
                        blur_hex(ctx);
                        self.apply_rgb(rgb);
                        self.hex_input = self.current_hex();
                        self.copy_current(ctx);
                    }
                }
            }
        }
    }

    fn drain_csp_status(&mut self) {
        while let Ok(event) = self.csp_rx.try_recv() {
            match event {
                CspEvent::Status(status) => {
                    if self.csp_status != status {
                        self.csp_status = status;
                        self.last_pushed_rgb = None;
                        self.csp_awaiting = None;
                        self.csp_awaiting_until = None;
                    }
                }
                CspEvent::Color(rgb) => self.apply_csp_color(rgb),
            }
        }
    }

    fn apply_csp_color(&mut self, rgb: [u8; 3]) {
        if !self.csp_sync {
            return;
        }
        if let Some(expected) = self.csp_awaiting {
            let echoed = rgb.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1);
            if echoed {
                self.csp_awaiting = None;
                self.csp_awaiting_until = None;
                return;
            }
            if self
                .csp_awaiting_until
                .is_some_and(|until| Instant::now() < until)
            {
                // A poll from before our own push finished: do not undo the edit.
                return;
            }
            self.csp_awaiting = None;
            self.csp_awaiting_until = None;
        }
        if rgb == self.current_rgb() {
            self.last_pushed_rgb = Some(rgb);
            return;
        }
        self.apply_rgb(rgb);
        self.last_pushed_rgb = Some(rgb);
    }

    fn push_color_to_csp(&mut self) {
        if self.csp_status == CspStatus::Connected && self.csp_sync {
            let rgb = self.current_rgb();
            if self.last_pushed_rgb != Some(rgb) {
                if self.csp_tx.send(CspCommand::SetColor(rgb)).is_ok() {
                    self.last_pushed_rgb = Some(rgb);
                    self.csp_awaiting = Some(rgb);
                    self.csp_awaiting_until = Some(Instant::now() + Duration::from_secs(2));
                }
            }
        } else {
            self.last_pushed_rgb = None;
            self.csp_awaiting = None;
            self.csp_awaiting_until = None;
        }
    }

    fn recent_rows(&self) -> usize {
        if self.recent.is_empty() {
            0
        } else {
            self.recent.len().div_ceil(RECENT_COLS).min(2)
        }
    }

    fn full_card_height(&self) -> f32 {
        let rows = self.recent_rows();
        let recent_extra = if rows == 0 {
            0.0
        } else {
            GAP_M
                + RECENT_LABEL_H
                + RECENT_LABEL_GAP
                + rows as f32 * RECENT_CHIP
                + (rows as f32 - 1.0) * RECENT_GAP
        };
        CARD_H_BASE + recent_extra
    }

    fn desired_window_size(&self) -> Vec2 {
        if self.compact {
            COMPACT_WINDOW_SIZE
        } else {
            Vec2::new(
                WINDOW_W,
                self.full_card_height() + SHADOW_TOP + SHADOW_BOTTOM,
            )
        }
    }

    fn window_level(&self) -> WindowLevel {
        // Compact mode is meant to sit over the CSP workspace, so keep it above.
        if self.compact || self.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }
    }

    fn set_compact(&mut self, ctx: &egui::Context, compact: bool) {
        if self.compact == compact {
            return;
        }
        blur_hex(ctx);
        self.compact = compact;
        let desired = self.desired_window_size();
        self.last_fit_size = Some(desired);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(self.window_level()));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(desired));
        if let Some([x, y]) = platform::fit_window_position(
            self.window_handle,
            [desired.x, desired.y],
            ctx.pixels_per_point(),
        ) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));
        }
        ctx.request_repaint();
    }

    fn begin_window_drag(&mut self, ctx: &egui::Context) {
        let Some(outer) = ctx.input(|input| input.viewport().outer_rect.map(|rect| rect.min))
        else {
            return;
        };
        let touch = ctx.input(|input| input.any_touches());
        let ppp = ctx.pixels_per_point();
        // Anchor at the original press so crossing egui's drag threshold does not
        // leave a gap between the pointer and the window.
        let press_origin = ctx.input(|input| input.pointer.press_origin());

        let absolute_pen = touch
            && platform::tracked_press_position().is_some()
            && platform::tracked_pointer_position().is_some();
        let (grab_offset, last_target) = if absolute_pen {
            let press = platform::tracked_press_position().unwrap_or([0.0, 0.0]);
            let win = platform::window_outer_position(self.window_handle)
                .unwrap_or([outer.x * ppp, outer.y * ppp]);
            (
                Vec2::new(press[0] - win[0], press[1] - win[1]),
                Pos2::new(win[0], win[1]),
            )
        } else if touch {
            let Some(origin) =
                press_origin.or_else(|| ctx.input(|input| input.pointer.latest_pos()))
            else {
                return;
            };
            (origin.to_vec2(), outer)
        } else {
            let cursor = platform::cursor_position().map(|[x, y]| Pos2::new(x / ppp, y / ppp));
            let Some(cursor) =
                cursor.or_else(|| press_origin.map(|origin| outer + origin.to_vec2()))
            else {
                return;
            };
            (
                press_origin
                    .map(|origin| origin.to_vec2())
                    .unwrap_or(cursor - outer),
                outer,
            )
        };
        self.window_drag = Some(WindowDrag {
            grab_offset,
            last_target,
            touch,
            absolute_pen,
        });
    }

    /// Moves the window with the cursor instead of using the OS modal move loop.
    /// The modal loop can latch on pen/touch input and leave winit unable to drag again.
    fn drag_window_to_cursor(&mut self, ctx: &egui::Context) {
        let Some(mut drag) = self.window_drag else {
            return;
        };
        let primary_down = ctx.input(|input| input.pointer.primary_down());

        if drag.touch {
            if drag.absolute_pen {
                if let Some([px, py]) = platform::tracked_pointer_position() {
                    let tx = (px - drag.grab_offset.x).round();
                    let ty = (py - drag.grab_offset.y).round();
                    if tx != drag.last_target.x || ty != drag.last_target.y {
                        drag.last_target = Pos2::new(tx, ty);
                        if !platform::move_window_to(self.window_handle, tx, ty) {
                            let ppp = ctx.pixels_per_point();
                            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
                                tx / ppp,
                                ty / ppp,
                            )));
                        }
                        ctx.request_repaint();
                    }
                }
                self.window_drag = primary_down.then_some(drag);
                return;
            }

            let (moved, pointer, outer) = ctx.input(|input| {
                let moved = input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerMoved(_)));
                (
                    moved,
                    input.pointer.latest_pos(),
                    input.viewport().outer_rect.map(|rect| rect.min),
                )
            });
            // Only react to new pointer movement: after the window moves, the last
            // local pointer position is stale until the next touch/pen event.
            if moved {
                if let (Some(pointer), Some(outer)) = (pointer, outer) {
                    let target = outer + (pointer.to_vec2() - drag.grab_offset);
                    if (target.x - drag.last_target.x).abs() >= 0.5
                        || (target.y - drag.last_target.y).abs() >= 0.5
                    {
                        drag.last_target = target;
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target));
                        ctx.request_repaint();
                    }
                }
            }
            self.window_drag = primary_down.then_some(drag);
            return;
        }

        let ppp = ctx.pixels_per_point();
        let cursor = platform::cursor_position()
            .map(|[x, y]| Pos2::new(x / ppp, y / ppp))
            .or_else(|| {
                let outer = ctx.input(|input| input.viewport().outer_rect)?.min;
                let pointer = ctx.input(|input| input.pointer.latest_pos())?;
                Some(outer + pointer.to_vec2())
            });
        let Some(cursor) = cursor else {
            if !primary_down {
                self.window_drag = None;
            }
            return;
        };

        let target = Pos2::new(cursor.x - drag.grab_offset.x, cursor.y - drag.grab_offset.y);
        if (target.x - drag.last_target.x).abs() >= 0.5
            || (target.y - drag.last_target.y).abs() >= 0.5
        {
            drag.last_target = target;
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target));
            ctx.request_repaint();
        }
        // Apply the final position on the release frame, then stop tracking.
        if primary_down {
            self.window_drag = Some(drag);
        } else {
            self.window_drag = None;
        }
    }

    fn fit_window_to_work_area(&mut self, ctx: &egui::Context, desired: Vec2) {
        if let Some([x, y]) = platform::fit_window_position(
            self.window_handle,
            [desired.x, desired.y],
            ctx.pixels_per_point(),
        ) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));
        }
    }

    fn draw(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let full = ui.max_rect();
        let origin = full.min;
        let card_size = if self.compact {
            Vec2::new(COMPACT_CARD_W, COMPACT_CARD_H)
        } else {
            Vec2::new(CARD_W, self.full_card_height())
        };
        let card_rect = Rect::from_min_size(
            Pos2::new(origin.x + SHADOW_X, origin.y + SHADOW_TOP),
            card_size,
        );
        let left = card_rect.left() + PAD_X;
        let right = card_rect.right() - PAD_X;
        let top = card_rect.top() + PAD_TOP;

        let painter = ui.painter().clone();

        // Soft drop shadow instead of an outline.
        let shadow = Shadow {
            offset: [0, 8],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(150),
        };
        painter.add(shadow.as_shape(card_rect, RADIUS));
        painter.rect_filled(card_rect, RADIUS, BG);

        if self.compact {
            self.draw_compact(ui, ctx, card_rect);
            return;
        }

        // ---- Header -------------------------------------------------------
        let header_y = top + HEADER_H * 0.5;
        painter.text(
            Pos2::new(left, header_y),
            Align2::LEFT_CENTER,
            "OKLab Picker",
            font_semibold(15.0),
            TEXT,
        );

        let btn = 28.0;
        let close_rect = Rect::from_min_size(
            Pos2::new(right - btn, header_y - btn * 0.5),
            Vec2::new(btn, btn),
        );
        let pin_rect = Rect::from_min_size(
            Pos2::new(close_rect.left() - 4.0 - btn, close_rect.top()),
            Vec2::new(btn, btn),
        );
        let compact_rect = Rect::from_min_size(
            Pos2::new(pin_rect.left() - 2.0 - btn, pin_rect.top()),
            Vec2::new(btn, btn),
        );

        // Drag only the empty part of the title bar so buttons stay clickable.
        let drag_rect = Rect::from_min_max(
            Pos2::new(left - 4.0, top - 2.0),
            Pos2::new(compact_rect.left() - 8.0, top + HEADER_H + 2.0),
        );
        let drag = ui.interact(drag_rect, Id::new("title_drag"), Sense::drag());
        if drag.hovered() || drag.dragged() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        if drag.drag_started() {
            blur_hex(ctx);
            self.begin_window_drag(ctx);
        }

        // Compact overlay toggle.
        let compact_button = ui.interact(compact_rect, Id::new("compact_button"), Sense::click());
        let compact_hovered = compact_button.hovered();
        let compact_pressed = compact_button.is_pointer_button_down_on();
        if compact_hovered || compact_pressed {
            painter.rect_filled(
                compact_rect,
                RADIUS,
                if compact_pressed {
                    SURFACE_PRESSED
                } else {
                    SURFACE
                },
            );
        }
        if compact_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_size_arrows(
            &painter,
            compact_rect.center(),
            if compact_hovered { TEXT } else { TEXT_MUTED },
            false,
        );
        if compact_button.clicked() {
            self.set_compact(ctx, true);
            return;
        }
        let _ = compact_button.on_hover_text("Compact overlay (wheel + pick only)");

        // Pin toggle.
        let pin = ui.interact(pin_rect, Id::new("pin_button"), Sense::click());
        let pin_hovered = pin.hovered();
        let pin_pressed = pin.is_pointer_button_down_on();
        let pin_fill = if pin_pressed {
            SURFACE_PRESSED
        } else if pin_hovered {
            SURFACE
        } else {
            BG
        };
        if pin_hovered || pin_pressed {
            painter.rect_filled(pin_rect, RADIUS, pin_fill);
        }
        if pin_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_pin(
            &painter,
            pin_rect.center(),
            if self.pinned { ACCENT_ICON } else { TEXT_MUTED },
            pin_fill,
        );
        if pin.clicked() {
            blur_hex(ctx);
            self.pinned = !self.pinned;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(self.window_level()));
        }
        let _ = pin.on_hover_text(if self.pinned {
            "Unpin from top"
        } else {
            "Keep on top"
        });

        // Close.
        let close = ui.interact(close_rect, Id::new("close_button"), Sense::click());
        let close_hovered = close.hovered();
        let close_pressed = close.is_pointer_button_down_on();
        if close_hovered || close_pressed {
            painter.rect_filled(
                close_rect,
                RADIUS,
                if close_pressed {
                    SURFACE_PRESSED
                } else {
                    SURFACE
                },
            );
        }
        if close_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_close(
            &painter,
            close_rect.center(),
            if close_hovered { TEXT } else { TEXT_MUTED },
        );
        if close.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let _ = close.on_hover_text("Close");

        // ---- Tabs ---------------------------------------------------------
        let tabs_rect =
            Rect::from_min_size(Pos2::new(left, top + Y_TABS), Vec2::new(CONTENT_W, TABS_H));
        painter.rect_filled(tabs_rect, RADIUS, SURFACE);
        let segment_w = CONTENT_W / 3.0;
        for (index, tab) in Tab::ALL.iter().enumerate() {
            let segment = Rect::from_min_size(
                Pos2::new(tabs_rect.left() + index as f32 * segment_w, tabs_rect.top()),
                Vec2::new(segment_w, TABS_H),
            );
            let response = ui.interact(segment, Id::new(("tab", index)), Sense::click());
            let active = self.active_tab == *tab;
            let hovered = response.hovered();

            if active {
                painter.rect_filled(segment.shrink(2.0), RADIUS, TAB_ACTIVE);
            } else if hovered {
                painter.rect_filled(segment.shrink(2.0), RADIUS, TAB_HOVER);
            }

            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }

            let text_color = if active {
                TEXT
            } else if hovered {
                TEXT_SOFT
            } else {
                TEXT_MUTED
            };
            let font = if active {
                font_semibold(13.0)
            } else {
                font_regular(13.0)
            };
            painter.text(
                segment.center(),
                Align2::CENTER_CENTER,
                tab.label(),
                font,
                text_color,
            );

            if *tab == Tab::Csp && self.csp_status != CspStatus::Disconnected {
                painter.circle_filled(
                    Pos2::new(segment.center().x - 21.0, segment.center().y),
                    2.6,
                    csp_dot_color(&self.csp_status),
                );
            }

            if response.clicked() && !active {
                blur_hex(ctx);
                self.active_tab = *tab;
            }
        }

        // ---- Swatch -------------------------------------------------------
        let swatch_rect = Rect::from_min_size(
            Pos2::new(left, top + Y_SWATCH),
            Vec2::new(CONTENT_W, SWATCH_H),
        );
        let rgb = self.current_rgb();
        painter.rect_filled(
            swatch_rect,
            RADIUS,
            Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
        );

        let swatch = ui.interact(swatch_rect, Id::new("swatch"), Sense::click());
        if swatch.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if swatch.clicked() {
            blur_hex(ctx);
            self.copy_current(ctx);
        }
        let _ = swatch.on_hover_text("Click to copy");

        // ---- Hex field + Copy button -------------------------------------
        let copy_rect = Rect::from_min_size(
            Pos2::new(right - COPY_W, top + Y_HEX),
            Vec2::new(COPY_W, HEX_H),
        );
        let hex_rect = Rect::from_min_max(
            Pos2::new(left, top + Y_HEX),
            Pos2::new(copy_rect.left() - 8.0, top + Y_HEX + HEX_H),
        );
        self.draw_hex_field(ui, hex_rect, ctx);

        let copy = ui.interact(copy_rect, Id::new("copy_button"), Sense::click());
        let copy_hovered = copy.hovered();
        let copy_pressed = copy.is_pointer_button_down_on();
        draw_secondary_button(&painter, copy_rect, copy_hovered, copy_pressed);
        if copy_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        let (copy_label, copy_color) = match self.copy_feedback {
            Some(CopyFeedback { ok: true, .. }) => ("Copied", SUCCESS),
            Some(CopyFeedback { ok: false, .. }) => ("Copy failed", DANGER),
            None => ("Copy", TEXT),
        };
        painter.text(
            copy_rect.center(),
            Align2::CENTER_CENTER,
            copy_label,
            font_semibold(13.0),
            copy_color,
        );
        if copy.clicked() {
            blur_hex(ctx);
            self.copy_current(ctx);
        }
        let _ = copy.on_hover_text("Copy hex (Ctrl+C)");

        // ---- Pick button --------------------------------------------------
        let pick_rect =
            Rect::from_min_size(Pos2::new(left, top + Y_PICK), Vec2::new(CONTENT_W, PICK_H));
        self.draw_pick_button(ui, ctx, &painter, pick_rect, true);

        // ---- Tab body -----------------------------------------------------
        let body_top = top + Y_BODY;
        match self.active_tab {
            Tab::OKLab => self.draw_oklab_body(ui, ctx, left, body_top),
            Tab::Wheel => self.draw_wheel_body(ui, ctx, left, body_top),
            Tab::Csp => self.draw_csp_body(ui, ctx, left, right, body_top),
        }

        // ---- Recent colors ------------------------------------------------
        self.draw_recent_grid(ui, ctx, &painter, left, top);
    }

    fn draw_pick_button(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        painter: &egui::Painter,
        pick_rect: Rect,
        show_hotkey: bool,
    ) {
        let pick = ui.interact(pick_rect, Id::new("pick_button"), Sense::click());
        let pick_hovered = pick.hovered();
        let pick_pressed = pick.is_pointer_button_down_on();
        let pick_fill = if pick_pressed {
            ACCENT_PRESSED
        } else if pick_hovered {
            ACCENT_HOVER
        } else {
            ACCENT
        };
        painter.rect_filled(pick_rect, RADIUS, pick_fill);

        let text_left = if pick_rect.width() >= CONTENT_W - 0.5 {
            draw_crosshair(
                painter,
                Pos2::new(pick_rect.left() + 19.0, pick_rect.center().y),
                Color32::WHITE,
            );
            pick_rect.left() + 36.0
        } else {
            // Compact card: center the icon and label together.
            let label_width = 98.0;
            let group_left = pick_rect.center().x - (22.0 + label_width) * 0.5;
            draw_crosshair(
                painter,
                Pos2::new(group_left + 6.0, pick_rect.center().y),
                Color32::WHITE,
            );
            group_left + 22.0
        };
        painter.text(
            Pos2::new(text_left, pick_rect.center().y),
            Align2::LEFT_CENTER,
            "Pick from screen",
            font_semibold(13.0),
            Color32::WHITE,
        );
        if show_hotkey && self.hotkey_ready {
            painter.text(
                Pos2::new(pick_rect.right() - 14.0, pick_rect.center().y),
                Align2::RIGHT_CENTER,
                HOTKEY_HINT,
                font_regular(12.0),
                Color32::from_white_alpha(205),
            );
        }
        if pick_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if pick.clicked() {
            self.start_pick(ctx);
        }
        let pick_tooltip = if show_hotkey && self.hotkey_ready {
            "Pick a pixel anywhere on screen. The hex is copied automatically. Right-click or Esc cancels. Shortcut: Ctrl+Alt+C"
        } else {
            "Pick a pixel anywhere on screen. The hex is copied automatically. Right-click or Esc cancels."
        };
        let _ = pick.on_hover_text(pick_tooltip);
    }

    fn draw_compact(&mut self, ui: &mut Ui, ctx: &egui::Context, card_rect: Rect) {
        let painter = ui.painter().clone();
        let left = card_rect.left() + PAD_X;
        let center = Pos2::new(
            card_rect.center().x,
            card_rect.top() + PAD_TOP + WHEEL_AREA * 0.5,
        );
        let square = Rect::from_center_size(center, Vec2::splat(WHEEL_SQUARE));
        let press_on_wheel = ctx.input(|input| {
            input.pointer.press_origin().is_some_and(|pos| {
                if square.contains(pos) {
                    return true;
                }
                let radius = (pos - center).length();
                (WHEEL_R_INNER - 3.0..=WHEEL_R_OUTER + 5.0).contains(&radius)
            })
        });

        // Drag the compact card from its background or the empty wheel corners.
        let drag = ui.interact(card_rect, Id::new("compact_drag"), Sense::drag());
        if drag.hovered() || drag.dragged() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        if drag.drag_started() && !press_on_wheel {
            blur_hex(ctx);
            self.begin_window_drag(ctx);
        }

        self.draw_wheel_at(ui, ctx, center, true);

        let pick_rect = Rect::from_min_size(
            Pos2::new(left, card_rect.top() + PAD_TOP + WHEEL_AREA + GAP_S),
            Vec2::new(WHEEL_AREA, PICK_H),
        );
        self.draw_pick_button(ui, ctx, &painter, pick_rect, false);

        // Quiet controls in the empty card corner outside the hue ring.
        let btn = 24.0;
        let close_rect = Rect::from_min_size(
            Pos2::new(card_rect.right() - 8.0 - btn, card_rect.top() + 6.0),
            Vec2::splat(btn),
        );
        let expand_rect = Rect::from_min_size(
            Pos2::new(close_rect.left() - 2.0 - btn, close_rect.top()),
            Vec2::splat(btn),
        );

        let expand = ui.interact(expand_rect, Id::new("compact_expand"), Sense::click());
        let expand_hovered = expand.hovered();
        let expand_pressed = expand.is_pointer_button_down_on();
        if expand_hovered || expand_pressed {
            painter.rect_filled(
                expand_rect,
                RADIUS,
                if expand_pressed {
                    SURFACE_PRESSED
                } else {
                    SURFACE
                },
            );
        }
        if expand_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_size_arrows(
            &painter,
            expand_rect.center(),
            if expand_hovered { TEXT } else { TEXT_MUTED },
            true,
        );
        if expand.clicked() {
            self.set_compact(ctx, false);
            return;
        }
        let _ = expand.on_hover_text("Back to full picker");

        let close = ui.interact(close_rect, Id::new("close_button"), Sense::click());
        let close_hovered = close.hovered();
        let close_pressed = close.is_pointer_button_down_on();
        if close_hovered || close_pressed {
            painter.rect_filled(
                close_rect,
                RADIUS,
                if close_pressed {
                    SURFACE_PRESSED
                } else {
                    SURFACE
                },
            );
        }
        if close_hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        draw_close(
            &painter,
            close_rect.center(),
            if close_hovered { TEXT } else { TEXT_MUTED },
        );
        if close.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let _ = close.on_hover_text("Close");
    }

    fn draw_oklab_body(&mut self, ui: &mut Ui, ctx: &egui::Context, left: f32, body_top: f32) {
        let (l, c, h) = (self.l, self.c, self.h);
        let mut y = body_top;

        let lightness_text = format!("{:.0}%", l * 100.0);
        if let Some(f) = gradient_slider_row(
            ui,
            Rect::from_min_size(Pos2::new(left, y), Vec2::new(CONTENT_W, SLIDER_BLOCK_H)),
            Id::new("slider_lightness"),
            "Lightness",
            &lightness_text,
            l,
            |t| color32(oklch_to_rgb(t, c, h)),
        ) {
            blur_hex(ctx);
            self.set_lightness(f);
        }
        y += SLIDER_BLOCK_H;

        let chroma_text = format!("{:.3}", c);
        if let Some(f) = gradient_slider_row(
            ui,
            Rect::from_min_size(Pos2::new(left, y), Vec2::new(CONTENT_W, SLIDER_BLOCK_H)),
            Id::new("slider_chroma"),
            "Chroma",
            &chroma_text,
            c / C_MAX,
            |t| color32(oklch_to_rgb(l, t * C_MAX, h)),
        ) {
            blur_hex(ctx);
            self.set_chroma(f * C_MAX);
        }
        y += SLIDER_BLOCK_H;

        let hue_text = format!("{:.0}°", h.round());
        if let Some(f) = gradient_slider_row(
            ui,
            Rect::from_min_size(Pos2::new(left, y), Vec2::new(CONTENT_W, SLIDER_BLOCK_H)),
            Id::new("slider_hue"),
            "Hue",
            &hue_text,
            h / 360.0,
            // Keep the hue rail legible even when the current color is gray or very dark.
            |t| color32(oklch_to_rgb(0.68, 0.19, t * 360.0)),
        ) {
            blur_hex(ctx);
            self.set_hue(f * 360.0);
        }

        draw_oklab_readout(ui.painter(), left, body_top + 150.0 + OKLAB_H * 0.5, self);
    }

    fn draw_wheel_body(&mut self, ui: &mut Ui, ctx: &egui::Context, left: f32, body_top: f32) {
        let center = Pos2::new(left + CONTENT_W * 0.5, body_top + BODY_H * 0.5);
        self.draw_wheel_at(ui, ctx, center, false);
    }

    fn draw_wheel_at(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        center: Pos2,
        drag_background: bool,
    ) {
        let square = Rect::from_center_size(center, Vec2::splat(WHEEL_SQUARE));
        let wheel_rect = Rect::from_center_size(center, Vec2::splat(WHEEL_AREA));

        #[derive(Clone, Copy, PartialEq)]
        enum WheelPart {
            Ring,
            Square,
        }

        let part_at = |pos: Pos2| -> Option<WheelPart> {
            if square.contains(pos) {
                return Some(WheelPart::Square);
            }
            let radius = (pos - center).length();
            if (WHEEL_R_INNER - 3.0..=WHEEL_R_OUTER + 5.0).contains(&radius) {
                Some(WheelPart::Ring)
            } else {
                None
            }
        };

        let response = ui.interact(wheel_rect, Id::new("color_wheel"), Sense::click_and_drag());
        if response.hovered() {
            if ctx.pointer_hover_pos().and_then(part_at).is_some() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            } else if drag_background {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }
        }

        if drag_background && response.drag_started() {
            let press_origin = ctx.input(|input| input.pointer.press_origin());
            if press_origin.is_some_and(|origin| part_at(origin).is_none()) {
                blur_hex(ctx);
                self.begin_window_drag(ctx);
            }
        }

        if response.dragged() || response.clicked() {
            let press_origin = ctx.input(|input| input.pointer.press_origin());
            let target = response.interact_pointer_pos();
            if let (Some(origin), Some(target)) = (press_origin.or(target), target) {
                if let Some(part) = part_at(origin) {
                    blur_hex(ctx);
                    match part {
                        WheelPart::Ring => {
                            let angle = (-(target.y - center.y))
                                .atan2(target.x - center.x)
                                .to_degrees();
                            let angle = if angle < 0.0 { angle + 360.0 } else { angle };
                            self.set_hue(angle);
                        }
                        WheelPart::Square => {
                            let xfrac =
                                ((target.x - square.left()) / square.width()).clamp(0.0, 1.0);
                            let yfrac =
                                ((target.y - square.top()) / square.height()).clamp(0.0, 1.0);
                            let lightness = 1.0 - yfrac;
                            let chroma = xfrac * max_chroma_srgb(lightness, self.h);
                            self.l = lightness;
                            self.c = chroma;
                        }
                    }
                }
            }
        }

        let painter = ui.painter().clone();
        draw_color_wheel(&painter, center, self.l, self.c, self.h);
    }

    fn draw_csp_body(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        left: f32,
        right: f32,
        body_top: f32,
    ) {
        let painter = ui.painter().clone();
        let status = self.csp_status.clone();
        let (title, subtitle) = csp_status_copy(&status);

        // Status title with dot.
        let title_y = body_top + 12.0;
        painter.circle_filled(Pos2::new(left + 4.0, title_y), 4.0, csp_dot_color(&status));
        painter.text(
            Pos2::new(left + 16.0, title_y),
            Align2::LEFT_CENTER,
            title,
            font_semibold(14.0),
            TEXT,
        );

        // Wrapped description.
        let subtitle_galley = painter.layout(subtitle, font_regular(12.0), TEXT_MUTED, CONTENT_W);
        painter.galley(
            Pos2::new(left, body_top + 28.0),
            subtitle_galley,
            TEXT_MUTED,
        );

        // Sync toggle.
        let toggle_cy = body_top + 98.0;
        painter.text(
            Pos2::new(left, toggle_cy),
            Align2::LEFT_CENTER,
            "Sync color with CSP",
            font_regular(13.0),
            TEXT_SOFT,
        );
        let toggle_rect = Rect::from_min_size(
            Pos2::new(right - 38.0, toggle_cy - 11.0),
            Vec2::new(38.0, 22.0),
        );
        let toggle = ui.interact(
            toggle_rect.expand(6.0),
            Id::new("csp_sync_toggle"),
            Sense::click(),
        );
        if toggle.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if toggle.clicked() {
            self.csp_sync = !self.csp_sync;
            self.last_pushed_rgb = None;
            self.csp_awaiting = None;
            self.csp_awaiting_until = None;
        }
        painter.rect_filled(
            toggle_rect,
            11.0,
            if self.csp_sync { ACCENT } else { TRACK },
        );
        let knob_x = if self.csp_sync {
            toggle_rect.right() - 11.0
        } else {
            toggle_rect.left() + 11.0
        };
        painter.circle_filled(
            Pos2::new(knob_x, toggle_cy + 1.0),
            8.5,
            Color32::from_black_alpha(45),
        );
        painter.circle_filled(Pos2::new(knob_x, toggle_cy), 8.0, Color32::WHITE);
        let _ =
            toggle.on_hover_text("Keep colors in sync between this picker and Clip Studio Paint");

        // Action button.
        let button_rect = Rect::from_min_size(
            Pos2::new(left, body_top + 124.0),
            Vec2::new(CONTENT_W, 36.0),
        );
        let (label, primary, enabled) = match &status {
            CspStatus::Disconnected | CspStatus::Error(_) => ("Connect to CSP", true, true),
            CspStatus::Scanning => ("Cancel", false, true),
            CspStatus::Connecting => ("Connecting…", false, false),
            CspStatus::Connected => ("Disconnect", false, true),
        };
        let button = ui.interact(
            button_rect,
            Id::new("csp_action"),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let hovered = enabled && button.hovered();
        let pressed = enabled && button.is_pointer_button_down_on();
        let fill = if !enabled {
            SURFACE
        } else if primary {
            if pressed {
                ACCENT_PRESSED
            } else if hovered {
                ACCENT_HOVER
            } else {
                ACCENT
            }
        } else if pressed {
            SURFACE_PRESSED
        } else if hovered {
            SURFACE_HOVER
        } else {
            SURFACE
        };
        painter.rect_filled(button_rect, RADIUS, fill);
        if hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        painter.text(
            button_rect.center(),
            Align2::CENTER_CENTER,
            label,
            font_semibold(13.0),
            if enabled {
                if primary {
                    Color32::WHITE
                } else {
                    TEXT
                }
            } else {
                TEXT_MUTED
            },
        );
        if enabled && button.clicked() {
            let command = match &status {
                CspStatus::Disconnected | CspStatus::Error(_) => CspCommand::Pair,
                CspStatus::Scanning => CspCommand::CancelScan,
                CspStatus::Connected => CspCommand::Disconnect,
                CspStatus::Connecting => unreachable!(),
            };
            self.last_pushed_rgb = None;
            let _ = self.csp_tx.send(command);
        }
        let _ = button.on_hover_text(match &status {
            CspStatus::Connected => "Close the current CSP Companion connection",
            CspStatus::Scanning => "Stop looking for the QR code",
            _ => "Scan CSP's Companion Mode QR code and pair",
        });
    }

    fn draw_recent_grid(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        painter: &egui::Painter,
        left: f32,
        top: f32,
    ) {
        if self.recent.is_empty() {
            return;
        }

        let ry = top + Y_RECENT;
        painter.text(
            Pos2::new(left, ry + RECENT_LABEL_H * 0.5),
            Align2::LEFT_CENTER,
            "Recent",
            font_regular(13.0),
            TEXT_MUTED,
        );

        let chips_y = ry + RECENT_LABEL_H + RECENT_LABEL_GAP;
        let chip_w = (CONTENT_W - (RECENT_COLS as f32 - 1.0) * RECENT_GAP) / RECENT_COLS as f32;

        let mut clicked: Option<[u8; 3]> = None;
        for (index, color) in self.recent.iter().copied().enumerate().take(MAX_RECENT) {
            let row = index / RECENT_COLS;
            let col = index % RECENT_COLS;
            let chip_rect = Rect::from_min_size(
                Pos2::new(
                    left + col as f32 * (chip_w + RECENT_GAP),
                    chips_y + row as f32 * (RECENT_CHIP + RECENT_GAP),
                ),
                Vec2::new(chip_w, RECENT_CHIP),
            );
            let chip = ui.interact(chip_rect, Id::new(("recent_chip", index)), Sense::click());
            let hovered = chip.hovered();
            if hovered || chip.is_pointer_button_down_on() {
                painter.rect_filled(chip_rect.expand(2.0), RADIUS, Color32::from_white_alpha(26));
            }
            painter.rect_filled(
                chip_rect,
                RADIUS,
                Color32::from_rgb(color[0], color[1], color[2]),
            );
            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if chip.clicked() {
                clicked = Some(color);
            }
            let _ = chip.on_hover_text(format!("{} · click to use and copy", rgb_to_hex(color)));
        }

        if let Some(color) = clicked {
            blur_hex(ctx);
            self.apply_rgb(color);
            self.copy_current(ctx);
        }
    }

    fn draw_hex_field(&mut self, ui: &mut Ui, rect: Rect, ctx: &egui::Context) {
        let focused = ctx.memory(|memory| memory.has_focus(hex_id()));
        let hovered = ctx
            .pointer_hover_pos()
            .is_some_and(|pointer| rect.contains(pointer));
        let fill = if focused {
            SURFACE_HOVER
        } else if hovered {
            Color32::from_rgb(0x2D, 0x2F, 0x35)
        } else {
            SURFACE
        };
        ui.painter().rect_filled(rect, RADIUS, fill);

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(egui::Align::Min)),
        );
        let response = child.add(
            egui::TextEdit::singleline(&mut self.hex_input)
                .id(hex_id())
                .frame(false)
                .margin(Margin::symmetric(12, 8))
                .font(font_semibold(15.0))
                .text_color(TEXT)
                .desired_width(f32::INFINITY),
        );

        if response.changed() {
            if let Some(rgb) = parse_hex(&self.hex_input) {
                self.apply_rgb(rgb);
            }
        }

        if response.gained_focus() {
            // Select the whole value so typing a new hex replaces it immediately.
            if let Some(mut state) = egui::TextEdit::load_state(ctx, hex_id()) {
                let len = self.hex_input.chars().count();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(len),
                    )));
                egui::TextEdit::store_state(ctx, hex_id(), state);
            }
        }

        if response.lost_focus() {
            self.hex_input = self.current_hex();
        }

        if response.has_focus() {
            let enter = ctx.input(|input| input.key_pressed(Key::Enter));
            let escape = ctx.input(|input| input.key_pressed(Key::Escape));
            if escape {
                self.hex_input = self.current_hex();
                blur_hex(ctx);
            } else if enter {
                if let Some(rgb) = parse_hex(&self.hex_input) {
                    self.apply_rgb(rgb);
                }
                self.hex_input = self.current_hex();
                blur_hex(ctx);
            }
        }
    }
}

impl eframe::App for PickerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);
        self.drain_csp_status();

        // Clear expired copy feedback and schedule the repaint that clears it.
        if let Some(feedback) = &self.copy_feedback {
            let now = Instant::now();
            if now >= feedback.until {
                self.copy_feedback = None;
            } else {
                ctx.request_repaint_after(feedback.until.saturating_duration_since(now));
            }
        }

        // Keep the native window sized to the current card (grows when Recent appears).
        let desired = self.desired_window_size();
        let current = ctx.screen_rect().size();
        let size_changed = match self.last_fit_size {
            Some(last) => (last.x - desired.x).abs() > 0.5 || (last.y - desired.y).abs() > 0.5,
            None => true,
        };
        if (current.x - desired.x).abs() > 0.75 || (current.y - desired.y).abs() > 0.75 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(desired));
        }
        if size_changed {
            self.last_fit_size = Some(desired);
            self.fit_window_to_work_area(ctx, desired);
        }

        if !self.window_level_applied {
            self.window_level_applied = true;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(self.window_level()));
        }

        // The hex field is a projection of the color unless the user is editing it.
        if !ctx.memory(|memory| memory.has_focus(hex_id())) {
            self.hex_input = self.current_hex();
        }

        // Ctrl+C copies the current hex unless a text field owns the keyboard.
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::C))
        {
            self.copy_current(ctx);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                self.draw(ui, ctx);
            });

        self.drag_window_to_cursor(ctx);
        self.push_color_to_csp();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = Saved {
            l: self.l,
            chroma: self.c,
            h: self.h,
            recent: self.recent.clone(),
            pinned: self.pinned,
            csp_sync: self.csp_sync,
            tab: self.active_tab.index(),
            compact: self.compact,
        };
        eframe::set_value(storage, STATE_KEY, &saved);
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent so the painted drop shadow blends into whatever is behind.
        [0.0, 0.0, 0.0, 0.0]
    }
}

impl Drop for PickerApp {
    fn drop(&mut self) {
        self.hotkey_stop.store(true, Ordering::Relaxed);
        let _ = self.csp_tx.send(CspCommand::Shutdown);
    }
}

// ---------------------------------------------------------------------------
// Widgets and icons
// ---------------------------------------------------------------------------

fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn blur_hex(ctx: &egui::Context) {
    ctx.memory_mut(|memory| memory.surrender_focus(hex_id()));
}

fn draw_secondary_button(painter: &egui::Painter, rect: Rect, hovered: bool, pressed: bool) {
    let fill = if pressed {
        SURFACE_PRESSED
    } else if hovered {
        SURFACE_HOVER
    } else {
        SURFACE
    };
    painter.rect_filled(rect, RADIUS, fill);
}

fn draw_oklab_readout(painter: &egui::Painter, left: f32, cy: f32, app: &PickerApp) {
    let a = app.c * app.h.to_radians().cos();
    let b = app.c * app.h.to_radians().sin();
    let a = if a.abs() < 0.0005 { 0.0 } else { a };
    let b = if b.abs() < 0.0005 { 0.0 } else { b };
    painter.text(
        Pos2::new(left, cy),
        Align2::LEFT_CENTER,
        format!("OKLab   L {:.3}   a {:+.3}   b {:+.3}", app.l, a, b),
        font_regular(12.0),
        TEXT_MUTED,
    );
}

fn csp_dot_color(status: &CspStatus) -> Color32 {
    match status {
        CspStatus::Disconnected => TEXT_MUTED,
        CspStatus::Scanning | CspStatus::Connecting => ACCENT_ICON,
        CspStatus::Connected => SUCCESS,
        CspStatus::Error(_) => DANGER,
    }
}

fn csp_status_copy(status: &CspStatus) -> (&'static str, String) {
    match status {
        CspStatus::Disconnected => (
            "Not connected",
            "Open File → Connect to Smartphone in CSP, keep the QR code visible, then connect."
                .to_owned(),
        ),
        CspStatus::Scanning => (
            "Scanning for CSP",
            "Keep the Companion Mode QR code visible. Searching your screen…".to_owned(),
        ),
        CspStatus::Connecting => ("Connecting", "Pairing with Clip Studio Paint…".to_owned()),
        CspStatus::Connected => (
            "Connected",
            "Colors stay in sync in both directions with Clip Studio Paint.".to_owned(),
        ),
        CspStatus::Error(message) => ("Connection failed", message.clone()),
    }
}

fn draw_color_wheel(painter: &egui::Painter, center: Pos2, l: f32, c: f32, h: f32) {
    let square = Rect::from_center_size(center, Vec2::splat(WHEEL_SQUARE));

    // ---- Hue ring --------------------------------------------------------
    let segments = 96u32;
    let mut ring = egui::Mesh::default();
    for index in 0..=segments {
        let hue = index as f32 / segments as f32 * 360.0;
        let color = color32(oklch_to_rgb(0.68, 0.19, hue));
        let angle = hue.to_radians();
        let direction = Vec2::new(angle.cos(), -angle.sin());
        ring.colored_vertex(center + direction * WHEEL_R_OUTER, color);
        ring.colored_vertex(center + direction * WHEEL_R_INNER, color);
    }
    for index in 0..segments {
        let base = index * 2;
        ring.add_triangle(base, base + 2, base + 1);
        ring.add_triangle(base + 1, base + 2, base + 3);
    }
    painter.add(Shape::mesh(ring));

    // ---- Inner square: chroma (x) against lightness (y) ------------------
    // Each row runs from neutral to the sRGB gamut boundary for that lightness,
    // so the square reads like a normal saturation/value field.
    const COLS: usize = 28;
    const ROWS: usize = 28;
    let mut field = egui::Mesh::default();
    for iy in 0..=ROWS {
        let yfrac = iy as f32 / ROWS as f32;
        let row_l = 1.0 - yfrac;
        let row_max_chroma = max_chroma_srgb(row_l, h);
        for ix in 0..=COLS {
            let xfrac = ix as f32 / COLS as f32;
            let rgb = oklch_to_rgb(row_l, xfrac * row_max_chroma, h);
            field.colored_vertex(
                Pos2::new(
                    square.left() + xfrac * WHEEL_SQUARE,
                    square.top() + yfrac * WHEEL_SQUARE,
                ),
                color32(rgb),
            );
        }
    }
    let stride = (COLS + 1) as u32;
    for iy in 0..ROWS {
        for ix in 0..COLS {
            let index = (iy * (COLS + 1) + ix) as u32;
            field.add_triangle(index, index + 1, index + stride);
            field.add_triangle(index + 1, index + stride + 1, index + stride);
        }
    }
    painter.add(Shape::mesh(field));

    // ---- Hue marker ------------------------------------------------------
    let angle = h.to_radians();
    let direction = Vec2::new(angle.cos(), -angle.sin());
    let ring_knob = center + direction * ((WHEEL_R_OUTER + WHEEL_R_INNER) * 0.5);
    painter.circle_filled(
        Pos2::new(ring_knob.x, ring_knob.y + 1.5),
        9.5,
        Color32::from_black_alpha(65),
    );
    painter.circle_filled(ring_knob, 8.0, Color32::WHITE);
    painter.circle_filled(ring_knob, 5.2, color32(oklch_to_rgb(0.68, 0.19, h)));

    // ---- Chroma/lightness marker ----------------------------------------
    let max_chroma = max_chroma_srgb(l, h);
    let xfrac = if max_chroma > 1e-4 {
        (c / max_chroma).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let yfrac = (1.0 - l).clamp(0.0, 1.0);
    let point = Pos2::new(
        square.left() + xfrac * WHEEL_SQUARE,
        square.top() + yfrac * WHEEL_SQUARE,
    );
    painter.circle_filled(
        Pos2::new(point.x, point.y + 1.5),
        7.5,
        Color32::from_black_alpha(85),
    );
    painter.circle_filled(point, 6.0, Color32::WHITE);
    painter.circle_filled(point, 4.0, color32(oklch_to_rgb(l, c, h)));
}

/// Gradient rail slider (used in the OKLab tab).
fn gradient_slider_row(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    label: &str,
    value_text: &str,
    fraction: f32,
    color_at: impl Fn(f32) -> Color32,
) -> Option<f32> {
    let fraction = fraction.clamp(0.0, 1.0);
    let painter = ui.painter().clone();
    let cy = rect.top() + rect.height() * 0.5;

    painter.text(
        Pos2::new(rect.left(), cy),
        Align2::LEFT_CENTER,
        label,
        font_regular(13.0),
        TEXT_SOFT,
    );
    painter.text(
        Pos2::new(rect.right(), cy),
        Align2::RIGHT_CENTER,
        value_text,
        font_semibold(13.0),
        TEXT,
    );

    let track_left = rect.left() + 64.0;
    let track_right = rect.right() - 42.0;
    let track = Rect::from_min_max(
        Pos2::new(track_left, cy - 5.0),
        Pos2::new(track_right, cy + 5.0),
    );
    let thumb_r = 7.5;
    let thumb_min = track.left() + 6.5;
    let thumb_max = track.right() - 6.5;
    let hit = Rect::from_min_max(
        Pos2::new(track.left() - 10.0, cy - 16.0),
        Pos2::new(track.right() + 10.0, cy + 16.0),
    );

    let response = ui.interact(hit, id, Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }

    let mut changed = None;
    if response.dragged() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            changed = Some(((pointer.x - thumb_min) / (thumb_max - thumb_min)).clamp(0.0, 1.0));
        }
    }

    let shown = changed.unwrap_or(fraction);
    let thumb_x = thumb_min + shown * (thumb_max - thumb_min);

    // Pill-shaped gradient: rounded end caps plus a smooth linear middle.
    let cap_r = 5.0;
    painter.circle_filled(Pos2::new(track.left() + cap_r, cy), cap_r, color_at(0.0));
    painter.circle_filled(Pos2::new(track.right() - cap_r, cy), cap_r, color_at(1.0));

    let strip_left = track.left() + cap_r;
    let strip_right = track.right() - cap_r;
    let strips = 72;
    for index in 0..strips {
        let t0 = index as f32 / strips as f32;
        let t1 = (index + 1) as f32 / strips as f32;
        let x0 = strip_left + (strip_right - strip_left) * t0;
        let x1 = strip_left + (strip_right - strip_left) * t1;
        let color = color_at((t0 + t1) * 0.5);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, cy - cap_r), Pos2::new(x1 + 0.5, cy + cap_r)),
            0.0,
            color,
        );
    }

    if response.hovered() || response.dragged() {
        painter.circle_filled(Pos2::new(thumb_x, cy), 13.0, Color32::from_white_alpha(24));
    }
    painter.circle_filled(
        Pos2::new(thumb_x, cy + 1.5),
        8.5,
        Color32::from_black_alpha(60),
    );
    painter.circle_filled(Pos2::new(thumb_x, cy), thumb_r, Color32::WHITE);

    changed
}

fn draw_size_arrows(painter: &egui::Painter, center: Pos2, color: Color32, expand: bool) {
    let stroke = Stroke::new(1.6_f32, color);
    let arrow = |from: Pos2, to: Pos2| {
        painter.line_segment([from, to], stroke);
        let direction = (to - from).normalized();
        let perpendicular = Vec2::new(-direction.y, direction.x);
        let base = to - direction * 2.8;
        painter.line_segment([to, base + perpendicular * 2.4], stroke);
        painter.line_segment([to, base - perpendicular * 2.4], stroke);
    };

    if expand {
        arrow(
            center + Vec2::new(-1.2, -1.2),
            center + Vec2::new(-5.2, -5.2),
        );
        arrow(center + Vec2::new(1.2, 1.2), center + Vec2::new(5.2, 5.2));
    } else {
        arrow(
            center + Vec2::new(-5.2, -5.2),
            center + Vec2::new(-1.2, -1.2),
        );
        arrow(center + Vec2::new(5.2, 5.2), center + Vec2::new(1.2, 1.2));
    }
}

fn draw_pin(painter: &egui::Painter, center: Pos2, color: Color32, hole_color: Color32) {
    // A map-pin silhouette reads much more clearly than a tiny thumbtack.
    let head = Pos2::new(center.x, center.y - 2.6);
    painter.circle_filled(head, 4.5, color);
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(center.x - 4.05, center.y + 0.4),
            Pos2::new(center.x + 4.05, center.y + 0.4),
            Pos2::new(center.x, center.y + 7.8),
        ],
        color,
        Stroke::NONE,
    ));
    painter.circle_filled(head, 1.85, hole_color);
}

fn draw_close(painter: &egui::Painter, center: Pos2, color: Color32) {
    let r = 4.6;
    let stroke = Stroke::new(1.6_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x - r, center.y - r),
            Pos2::new(center.x + r, center.y + r),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - r, center.y + r),
            Pos2::new(center.x + r, center.y - r),
        ],
        stroke,
    );
}

fn draw_crosshair(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    painter.circle_stroke(center, 4.2, stroke);
    let inner = 2.6;
    let outer = 7.0;
    painter.line_segment(
        [
            Pos2::new(center.x - outer, center.y),
            Pos2::new(center.x - inner, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x + inner, center.y),
            Pos2::new(center.x + outer, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - outer),
            Pos2::new(center.x, center.y - inner),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y + inner),
            Pos2::new(center.x, center.y + outer),
        ],
        stroke,
    );
    painter.circle_filled(center, 1.25, color);
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let fonts_dir = windir.join("Fonts");

    let regular = std::fs::read(fonts_dir.join("segoeui.ttf")).ok();
    let semibold_file = std::fs::read(fonts_dir.join("seguisb.ttf")).ok();

    if let Some(data) = regular {
        fonts
            .font_data
            .insert("Segoe UI".to_owned(), Arc::new(FontData::from_owned(data)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Segoe UI".to_owned());
    }

    let proportional_fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut semibold_family = Vec::new();
    if let Some(data) = semibold_file {
        fonts.font_data.insert(
            "Segoe UI Semibold".to_owned(),
            Arc::new(FontData::from_owned(data)),
        );
        semibold_family.push("Segoe UI Semibold".to_owned());
    }
    semibold_family.extend(proportional_fallback);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold_family);

    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = POPUP_BG;
    visuals.window_stroke = Stroke::NONE;
    visuals.window_corner_radius = CornerRadius::same(RADIUS as u8);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS as u8);
    let popup_shadow = Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(130),
    };
    visuals.window_shadow = popup_shadow;
    visuals.popup_shadow = popup_shadow;
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::NONE;
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, TEXT);
    visuals.override_text_color = Some(TEXT);

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.bg_fill = BG;
    visuals.widgets.noninteractive.weak_bg_fill = BG;
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS as u8);

    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0_f32, TEXT);
        widget.corner_radius = CornerRadius::same(RADIUS as u8);
    }
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.active.bg_fill = SURFACE_PRESSED;
    visuals.widgets.active.weak_bg_fill = SURFACE_PRESSED;

    style.visuals = visuals;
    style.spacing.menu_margin = Margin::symmetric(10, 6);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.text_styles = [
        (egui::TextStyle::Body, font_regular(13.0)),
        (egui::TextStyle::Button, font_semibold(13.0)),
        (egui::TextStyle::Small, font_regular(12.0)),
        (egui::TextStyle::Heading, font_semibold(16.0)),
        (egui::TextStyle::Monospace, font_regular(13.0)),
    ]
    .into_iter()
    .collect();

    ctx.set_style(style);
}

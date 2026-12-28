//! Seasonal, weather & disaster ambient effects overlay for Mugcord (`mugcord_effects`).
//!
//! Uses a transparent, click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`)
//! window over Discord's main window, fed by the shared `EffectsModel`, so presets changed in
//! this overlay show up in message rows too (`shared_glyph`). Also draws confetti burst sparks
//! fired from the plugin's "Confetti burst" command, in every season.
//! popup owned by Discord's main window — identical in architecture to [`crate::oneko_window`].
//! Features:
//! - Growing organic snowdrift accumulation (`snow_bins`) along the bottom edge + top frost.
//! - Cursor-reactive wind/repulsion (`GetCursorPos` + `ScreenToClient`).
//! - Advanced weather & holiday presets: `winter`, `christmas`, `blizzard`, `spring`, `summer`,
//!   `autumn`, `halloween`, `storm`, `lightning`, `sandstorm`, `tornado`, `hurricane`, `kyoshi`,
//!   `celebration`, `off`.
//! - Hard 30 FPS cap and automatic hide/sleep (`200 ms`) when minimized or unfocused.

pub const ID: &str = "mugcord_effects";

/// Starts the effects overlay on its own thread.
#[cfg(all(windows, feature = "dll"))]
pub fn start() {
    let spawned = std::thread::Builder::new()
        .name("mugcord-effects".into())
        .spawn(|| {
            let _ = std::panic::catch_unwind(|| {
                let log = crate::log::Logger::from_env();
                if let Err(e) = win::run(&log) {
                    log.log(&format!("mugcord_effects: off ({e})"));
                }
            });
        });
    if let Err(e) = spawned {
        crate::log::Logger::from_env()
            .log(&format!("mugcord_effects: off (thread not started: {e})"));
    }
}

#[cfg(all(windows, feature = "dll"))]
mod win {
    use crate::log::Logger;
    use phoecord_plugins::mugcord_effects::{
        DEFAULT_PARTICLES, EffectsState, FPS_CAP, JARVIS_ACTIVATION_SECS, JARVIS_BOOT_LINES,
        MAX_PARTICLES_CAP, SNOW_BINS, Season, current_month, jarvis_boot_alpha, jarvis_boot_lines,
        jarvis_bracket_reveal, jarvis_reticle_alpha, jarvis_typed_chars, preset_sync_path,
        read_synced_preset, shared_effects,
    };
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        HWND, LPARAM, LRESULT, POINT, RECT, SIZE as WSIZE, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        ClientToScreen, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, HDC, HGDIOBJ, ReleaseDC, ScreenToClient, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GA_ROOT,
        GW_OWNER, GWLP_HWNDPARENT, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow,
        GetWindow, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SetWindowLongPtrW, ShowWindow,
        TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
    };

    const TICK: Duration = Duration::from_millis(1000 / FPS_CAP as u64);
    const IDLE_SLEEP: Duration = Duration::from_millis(200);
    const WINDOW_WAIT: Duration = Duration::from_secs(120);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Search {
        pid: u32,
        found: HWND,
        best_area: i64,
    }

    /// The client window is the largest visible, unowned top-level window of this process. Taking
    /// the largest (not the first in Z-order) keeps a helper popup from being mistaken for it.
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
        let search = unsafe { &mut *(lparam as *mut Search) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != search.pid
                || IsWindowVisible(hwnd) == 0
                || !GetWindow(hwnd, GW_OWNER).is_null()
            {
                return 1;
            }
            let mut rc: RECT = std::mem::zeroed();
            let area = if GetClientRect(hwnd, &mut rc) != 0 {
                (rc.right - rc.left) as i64 * (rc.bottom - rc.top) as i64
            } else {
                0
            };
            if area > search.best_area {
                search.best_area = area;
                search.found = hwnd;
            }
        }
        1
    }

    fn main_window_now() -> Option<HWND> {
        let pid = unsafe { GetCurrentProcessId() };
        let mut search = Search {
            pid,
            found: std::ptr::null_mut(),
            best_area: 0,
        };
        unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
        (!search.found.is_null()).then_some(search.found)
    }

    fn main_window() -> Option<HWND> {
        let deadline = Instant::now() + WINDOW_WAIT;
        loop {
            if let Some(hwnd) = main_window_now() {
                return Some(hwnd);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn season_rgb(season: Season, idx: usize) -> (u8, u8, u8) {
        match season {
            Season::Winter | Season::Blizzard => (235, 245, 255),
            Season::Christmas => match idx % 5 {
                0 => (230, 184, 76),  // gold ornament
                1 => (220, 68, 76),   // festive crimson
                2 => (59, 255, 156),  // evergreen jade
                _ => (238, 246, 255), // snow
            },
            Season::Spring => {
                if idx % 3 == 0 {
                    (230, 184, 76)
                } else {
                    (247, 184, 204)
                }
            }
            Season::Summer => {
                if idx % 2 == 0 {
                    (59, 255, 156)
                } else {
                    (245, 215, 127)
                }
            }
            Season::Autumn => match idx % 3 {
                0 => (230, 154, 58),
                1 => (209, 92, 62),
                _ => (230, 184, 76),
            },
            Season::Halloween => match idx % 3 {
                0 => (249, 115, 22), // pumpkin orange
                1 => (168, 85, 247), // spooky violet
                _ => (230, 184, 76), // candle gold
            },
            Season::Storm | Season::Lightning => (150, 215, 235),
            Season::Sandstorm => match idx % 2 {
                0 => (218, 178, 108),
                _ => (194, 148, 84),
            },
            Season::Tornado => (175, 195, 205),
            Season::Hurricane => (135, 205, 225),
            Season::Kyoshi => {
                if idx % 3 == 0 {
                    (230, 184, 76)
                } else {
                    (59, 255, 156)
                }
            }
            Season::Celebration => match idx % 3 {
                0 => (230, 184, 76),
                1 => (59, 255, 156),
                _ => (247, 184, 204),
            },
            Season::Jarvis => match idx % 4 {
                0 => (0, 212, 255),   // arc-reactor cyan
                1 => (245, 197, 66),  // HUD gold
                2 => (96, 176, 255),  // hologram blue
                _ => (255, 214, 120), // warm gold spark
            },
            Season::Off => (0, 0, 0),
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn blend_pixel(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        if x < 0 || y < 0 || x >= w || y >= h || a == 0 {
            return;
        }
        let off = ((y * w + x) * 4) as usize;
        let af = a as u16;
        let inv = 255 - af;
        let pb = ((b as u16 * af) / 255) as u8;
        let pg = ((g as u16 * af) / 255) as u8;
        let pr = ((r as u16 * af) / 255) as u8;
        buf[off] = pb.saturating_add(((buf[off] as u16 * inv) / 255) as u8);
        buf[off + 1] = pg.saturating_add(((buf[off + 1] as u16 * inv) / 255) as u8);
        buf[off + 2] = pr.saturating_add(((buf[off + 2] as u16 * inv) / 255) as u8);
        buf[off + 3] = a.saturating_add(((buf[off + 3] as u16 * inv) / 255) as u8);
    }

    fn draw_snow_drift(buf: &mut [u8], w: i32, h: i32, state: &EffectsState) {
        let bins = state.snow_bins.len().min(SNOW_BINS);
        if bins < 2 {
            return;
        }
        for x in 0..w {
            let pos = (x as f32 / w.max(1) as f32) * (bins - 1) as f32;
            let i0 = (pos.floor() as usize).min(bins - 1);
            let i1 = (i0 + 1).min(bins - 1);
            let frac = pos - i0 as f32;
            let drift_h = state.snow_bins[i0] * (1.0 - frac) + state.snow_bins[i1] * frac;
            // Subtle baseline wave + accumulated snowdrift height
            let base_wave = ((x as f32 * 0.025).sin() + 1.0) * 1.8 + 2.0;
            let px_h = (base_wave + drift_h).round() as i32;
            if px_h <= 0 {
                continue;
            }
            for dy in 0..px_h.min(h) {
                let y = h - 1 - dy;
                if dy >= px_h - 3 {
                    // Crisp bright snow ridge
                    blend_pixel(buf, w, h, x, y, 245, 250, 255, 220);
                } else {
                    // Soft shaded snowbank body
                    blend_pixel(buf, w, h, x, y, 212, 228, 246, 185);
                }
            }
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn draw_circle(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: i32,
        cy: i32,
        rad: i32,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        let rad2 = rad * rad;
        for dy in -rad..=rad {
            for dx in -rad..=rad {
                if dx * dx + dy * dy <= rad2 {
                    blend_pixel(buf, w, h, cx + dx, cy + dy, r, g, b, a);
                }
            }
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn draw_rect(
        buf: &mut [u8],
        w: i32,
        h: i32,
        x0: i32,
        y0: i32,
        rw: i32,
        rh: i32,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        for dy in 0..rh {
            for dx in 0..rw {
                blend_pixel(buf, w, h, x0 + dx, y0 + dy, r, g, b, a);
            }
        }
    }

    /// Draws a subtle themed companion in the bottom-right corner (never blocks chat).
    fn draw_companion(buf: &mut [u8], w: i32, h: i32, state: &EffectsState) {
        if w < 260 || h < 180 {
            return;
        }
        let cx = w - 42;
        let base_y = h - 10;
        match state.season {
            Season::Winter | Season::Christmas | Season::Blizzard => {
                // Cute Snowman sitting on the snowbank (Claude Duet style)
                draw_circle(buf, w, h, cx, base_y - 10, 11, 242, 248, 255, 235);
                draw_circle(buf, w, h, cx, base_y - 25, 8, 248, 252, 255, 240);
                // Warm crimson scarf
                draw_rect(buf, w, h, cx - 7, base_y - 19, 14, 3, 217, 72, 72, 240);
                draw_rect(buf, w, h, cx + 3, base_y - 16, 3, 7, 200, 56, 56, 235);
                // Eyes + carrot nose
                blend_pixel(buf, w, h, cx - 3, base_y - 27, 25, 30, 38, 245);
                blend_pixel(buf, w, h, cx + 3, base_y - 27, 25, 30, 38, 245);
                draw_rect(buf, w, h, cx, base_y - 25, 5, 2, 249, 115, 22, 245);
                // Stick arms
                for k in 0..7 {
                    blend_pixel(
                        buf,
                        w,
                        h,
                        cx - 10 - k,
                        base_y - 12 - k / 2,
                        120,
                        82,
                        50,
                        220,
                    );
                    blend_pixel(
                        buf,
                        w,
                        h,
                        cx + 10 + k,
                        base_y - 12 - k / 2,
                        120,
                        82,
                        50,
                        220,
                    );
                }
                // Extra festive gold star/tree accent in Christmas mode
                if state.season == Season::Christmas {
                    let tx = cx - 26;
                    for row in 0..14 {
                        let half = (row / 2) + 1;
                        draw_rect(
                            buf,
                            w,
                            h,
                            tx - half,
                            base_y - 18 + row,
                            half * 2,
                            1,
                            38,
                            130,
                            82,
                            215,
                        );
                    }
                    draw_circle(buf, w, h, tx, base_y - 20, 2, 245, 215, 110, 245);
                }
            }
            Season::Halloween => {
                // Glowing Jack-o'-lantern
                draw_circle(buf, w, h, cx, base_y - 11, 11, 234, 88, 12, 230);
                draw_rect(buf, w, h, cx - 2, base_y - 24, 4, 4, 62, 110, 52, 230);
                draw_rect(buf, w, h, cx - 5, base_y - 15, 3, 3, 253, 224, 71, 245);
                draw_rect(buf, w, h, cx + 2, base_y - 15, 3, 3, 253, 224, 71, 245);
                draw_rect(buf, w, h, cx - 5, base_y - 8, 10, 2, 253, 224, 71, 240);
            }
            Season::Kyoshi | Season::Spring | Season::Summer => {
                // Spirit Shrine Lantern (gold frame + pulsing spirit jade core)
                draw_rect(buf, w, h, cx - 7, base_y - 20, 14, 16, 230, 184, 76, 210);
                draw_rect(buf, w, h, cx - 5, base_y - 17, 10, 10, 59, 255, 156, 215);
                draw_rect(buf, w, h, cx - 9, base_y - 22, 18, 3, 212, 168, 67, 230);
            }
            Season::Jarvis => {
                // Arc reactor: cyan hologram ring, inner glow and gold triangle core
                draw_ring(buf, w, h, cx, base_y - 16, 12, 1, 0, 212, 255, 200);
                draw_ring(buf, w, h, cx, base_y - 16, 8, 1, 96, 176, 255, 170);
                draw_circle(buf, w, h, cx, base_y - 16, 4, 245, 197, 66, 230);
                draw_circle(buf, w, h, cx, base_y - 16, 2, 255, 245, 210, 240);
                // HUD corner brackets around the reactor
                for k in 0..10 {
                    blend_pixel(buf, w, h, cx - 16 + k, base_y - 30, 245, 197, 66, 140);
                    blend_pixel(buf, w, h, cx + 16 - k, base_y - 30, 245, 197, 66, 140);
                    blend_pixel(buf, w, h, cx - 16, base_y - 30 + k, 245, 197, 66, 120);
                    blend_pixel(buf, w, h, cx + 16, base_y - 30 + k, 245, 197, 66, 120);
                }
            }
            _ => {}
        }
    }

    /// One-pixel-wide ring outline: the pixels whose distance from (cx, cy) is near `rad`.
    #[allow(clippy::too_many_arguments)]
    fn draw_ring(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: i32,
        cy: i32,
        rad: i32,
        thick: i32,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        let outer = rad + thick;
        let outer2 = outer * outer;
        let inner2 = (rad - 1).max(0) * (rad - 1).max(0);
        for dy in -outer..=outer {
            for dx in -outer..=outer {
                let d2 = dx * dx + dy * dy;
                if d2 <= outer2 && d2 >= inner2 {
                    blend_pixel(buf, w, h, cx + dx, cy + dy, r, g, b, a);
                }
            }
        }
    }

    // ---- Jarvis hologram HUD -------------------------------------------------------------

    const HUD_CYAN: (u8, u8, u8) = (0, 212, 255);
    const HUD_ICE: (u8, u8, u8) = (150, 236, 255);
    const HUD_GOLD: (u8, u8, u8) = (245, 197, 66);

    #[allow(clippy::too_many_arguments)]
    fn hline(buf: &mut [u8], w: i32, h: i32, x0: i32, x1: i32, y: i32, c: (u8, u8, u8), a: u8) {
        let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in lo..=hi {
            blend_pixel(buf, w, h, x, y, c.0, c.1, c.2, a);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn vline(buf: &mut [u8], w: i32, h: i32, x: i32, y0: i32, y1: i32, c: (u8, u8, u8), a: u8) {
        let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in lo..=hi {
            blend_pixel(buf, w, h, x, y, c.0, c.1, c.2, a);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke(
        buf: &mut [u8],
        w: i32,
        h: i32,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        c: (u8, u8, u8),
        a: u8,
    ) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            blend_pixel(buf, w, h, x, y, c.0, c.1, c.2, a);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Ring segment, in degrees clockwise from 12 o'clock, drawn as `thick` concentric circles.
    #[allow(clippy::too_many_arguments)]
    fn ring_arc(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: f32,
        cy: f32,
        radius: f32,
        thick: i32,
        from_deg: f32,
        to_deg: f32,
        c: (u8, u8, u8),
        a: u8,
    ) {
        let span = (to_deg - from_deg).abs();
        let steps = ((radius * span.to_radians()).ceil() as i32).max(1);
        for i in 0..=steps {
            let deg = from_deg + (to_deg - from_deg) * (i as f32 / steps as f32);
            let (s, co) = deg.to_radians().sin_cos();
            for k in 0..thick.max(1) {
                let r = radius - k as f32;
                let x = (cx + s * r).round() as i32;
                let y = (cy - co * r).round() as i32;
                blend_pixel(buf, w, h, x, y, c.0, c.1, c.2, a);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_disc(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: f32,
        cy: f32,
        radius: f32,
        c: (u8, u8, u8),
        a: u8,
    ) {
        let r = radius.max(0.0).ceil() as i32;
        let (icx, icy) = (cx.round() as i32, cy.round() as i32);
        for dy in -r..=r {
            for dx in -r..=r {
                if (dx * dx + dy * dy) as f32 <= radius * radius {
                    blend_pixel(buf, w, h, icx + dx, icy + dy, c.0, c.1, c.2, a);
                }
            }
        }
    }

    /// 5x7 pixel glyph, one row per entry, bit 4 is the left column.
    fn glyph(ch: char) -> [u8; 7] {
        match ch.to_ascii_uppercase() {
            'A' => [
                0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ],
            'B' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
            ],
            'C' => [
                0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
            ],
            'D' => [
                0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
            ],
            'E' => [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
            ],
            'F' => [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
            ],
            'G' => [
                0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
            ],
            'H' => [
                0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ],
            'I' => [
                0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ],
            'J' => [
                0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
            ],
            'K' => [
                0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
            ],
            'L' => [
                0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
            ],
            'M' => [
                0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
            ],
            'N' => [
                0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
            ],
            'O' => [
                0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ],
            'P' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
            ],
            'Q' => [
                0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
            ],
            'R' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
            ],
            'S' => [
                0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
            ],
            'T' => [
                0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
            ],
            'U' => [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ],
            'V' => [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
            ],
            'W' => [
                0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
            ],
            'X' => [
                0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
            ],
            'Y' => [
                0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
            ],
            'Z' => [
                0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
            ],
            '0' => [
                0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
            ],
            '1' => [
                0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ],
            '2' => [
                0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
            ],
            '3' => [
                0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
            ],
            '4' => [
                0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
            ],
            '5' => [
                0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
            ],
            '6' => [
                0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
            ],
            '7' => [
                0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
            ],
            '8' => [
                0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
            ],
            '9' => [
                0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
            ],
            '.' => [
                0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
            ],
            ':' => [
                0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
            ],
            '/' => [
                0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
            ],
            '%' => [
                0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
            ],
            '-' => [
                0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
            ],
            '+' => [
                0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
            ],
            '=' => [
                0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
            ],
            _ => [0; 7],
        }
    }

    fn hud_text_width(text: &str, scale: i32) -> i32 {
        let n = text.chars().count() as i32;
        if n == 0 { 0 } else { (n * 6 - 1) * scale }
    }

    #[allow(clippy::too_many_arguments)]
    fn hud_text(
        buf: &mut [u8],
        w: i32,
        h: i32,
        x: i32,
        y: i32,
        scale: i32,
        text: &str,
        c: (u8, u8, u8),
        a: u8,
    ) {
        let mut cx = x;
        for ch in text.chars() {
            let rows = glyph(ch);
            for (ry, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    if bits & (0b10000 >> col) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(
                                buf,
                                w,
                                h,
                                cx + col * scale + sx,
                                y + ry as i32 * scale + sy,
                                c.0,
                                c.1,
                                c.2,
                                a,
                            );
                        }
                    }
                }
            }
            cx += 6 * scale;
        }
    }

    /// The Jarvis hologram: a boot sequence when the HUD comes online, then the settled frame.
    fn draw_jarvis_hud(buf: &mut [u8], w: i32, h: i32, t: f32) {
        let (fw, fh) = (w as f32, h as f32);
        let cx = fw / 2.0;
        let cy = fh / 2.0;
        let pulse = 0.5 + 0.5 * (t * 2.1).sin();

        // 1. Power-on beam opening from the middle of the screen.
        if t < 0.55 {
            let grow = (t / 0.35).clamp(0.0, 1.0);
            let fade = ((0.55 - t) / 0.3).clamp(0.0, 1.0);
            let half = grow * grow * fw * 0.5;
            let a = (fade * 230.0) as u8;
            for dy in [-4, -2, 0, 2, 4] {
                let aa = if dy == 0 { a } else { (a as f32 * 0.28) as u8 };
                hline(
                    buf,
                    w,
                    h,
                    (cx - half) as i32,
                    (cx + half) as i32,
                    cy as i32 + dy,
                    HUD_ICE,
                    aa,
                );
            }
            vline(
                buf,
                w,
                h,
                cx as i32,
                (cy - half * 0.35) as i32,
                (cy + half * 0.35) as i32,
                HUD_CYAN,
                (a as f32 * 0.5) as u8,
            );
        }

        // 2. Centre reticle: rings, rotating ticks and crosshairs, 0.15 s to 1.6 s.
        let ra = jarvis_reticle_alpha(t);
        if ra > 0.0 {
            let open = jarvis_bracket_reveal(t);
            let a = (ra * 210.0) as u8;
            let soft = (ra * 70.0) as u8;
            let base = 46.0 + open * 96.0;
            ring_arc(buf, w, h, cx, cy, base, 2, 0.0, 360.0, HUD_CYAN, a);
            ring_arc(
                buf,
                w,
                h,
                cx,
                cy,
                base * 0.72,
                1,
                0.0,
                360.0,
                HUD_CYAN,
                soft,
            );
            ring_arc(buf, w, h, cx, cy, base * 0.42, 2, 0.0, 360.0, HUD_GOLD, a);
            let spin = t * 130.0;
            for i in 0..24 {
                let (s, c) = (spin + i as f32 * 15.0).to_radians().sin_cos();
                let inner = base + 5.0;
                let outer = base + if i % 4 == 0 { 15.0 } else { 9.0 };
                stroke(
                    buf,
                    w,
                    h,
                    (cx + s * inner) as i32,
                    (cy - c * inner) as i32,
                    (cx + s * outer) as i32,
                    (cy - c * outer) as i32,
                    HUD_ICE,
                    (ra * 150.0) as u8,
                );
            }
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let r0 = base + 22.0;
                let r1 = base + 56.0 * open;
                stroke(
                    buf,
                    w,
                    h,
                    (cx + dx * r0) as i32,
                    (cy + dy * r0) as i32,
                    (cx + dx * r1) as i32,
                    (cy + dy * r1) as i32,
                    HUD_CYAN,
                    (ra * 140.0) as u8,
                );
            }
            fill_disc(buf, w, h, cx, cy, 3.0 + 2.0 * pulse * ra, HUD_ICE, a);
        }

        // 3. Corner brackets: grow in, then stay as a pulsing frame with a soft glow.
        let reveal = jarvis_bracket_reveal(t);
        if reveal > 0.0 {
            let arm = (w.min(h) as f32 / 9.0).clamp(30.0, 84.0);
            let len = (arm * reveal) as i32;
            let settled = t >= JARVIS_ACTIVATION_SECS;
            let core = if settled {
                (165.0 + 55.0 * pulse) as u8
            } else {
                225
            };
            let glow = (core as f32 * 0.30) as u8;
            let thick = 2;
            let corners = [(0, 0, 1, 1), (w, 0, -1, 1), (0, h, 1, -1), (w, h, -1, -1)];
            for (ox, oy, sx, sy) in corners {
                let x_edge = if sx > 0 { ox } else { ox - thick };
                let y_edge = if sy > 0 { oy } else { oy - thick };
                let hx0 = if sx > 0 { ox } else { ox - thick };
                let hy0 = if sy > 0 { oy } else { oy - thick };
                // soft glow layers beside the gold core
                let gy = if sy > 0 { oy + 5 } else { oy - 6 };
                let gx = if sx > 0 { ox + 5 } else { ox - 6 };
                hline(buf, w, h, hx0, hx0 + sx * (len + 4), gy, HUD_CYAN, glow / 2);
                vline(buf, w, h, gx, hy0, hy0 + sy * (len + 4), HUD_CYAN, glow / 2);
                hline(
                    buf,
                    w,
                    h,
                    hx0,
                    hx0 + sx * (len + 2),
                    if sy > 0 { oy + 2 } else { oy - 3 },
                    HUD_CYAN,
                    glow,
                );
                vline(
                    buf,
                    w,
                    h,
                    if sx > 0 { ox + 2 } else { ox - 3 },
                    hy0,
                    hy0 + sy * (len + 2),
                    HUD_CYAN,
                    glow,
                );
                // gold core
                hline(buf, w, h, hx0, hx0 + sx * len, hy0, HUD_GOLD, core);
                vline(buf, w, h, x_edge, y_edge, y_edge + sy * len, HUD_GOLD, core);
                // cyan accent segments inside the arms
                let acc_x = if sx > 0 { ox + 6 } else { ox - 7 };
                let a0 = (arm * 0.36) as i32;
                let a1 = (arm * 0.62) as i32;
                vline(
                    buf,
                    w,
                    h,
                    acc_x,
                    hy0 + sy * a0,
                    hy0 + sy * a1,
                    HUD_CYAN,
                    core / 2,
                );
                let acc_y = if sy > 0 { oy + 6 } else { oy - 7 };
                hline(
                    buf,
                    w,
                    h,
                    hx0 + sx * a0,
                    hx0 + sx * a1,
                    acc_y,
                    HUD_CYAN,
                    core / 2,
                );
                // bright tip while the arm is still growing
                if reveal < 1.0 {
                    fill_disc(
                        buf,
                        w,
                        h,
                        (ox + sx * len) as f32,
                        (oy + sy * len) as f32,
                        3.0,
                        HUD_ICE,
                        240,
                    );
                }
            }
        }

        // 4. Boot readout, typed out line by line below the reticle.
        let ba = jarvis_boot_alpha(t);
        if ba > 0.0 {
            let scale = if w >= 1400 { 2 } else { 1 };
            let line_h = 7 * scale + 8;
            let block_w = JARVIS_BOOT_LINES
                .iter()
                .map(|l| hud_text_width(l, scale))
                .max()
                .unwrap_or(0);
            let x0 = (cx - block_w as f32 / 2.0) as i32;
            let y0 = (cy + 92.0) as i32;
            let lines = jarvis_boot_lines(t);
            for (i, full) in JARVIS_BOOT_LINES.iter().enumerate().take(lines) {
                let typed = jarvis_typed_chars(t, i);
                let shown: String = full.chars().take(typed).collect();
                let a = (ba * 235.0) as u8;
                let c = if i == 0 { HUD_ICE } else { HUD_CYAN };
                let ly = y0 + i as i32 * line_h;
                hud_text(buf, w, h, x0, ly, scale, &shown, c, a);
                if typed < full.len() && (t * 6.0) as i32 % 2 == 0 {
                    let cur = x0 + hud_text_width(&shown, scale) + 3 * scale;
                    vline(buf, w, h, cur, ly, ly + 7 * scale, HUD_ICE, a);
                }
            }
            let bar_y = y0 + JARVIS_BOOT_LINES.len() as i32 * line_h + 10;
            let fill = ((t - 0.8) / 2.4).clamp(0.0, 1.0);
            let a = (ba * 190.0) as u8;
            hline(
                buf,
                w,
                h,
                x0,
                x0 + block_w,
                bar_y,
                HUD_CYAN,
                (a as f32 * 0.35) as u8,
            );
            hline(
                buf,
                w,
                h,
                x0,
                x0 + (block_w as f32 * fill) as i32,
                bar_y,
                HUD_ICE,
                a,
            );
            hud_text(
                buf,
                w,
                h,
                x0,
                bar_y + 8,
                1,
                "HOLOGRAPHIC INTERFACE",
                HUD_CYAN,
                (a as f32 * 0.8) as u8,
            );
            let pct = format!("{:>3}%", (fill * 100.0) as i32);
            hud_text(
                buf,
                w,
                h,
                x0 + block_w - hud_text_width(&pct, 1),
                bar_y + 8,
                1,
                &pct,
                HUD_ICE,
                a,
            );
        }

        // 5. Settled frame.
        if t >= JARVIS_ACTIVATION_SECS {
            draw_jarvis_idle(buf, w, h, t, pulse);
        } else if t >= 2.7 {
            // 6. Closing sweep while the activation ends.
            let k = ((t - 2.7) / (JARVIS_ACTIVATION_SECS - 2.7)).clamp(0.0, 1.0);
            let y = (k * fh) as i32;
            let a = ((1.0 - (2.0 * k - 1.0).abs()).max(0.0) * 130.0) as u8;
            for i in 0..8 {
                let aa = (a as f32 * (1.0 - i as f32 / 8.0) * 0.5) as u8;
                hline(buf, w, h, 0, w - 1, y - i * 2, HUD_CYAN, aa);
            }
            hline(buf, w, h, 0, w - 1, y, HUD_ICE, a);
        }
    }

    /// The settled Jarvis frame: edge rulers, slow scan sweep, clock readout and arc reactor.
    fn draw_jarvis_idle(buf: &mut [u8], w: i32, h: i32, t: f32, pulse: f32) {
        let step = if w >= 1400 { 48 } else { 36 };
        let mut x = step;
        while x < w - step {
            let long = x % (step * 4) == 0;
            let len = if long { 9 } else { 5 };
            let a = if long { 58 } else { 30 };
            vline(buf, w, h, x, 0, len, HUD_CYAN, a);
            vline(buf, w, h, x, h - len - 1, h - 1, HUD_CYAN, a);
            x += step;
        }
        let mut y = step;
        while y < h - step {
            let long = y % (step * 4) == 0;
            let len = if long { 9 } else { 5 };
            let a = if long { 58 } else { 30 };
            hline(buf, w, h, 0, len, y, HUD_CYAN, a);
            hline(buf, w, h, w - len - 1, w - 1, y, HUD_CYAN, a);
            y += step;
        }

        // side markers at mid-height
        for i in -1..=1 {
            let yy = h / 2 + i * 16;
            hline(buf, w, h, 0, 14, yy, HUD_GOLD, 110);
            hline(buf, w, h, w - 15, w - 1, yy, HUD_GOLD, 110);
        }

        // slow scan sweep with a fading trail
        let period = 11.0;
        let sweep_y = ((t % period) / period * (h as f32 + 80.0)) as i32 - 80;
        for i in 0..14 {
            let yy = sweep_y - i * 3;
            if yy >= 0 && yy < h {
                let a = ((14 - i) as f32 / 14.0 * 34.0) as u8;
                hline(buf, w, h, 0, w - 1, yy, HUD_CYAN, a);
            }
        }
        if sweep_y >= 0 && sweep_y < h {
            hline(buf, w, h, 0, w - 1, sweep_y, HUD_ICE, 44);
        }

        // clock and status readout, top-left just below the title bar
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let clock = format!(
            "{:02}:{:02}:{:02} UTC",
            (secs / 3600) % 24,
            (secs / 60) % 60,
            secs % 60
        );
        let bx = 16;
        let by = 40;
        fill_disc(
            buf,
            w,
            h,
            bx as f32 + 2.0,
            by as f32 + 3.0,
            2.0,
            HUD_CYAN,
            (120.0 + 120.0 * pulse) as u8,
        );
        hud_text(buf, w, h, bx + 10, by, 1, &clock, HUD_ICE, 150);
        hud_text(
            buf,
            w,
            h,
            bx + 10,
            by + 10,
            1,
            "J.A.R.V.I.S. // ONLINE",
            HUD_CYAN,
            105,
        );

        // arc reactor, bottom-right
        let rcx = w as f32 - 58.0;
        let rcy = h as f32 - 56.0;
        let r_out = 28.0;
        ring_arc(buf, w, h, rcx, rcy, r_out, 1, 0.0, 360.0, HUD_CYAN, 70);
        let spin = t * 42.0;
        for i in 0..8 {
            let a0 = spin + i as f32 * 45.0;
            ring_arc(
                buf,
                w,
                h,
                rcx,
                rcy,
                r_out,
                2,
                a0,
                a0 + 26.0,
                HUD_GOLD,
                (150.0 + 70.0 * pulse) as u8,
            );
        }
        let spin2 = -t * 66.0;
        for i in 0..6 {
            let a0 = spin2 + i as f32 * 60.0;
            ring_arc(
                buf,
                w,
                h,
                rcx,
                rcy,
                r_out - 8.0,
                2,
                a0,
                a0 + 32.0,
                HUD_CYAN,
                175,
            );
        }
        ring_arc(
            buf,
            w,
            h,
            rcx,
            rcy,
            r_out - 14.0,
            1,
            0.0,
            360.0,
            HUD_CYAN,
            90,
        );
        fill_disc(
            buf,
            w,
            h,
            rcx,
            rcy,
            4.0 + 2.5 * pulse,
            HUD_ICE,
            (190.0 + 50.0 * pulse) as u8,
        );
        fill_disc(buf, w, h, rcx, rcy, 2.0, (255, 255, 255), 230);
        let label_w =
            hud_text_width("ARC REACTOR 98%", 1).max(hud_text_width("SYS OK  LINK 12MS", 1));
        let label_x = (rcx - r_out - 12.0) as i32 - label_w;
        hud_text(
            buf,
            w,
            h,
            label_x,
            (rcy - 12.0) as i32,
            1,
            "ARC REACTOR 98%",
            HUD_ICE,
            150,
        );
        hud_text(
            buf,
            w,
            h,
            label_x,
            (rcy + 2.0) as i32,
            1,
            "SYS OK  LINK 12MS",
            HUD_CYAN,
            120,
        );
    }

    fn draw_frame(buf: &mut [u8], w: i32, h: i32, state: &EffectsState, jarvis_elapsed: f32) {
        buf.fill(0);
        if state.season == Season::Off || w <= 0 || h <= 0 {
            return;
        }

        // Lightning flash atmospheric edge glow + forked bolt
        if state.season == Season::Lightning && state.lightning_flash > 0.05 {
            let flash_a = (state.lightning_flash * 48.0).clamp(0.0, 48.0) as u8;
            for x in 0..w {
                for y in 0..6.min(h) {
                    blend_pixel(buf, w, h, x, y, 200, 230, 255, flash_a);
                }
            }
            if state.lightning_flash > 0.45 {
                let mut bx = (w as f32 * 0.78) as i32;
                let bolt_a = (state.lightning_flash * 210.0).min(210.0) as u8;
                for y in 0..(h / 3) {
                    if y % 14 == 0 {
                        bx += if (y / 14) % 2 == 0 { -6 } else { 7 };
                    }
                    blend_pixel(buf, w, h, bx, y, 225, 242, 255, bolt_a);
                    blend_pixel(buf, w, h, bx + 1, y, 160, 215, 255, bolt_a / 2);
                }
            }
        }

        // Jarvis HUD: the holographic activation sequence and its settled frame
        if state.season == Season::Jarvis {
            draw_jarvis_hud(buf, w, h, jarvis_elapsed);
        }

        // Growing snowdrift accumulation on winter / christmas / blizzard
        if state.season.accumulates_on_panels() {
            draw_snow_drift(buf, w, h, state);
        }
        if state.season != Season::Jarvis {
            draw_companion(buf, w, h, state);
        }

        for (i, p) in state.particles.iter().enumerate() {
            let cx = (p.x * w as f32) as i32;
            let cy = (p.y * h as f32) as i32;
            let (r, g, b) = season_rgb(state.season, i);
            let a = (p.alpha * 255.0).clamp(12.0, 190.0) as u8;

            match state.season {
                Season::Storm | Season::Lightning | Season::Hurricane => {
                    let len = (p.size * 3.2) as i32;
                    for step in 0..len {
                        blend_pixel(buf, w, h, cx - step / 3, cy + step, r, g, b, a);
                    }
                }
                Season::Sandstorm => {
                    let len = (p.size * 3.5) as i32;
                    for step in 0..len {
                        blend_pixel(buf, w, h, cx + step, cy + step / 8, r, g, b, a);
                    }
                }
                _ => {
                    let rad = p.size.round().clamp(1.0, 4.0) as i32;
                    let rad2 = rad * rad;
                    for dy in -rad..=rad {
                        for dx in -rad..=rad {
                            let d2 = dx * dx + dy * dy;
                            if d2 <= rad2 {
                                let falloff = 1.0 - (d2 as f32 / (rad2 as f32 + 1.0));
                                let pa = ((a as f32) * falloff) as u8;
                                blend_pixel(buf, w, h, cx + dx, cy + dy, r, g, b, pa);
                            }
                        }
                    }
                }
            }
        }

        // Confetti burst sparks in the celebration palette, in every season
        for (i, s) in state.burst_sparks.iter().enumerate() {
            let cx = (s.x * w as f32) as i32;
            let cy = (s.y * h as f32) as i32;
            let (r, g, b) = match i % 3 {
                0 => (230, 184, 76),
                1 => (59, 255, 156),
                _ => (247, 184, 204),
            };
            let a = (s.alpha * 255.0).clamp(12.0, 235.0) as u8;
            let rad = s.size.round().clamp(1.0, 4.0) as i32;
            let rad2 = rad * rad;
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let d2 = dx * dx + dy * dy;
                    if d2 <= rad2 {
                        let falloff = 1.0 - (d2 as f32 / (rad2 as f32 + 1.0));
                        let pa = ((a as f32) * falloff) as u8;
                        blend_pixel(buf, w, h, cx + dx, cy + dy, r, g, b, pa);
                    }
                }
            }
        }
    }

    struct DibSurface {
        hdc: HDC,
        hbmp: HGDIOBJ,
        old: HGDIOBJ,
        bits: *mut u8,
        w: i32,
        h: i32,
    }

    impl DibSurface {
        fn new(screen_dc: HDC, w: i32, h: i32) -> Result<Self, String> {
            let hdc = unsafe { CreateCompatibleDC(screen_dc) };
            if hdc.is_null() {
                return Err("CreateCompatibleDC failed".into());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default()],
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let hbmp = unsafe {
                CreateDIBSection(
                    hdc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                )
            };
            if hbmp.is_null() || bits.is_null() {
                unsafe { DeleteDC(hdc) };
                return Err("CreateDIBSection failed".into());
            }
            let old = unsafe { SelectObject(hdc, hbmp) };
            Ok(Self {
                hdc,
                hbmp,
                old,
                bits: bits as *mut u8,
                w,
                h,
            })
        }

        fn as_mut_slice(&mut self) -> &mut [u8] {
            unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
        }
    }

    impl Drop for DibSurface {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.hdc, self.old);
                DeleteObject(self.hbmp);
                DeleteDC(self.hdc);
            }
        }
    }

    fn init_from_config() {
        use phoecord_transport::config::{Config, Paths};
        let Ok(cfg) = Config::load(&Paths::resolve().config) else {
            return;
        };
        let Some(table) = cfg.plugins.get(super::ID) else {
            return;
        };
        shared_effects().with_mut(|s| {
            let preset = read_synced_preset().unwrap_or_else(|| {
                table
                    .get("preset")
                    .and_then(|v| v.as_str())
                    .unwrap_or("auto")
                    .to_string()
            });
            s.season = Season::from_preset(&preset, current_month());
            s.max_particles = table
                .get("maxParticles")
                .and_then(|v| v.as_integer())
                .map(|n| n.clamp(0, MAX_PARTICLES_CAP as i64) as usize)
                .unwrap_or(DEFAULT_PARTICLES);
            s.pause_when_unfocused = table
                .get("pauseWhenUnfocused")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            s.seed_particles();
        });
    }

    pub fn run(log: &Logger) -> Result<(), String> {
        init_from_config();
        let owner = main_window().ok_or_else(|| "main window not found".to_string())?;
        let class_name = wide("MugcordEffectsOverlay");
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: class_name.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        unsafe { RegisterClassExW(&wc) };

        let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err("CreateWindowExW failed".into());
        }
        log.log("mugcord_effects: overlay started (click-through, interactive, 30 FPS cap)");

        let mut surface: Option<DibSurface> = None;
        let mut shown = false;
        let mut last = Instant::now();
        let mut last_sync_check = Instant::now();
        let mut last_sync_mtime: Option<std::time::SystemTime> = None;
        let mut jarvis_start: Option<Instant> = None;
        let sync_path = preset_sync_path();
        let model = shared_effects();
        let mut owner = owner;

        loop {
            if unsafe { IsWindow(owner) } == 0 {
                let Some(next) = main_window_now() else {
                    break;
                };
                owner = next;
                unsafe { SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner as isize) };
                log.log("mugcord_effects: overlay moved to the new main window");
            }
            // Cross-process preset sync (~1s poll on file mtime so Cycle Seasonal Effect works live)
            if last_sync_check.elapsed() >= Duration::from_secs(1) {
                last_sync_check = Instant::now();
                if let Some(ref sp) = sync_path
                    && let Ok(meta) = std::fs::metadata(sp)
                    && let Ok(mtime) = meta.modified()
                    && last_sync_mtime != Some(mtime)
                {
                    last_sync_mtime = Some(mtime);
                    if let Some(preset) = read_synced_preset() {
                        model.with_mut(|st| {
                            let next_season = Season::from_preset(&preset, current_month());
                            if st.season != next_season {
                                st.season = next_season;
                                st.seed_particles();
                            }
                        });
                    }
                }
            }
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            while unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            let visible = unsafe { IsWindowVisible(owner) } != 0 && unsafe { IsIconic(owner) } == 0;
            let foreground = unsafe { GetForegroundWindow() };
            let focused = !foreground.is_null()
                && unsafe { GetAncestor(foreground, GA_ROOT) }
                    == unsafe { GetAncestor(owner, GA_ROOT) };
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f32();
            last = now;

            let mut rc: RECT = unsafe { std::mem::zeroed() };
            let has_rect = visible && unsafe { GetClientRect(owner, &mut rc) } != 0;
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);

            let cursor = if has_rect && focused {
                let mut cur = POINT { x: 0, y: 0 };
                if unsafe { GetCursorPos(&mut cur) } != 0
                    && unsafe { ScreenToClient(owner, &mut cur) } != 0
                    && cur.x >= 0
                    && cur.y >= 0
                    && cur.x < w
                    && cur.y < h
                {
                    Some((cur.x as f32 / w as f32, cur.y as f32 / h as f32))
                } else {
                    None
                }
            } else {
                None
            };

            let mut season_now: Option<Season> = None;
            let stepped = has_rect
                && model
                    .with_mut(|st| {
                        season_now = Some(st.season);
                        if st.step_with_cursor(dt, focused, cursor) {
                            Some(st.clone())
                        } else {
                            None
                        }
                    })
                    .is_some_and(|snapshot| {
                        // The Jarvis hologram plays its activation once each time the HUD comes on.
                        if season_now == Some(Season::Jarvis) {
                            if jarvis_start.is_none() {
                                jarvis_start = Some(Instant::now());
                                log.log("mugcord_effects: jarvis hologram activating");
                            }
                        } else {
                            jarvis_start = None;
                        }
                        let jarvis_elapsed =
                            jarvis_start.map_or(0.0, |t| t.elapsed().as_secs_f32());
                        let mut pt = POINT {
                            x: rc.left,
                            y: rc.top,
                        };
                        unsafe { ClientToScreen(owner, &mut pt) };

                        let screen_dc = unsafe { GetDC(std::ptr::null_mut()) };
                        if screen_dc.is_null() {
                            return false;
                        }
                        if surface.as_ref().is_none_or(|s| s.w != w || s.h != h) {
                            surface = DibSurface::new(screen_dc, w, h).ok();
                        }
                        if let Some(surf) = surface.as_mut() {
                            draw_frame(surf.as_mut_slice(), w, h, &snapshot, jarvis_elapsed);
                            let size = WSIZE { cx: w, cy: h };
                            let src_pt = POINT { x: 0, y: 0 };
                            let blend = BLENDFUNCTION {
                                BlendOp: AC_SRC_OVER as u8,
                                BlendFlags: 0,
                                SourceConstantAlpha: 255,
                                AlphaFormat: AC_SRC_ALPHA as u8,
                            };
                            unsafe {
                                UpdateLayeredWindow(
                                    hwnd, screen_dc, &pt, &size, surf.hdc, &src_pt, 0, &blend,
                                    ULW_ALPHA,
                                );
                            }
                        }
                        unsafe { ReleaseDC(std::ptr::null_mut(), screen_dc) };
                        true
                    });

            if stepped {
                if !shown {
                    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                    shown = true;
                }
                std::thread::sleep(TICK);
            } else {
                if shown {
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                    shown = false;
                }
                std::thread::sleep(IDLE_SLEEP);
            }
        }

        unsafe { DestroyWindow(hwnd) };
        Ok(())
    }
}

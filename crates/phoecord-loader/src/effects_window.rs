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
        DEFAULT_PARTICLES, EffectsState, FPS_CAP, MAX_PARTICLES_CAP, SNOW_BINS, Season,
        current_month, preset_sync_path, read_synced_preset, shared_effects,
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
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GW_OWNER,
        GetClientRect, GetCursorPos, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
        IsIconic, IsWindow, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, RegisterClassExW,
        SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow,
        WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        WS_POPUP,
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
    }

    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
        let search = unsafe { &mut *(lparam as *mut Search) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == search.pid
                && IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
            {
                search.found = hwnd;
                return 0;
            }
        }
        1
    }

    fn main_window() -> Option<HWND> {
        let deadline = Instant::now() + WINDOW_WAIT;
        let pid = unsafe { GetCurrentProcessId() };
        loop {
            let mut search = Search {
                pid,
                found: std::ptr::null_mut(),
            };
            unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
            if !search.found.is_null() {
                return Some(search.found);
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

    fn draw_frame(buf: &mut [u8], w: i32, h: i32, state: &EffectsState) {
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

        // Jarvis HUD: gold corner brackets framing the client, with cyan accent ticks
        if state.season == Season::Jarvis {
            let arm = (w.min(h) / 12).clamp(16, 44);
            let thick = 2;
            for (x0, y0) in [(0, 0), (w - arm, 0), (0, h - thick), (w - arm, h - thick)] {
                draw_rect(buf, w, h, x0, y0, arm, thick, 245, 197, 66, 150);
            }
            for (x0, y0) in [(0, 0), (w - thick, 0), (0, h - arm), (w - thick, h - arm)] {
                draw_rect(buf, w, h, x0, y0, thick, arm, 245, 197, 66, 150);
            }
            let tick = arm / 3;
            for (x0, y0) in [
                (arm, 0),
                (w - arm - tick, 0),
                (arm, h - thick),
                (w - arm - tick, h - thick),
            ] {
                draw_rect(buf, w, h, x0, y0, tick, thick, 0, 212, 255, 190);
            }
        }

        // Growing snowdrift accumulation on winter / christmas / blizzard
        if state.season.accumulates_on_panels() {
            draw_snow_drift(buf, w, h, state);
        }
        draw_companion(buf, w, h, state);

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
        let sync_path = preset_sync_path();
        let model = shared_effects();

        loop {
            if unsafe { IsWindow(owner) } == 0 {
                break;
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
            let focused = unsafe { GetForegroundWindow() } == owner;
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

            let stepped = has_rect
                && model
                    .with_mut(|st| {
                        if st.step_with_cursor(dt, focused, cursor) {
                            Some(st.clone())
                        } else {
                            None
                        }
                    })
                    .is_some_and(|snapshot| {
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
                            draw_frame(surf.as_mut_slice(), w, h, &snapshot);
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

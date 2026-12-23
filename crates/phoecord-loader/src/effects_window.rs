//! Seasonal & event ambient effects overlay for Mugcord (`mugcord_effects`).
//!
//! Uses a transparent, click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`)
//! popup owned by Discord's main window — identical in architecture to [`crate::oneko_window`].
//! Zero GPUI hooks, zero click/scroll interception, automatic hide/sleep when minimized or
//! unfocused, and a single reused DIB section at 30 FPS (`FPS_CAP`).

pub const ID: &str = phoecord_plugins::mugcord_effects::PLUGIN_ID;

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
        DEFAULT_PARTICLES, EffectsState, FPS_CAP, MAX_PARTICLES_CAP, Season, shared_effects,
    };
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        HWND, LPARAM, LRESULT, POINT, RECT, SIZE as WSIZE, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        ClientToScreen, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, HDC, HGDIOBJ, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GW_OWNER,
        GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, GetWindow, IsIconic,
        IsWindow, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, RegisterClassExW, SW_HIDE,
        SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow,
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
            Season::Winter => (235, 245, 255),
            Season::Spring => {
                if idx % 3 == 0 {
                    (230, 184, 76) // warm gold accent
                } else {
                    (247, 184, 204) // sakura pink
                }
            }
            Season::Summer => {
                if idx % 2 == 0 {
                    (59, 255, 156) // spirit jade firefly
                } else {
                    (245, 215, 127) // warm lantern gold
                }
            }
            Season::Autumn => match idx % 3 {
                0 => (230, 154, 58),
                1 => (209, 92, 62),
                _ => (230, 184, 76),
            },
            Season::Storm => (140, 210, 230),
            Season::Kyoshi => {
                if idx % 3 == 0 {
                    (230, 184, 76) // War-Fan Gold dust
                } else {
                    (59, 255, 156) // Spirit Jade wisp
                }
            }
            Season::Celebration => match idx % 3 {
                0 => (230, 184, 76),
                1 => (59, 255, 156),
                _ => (247, 184, 204),
            },
            Season::Off => (0, 0, 0),
        }
    }

    /// Premultiplied BGRA pixel blend (`src` over transparent buffer).
    #[inline]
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

    fn draw_frame(buf: &mut [u8], w: i32, h: i32, state: &EffectsState) {
        buf.fill(0);
        if state.season == Season::Off || w <= 0 || h <= 0 {
            return;
        }

        // Subtle winter snow-cap along top window border (never covers UI controls)
        if state.season.accumulates_on_panels() {
            for x in 0..w {
                let wave = ((x as f32 * 0.04).sin() + 1.0) * 1.2;
                let cap_h = (1.5 + wave) as i32;
                for y in 0..cap_h.min(h) {
                    let a = if y == 0 { 95 } else { 55 };
                    blend_pixel(buf, w, h, x, y, 235, 245, 255, a);
                }
            }
        }

        for (i, p) in state.particles.iter().enumerate() {
            let cx = (p.x * w as f32) as i32;
            let cy = (p.y * h as f32) as i32;
            let (r, g, b) = season_rgb(state.season, i);
            let a = (p.alpha * 255.0).clamp(10.0, 180.0) as u8;

            if state.season == Season::Storm {
                // Diagonal rain streak
                let len = (p.size * 3.0) as i32;
                for step in 0..len {
                    blend_pixel(buf, w, h, cx - step / 3, cy + step, r, g, b, a);
                }
            } else {
                // Soft circular particle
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
                CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0)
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
            let preset = table
                .get("preset")
                .and_then(|v| v.as_str())
                .unwrap_or("auto");
            s.season = Season::from_preset(preset, 12);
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
        log.log("mugcord_effects: overlay started (click-through, 30 FPS cap)");

        let mut surface: Option<DibSurface> = None;
        let mut shown = false;
        let mut last = Instant::now();
        let model = shared_effects();

        loop {
            if unsafe { IsWindow(owner) } == 0 {
                break;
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

            let stepped = visible
                && model.with_mut(|st| {
                    if st.step(dt, focused) {
                        Some(st.clone())
                    } else {
                        None
                    }
                })
                .is_some_and(|snapshot| {
                    let mut rc: RECT = unsafe { std::mem::zeroed() };
                    if unsafe { GetClientRect(owner, &mut rc) } == 0 {
                        return false;
                    }
                    let w = (rc.right - rc.left).max(1);
                    let h = (rc.bottom - rc.top).max(1);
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
                                hwnd,
                                screen_dc,
                                &pt,
                                &size,
                                surf.hdc,
                                &src_pt,
                                0,
                                &blend,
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

//! Screen capture + QR detection used to pair with Clip Studio Paint's
//! Companion Mode. CSP displays a QR code containing its local port and
//! one-time password; we capture each monitor with GDI and decode with rqrr.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;

    type Hdc = *mut c_void;
    type Hbitmap = *mut c_void;
    type Hgdiobj = *mut c_void;
    type Hmonitor = *mut c_void;
    type Bool = i32;
    type Uint = u32;
    type Dword = u32;
    type Lparam = isize;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 3],
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: *mut c_void) -> Hdc;
        fn ReleaseDC(hwnd: *mut c_void, hdc: Hdc) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn EnumDisplayMonitors(
            hdc: Hdc,
            clip: *const Rect,
            callback: Option<unsafe extern "system" fn(Hmonitor, Hdc, *mut Rect, Lparam) -> Bool>,
            data: Lparam,
        ) -> Bool;
        fn GetMonitorInfoW(monitor: Hmonitor, info: *mut MonitorInfo) -> Bool;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn CreateCompatibleBitmap(hdc: Hdc, width: i32, height: i32) -> Hbitmap;
        fn SelectObject(hdc: Hdc, object: Hgdiobj) -> Hgdiobj;
        fn BitBlt(
            dest: Hdc,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            src: Hdc,
            src_x: i32,
            src_y: i32,
            rop: Dword,
        ) -> Bool;
        fn DeleteObject(object: Hgdiobj) -> Bool;
        fn DeleteDC(hdc: Hdc) -> Bool;
        fn GetDIBits(
            hdc: Hdc,
            bitmap: Hbitmap,
            start: Uint,
            lines: Uint,
            bits: *mut c_void,
            info: *mut BitmapInfo,
            usage: Uint,
        ) -> i32;
    }

    const SRCCOPY: Dword = 0x00CC_0020;
    const CAPTUREBLT: Dword = 0x4000_0000;
    const DIB_RGB_COLORS: Uint = 0;
    const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

    unsafe extern "system" fn monitor_proc(
        monitor: Hmonitor,
        _hdc: Hdc,
        _clip: *mut Rect,
        data: Lparam,
    ) -> Bool {
        let list = &mut *(data as *mut Vec<(Rect, bool)>);
        let mut info: MonitorInfo = std::mem::zeroed();
        info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            list.push((info.rc_monitor, info.dw_flags & MONITORINFOF_PRIMARY != 0));
        }
        1
    }

    fn monitors() -> Vec<Rect> {
        let mut found: Vec<(Rect, bool)> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                ptr::null_mut(),
                ptr::null(),
                Some(monitor_proc),
                &mut found as *mut Vec<(Rect, bool)> as Lparam,
            );
        }

        if found.is_empty() {
            unsafe {
                let width = GetSystemMetrics(0);
                let height = GetSystemMetrics(1);
                if width > 0 && height > 0 {
                    found.push((
                        Rect {
                            left: 0,
                            top: 0,
                            right: width,
                            bottom: height,
                        },
                        true,
                    ));
                }
            }
        }

        found.sort_by_key(|(_, primary)| !*primary);
        found.into_iter().map(|(rect, _)| rect).collect()
    }

    fn scan_rect(rect: Rect) -> Result<Option<String>, String> {
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return Ok(None);
        }
        let (w, h) = (width as usize, height as usize);

        unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return Err("could not open the screen for capture".to_owned());
            }

            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err("could not prepare screen capture".to_owned());
            }

            let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
            if bitmap.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err("could not prepare screen capture".to_owned());
            }

            let old_object = SelectObject(mem_dc, bitmap);
            let copied = BitBlt(
                mem_dc,
                0,
                0,
                width,
                height,
                screen_dc,
                rect.left,
                rect.top,
                SRCCOPY | CAPTUREBLT,
            );
            SelectObject(mem_dc, old_object);

            let mut info = BitmapInfo {
                header: BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    bi_width: width,
                    bi_height: -height,
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                colors: [0; 3],
            };

            let mut pixels = vec![0u8; w * h * 4];
            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                height as u32,
                pixels.as_mut_ptr() as *mut c_void,
                &mut info,
                DIB_RGB_COLORS,
            );

            DeleteObject(bitmap);
            DeleteDC(mem_dc);
            ReleaseDC(ptr::null_mut(), screen_dc);

            if copied == 0 || lines == 0 {
                return Err("screen capture failed".to_owned());
            }

            Ok(decode_qr_from_bgra(&pixels, w, h))
        }
    }

    pub fn scan_once() -> Result<Option<String>, String> {
        let screens = monitors();
        if screens.is_empty() {
            return Err("no display found".to_owned());
        }

        let mut first_error: Option<String> = None;
        let mut any_success = false;

        for rect in screens {
            match scan_rect(rect) {
                Ok(Some(url)) => return Ok(Some(url)),
                Ok(None) => any_success = true,
                Err(err) => {
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
            }
        }

        if any_success {
            Ok(None)
        } else {
            Err(first_error.unwrap_or_else(|| "screen capture failed".to_owned()))
        }
    }

    /// Decodes a QR code from a 32-bit BGRA top-down buffer.
    pub fn decode_qr_from_bgra(pixels: &[u8], width: usize, height: usize) -> Option<String> {
        if width == 0 || height == 0 || pixels.len() < width * height * 4 {
            return None;
        }

        let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
            let index = (y * width + x) * 4;
            let b = pixels[index] as u32;
            let g = pixels[index + 1] as u32;
            let r = pixels[index + 2] as u32;
            ((r * 77 + g * 150 + b * 29) >> 8) as u8
        });

        for grid in prepared.detect_grids() {
            if let Ok((_, content)) = grid.decode() {
                if content.contains("companion.clip-studio.com") {
                    return Some(content);
                }
            }
        }
        None
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn scan_once() -> Result<Option<String>, String> {
        Err("CSP Companion Mode is only supported on Windows".to_owned())
    }

    pub fn decode_qr_from_bgra(_pixels: &[u8], _width: usize, _height: usize) -> Option<String> {
        None
    }
}

#[cfg(test)]
pub use imp::decode_qr_from_bgra;
pub use imp::scan_once;

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_generated_qr_from_bgra() {
        // Build a QR for a realistic CSP companion URL and render it into a
        // plain black/white BGRA buffer with a quiet zone.
        let payload = "https://companion.clip-studio.com/rc/en-us?s=0011223344556677";
        let code = qrcode::QrCode::new(payload).unwrap();
        let modules = code.width();
        let scale = 6usize;
        let quiet = 4usize;
        let side = (modules + quiet * 2) * scale;

        let mut pixels = vec![255u8; side * side * 4];
        let bits = code.to_colors();
        for y in 0..modules {
            for x in 0..modules {
                let dark = bits[y * modules + x] == qrcode::Color::Dark;
                for sy in 0..scale {
                    for sx in 0..scale {
                        let px = (x + quiet) * scale + sx;
                        let py = (y + quiet) * scale + sy;
                        let index = (py * side + px) * 4;
                        let value = if dark { 0 } else { 255 };
                        pixels[index] = value;
                        pixels[index + 1] = value;
                        pixels[index + 2] = value;
                    }
                }
            }
        }

        let decoded = crate::csp::scan::decode_qr_from_bgra(&pixels, side, side);
        assert_eq!(decoded.as_deref(), Some(payload));
    }
}

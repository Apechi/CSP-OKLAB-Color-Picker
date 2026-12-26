//! Windows integration: screen picking, clipboard, global hotkey, window placement.
//!
//! The picker uses a low-level mouse hook while active so the click that samples
//! a pixel never reaches the drawing app underneath. That matters for Clip Studio
//! Paint: clicking the canvas to pick a color must not leave a brush mark.

#[derive(Debug, Clone, Copy)]
pub enum Event {
    HotkeyRegistered(bool),
    Hotkey,
    Picked(Option<[u8; 3]>),
}

pub const HOTKEY_HINT: &str = "Ctrl+Alt+C";

#[cfg(windows)]
mod imp {
    use super::Event;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    type Hwnd = *mut c_void;
    type Hdc = *mut c_void;
    type Handle = *mut c_void;
    type Hinstance = *mut c_void;
    type Hook = *mut c_void;
    type Hmonitor = *mut c_void;
    type Bool = i32;
    type Uint = u32;
    type Dword = u32;
    type Wparam = usize;
    type Lparam = isize;
    type Lresult = isize;
    type HookProc = Option<unsafe extern "system" fn(i32, Wparam, Lparam) -> Lresult>;
    type SubclassProc =
        Option<unsafe extern "system" fn(Hwnd, Uint, Wparam, Lparam, usize, usize) -> Lresult>;

    static TRACKED_POINTER: AtomicU64 = AtomicU64::new(0);
    static POINTER_POS: AtomicU64 = AtomicU64::new(0);
    static POINTER_VALID: AtomicBool = AtomicBool::new(false);
    static PRESS_POS: AtomicU64 = AtomicU64::new(0);
    static PRESS_VALID: AtomicBool = AtomicBool::new(false);

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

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
        cb_size: Uint,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: Dword,
    }

    #[repr(C)]
    struct PointerInfo {
        pointer_type: i32,
        pointer_id: u32,
        frame_id: u32,
        pointer_flags: u32,
        source_device: Handle,
        hwnd_target: Hwnd,
        pt_pixel_location: Point,
        pt_himetric_location: Point,
        pt_pixel_location_raw: Point,
        pt_himetric_location_raw: Point,
        dw_time: Dword,
        history_count: u32,
        input_data: i32,
        dw_key_states: Dword,
        performance_count: u64,
        button_change_type: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: Uint,
        w_param: Wparam,
        l_param: Lparam,
        time: Dword,
        pt: Point,
        l_private: Dword,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> Bool;
        fn GetAsyncKeyState(v_key: i32) -> i16;
        fn GetDC(hwnd: Hwnd) -> Hdc;
        fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
        fn RegisterHotKey(hwnd: Hwnd, id: i32, modifiers: Uint, vk: Uint) -> Bool;
        fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> Bool;
        fn PeekMessageW(
            lp_msg: *mut Msg,
            hwnd: Hwnd,
            filter_min: Uint,
            filter_max: Uint,
            remove_msg: Uint,
        ) -> Bool;
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: HookProc,
            hmod: Hinstance,
            thread_id: Dword,
        ) -> Hook;
        fn UnhookWindowsHookEx(hook: Hook) -> Bool;
        fn CallNextHookEx(hook: Hook, code: i32, w_param: Wparam, l_param: Lparam) -> Lresult;
        fn GetModuleHandleW(module_name: *const u16) -> Hinstance;
        fn GetSystemMetrics(index: i32) -> i32;
        fn GetDpiForSystem() -> Uint;
        fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> Bool;
        fn SetWindowPos(
            hwnd: Hwnd,
            insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: Uint,
        ) -> Bool;
        fn GetPointerInfo(pointer_id: u32, pointer_info: *mut PointerInfo) -> Bool;
        fn MonitorFromWindow(hwnd: Hwnd, flags: Uint) -> Hmonitor;
        fn GetMonitorInfoW(monitor: Hmonitor, info: *mut MonitorInfo) -> Bool;
        fn SystemParametersInfoW(
            action: Uint,
            param: Uint,
            pv_param: *mut c_void,
            win_ini: Uint,
        ) -> Bool;
        fn OpenClipboard(hwnd: Hwnd) -> Bool;
        fn EmptyClipboard() -> Bool;
        fn SetClipboardData(format: Uint, mem: Handle) -> Handle;
        fn CloseClipboard() -> Bool;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn GetPixel(hdc: Hdc, x: i32, y: i32) -> u32;
    }

    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(hwnd: Hwnd, proc: SubclassProc, id: usize, ref_data: usize) -> Bool;
        fn DefSubclassProc(hwnd: Hwnd, msg: Uint, w_param: Wparam, l_param: Lparam) -> Lresult;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: Uint, bytes: usize) -> Handle;
        fn GlobalLock(mem: Handle) -> *mut c_void;
        fn GlobalUnlock(mem: Handle) -> Bool;
        fn GlobalFree(mem: Handle) -> Handle;
    }

    const VK_LBUTTON: i32 = 0x01;
    const VK_RBUTTON: i32 = 0x02;
    const VK_ESCAPE: i32 = 0x1B;
    const VK_C: Uint = 0x43;

    const MOD_ALT: Uint = 0x0001;
    const MOD_CONTROL: Uint = 0x0002;
    const MOD_NOREPEAT: Uint = 0x4000;

    const WM_LBUTTONDOWN: Uint = 0x0201;
    const WM_LBUTTONUP: Uint = 0x0202;
    const WM_RBUTTONDOWN: Uint = 0x0204;
    const WM_RBUTTONUP: Uint = 0x0205;
    const WM_HOTKEY: Uint = 0x0312;
    const WM_POINTERUPDATE: Uint = 0x0245;
    const WM_POINTERDOWN: Uint = 0x0246;
    const WM_POINTERUP: Uint = 0x0247;

    const SWP_NOSIZE: Uint = 0x0001;
    const SWP_NOZORDER: Uint = 0x0004;
    const SWP_NOACTIVATE: Uint = 0x0010;
    const POINTER_SUBCLASS_ID: usize = 0x4F4B;

    const PM_NOREMOVE: Uint = 0x0000;
    const PM_REMOVE: Uint = 0x0001;

    const WH_MOUSE_LL: i32 = 14;
    const HOTKEY_ID: i32 = 0x4F4B; // "OK"

    const CF_UNICODETEXT: Uint = 13;
    const GMEM_MOVEABLE: Uint = 0x0002;
    const MONITOR_DEFAULTTONEAREST: Uint = 0x0000_0002;
    const SPI_GETWORKAREA: Uint = 0x0030;

    const BTN_LEFT: u8 = 1;
    const BTN_RIGHT: u8 = 2;

    /// A pick lasts only until the user clicks or cancels. No timeout: the user
    /// may take as long as they like to find the pixel they want.
    pub fn spawn_picker(tx: Sender<Event>, ctx: eframe::egui::Context) {
        thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(pick_blocking));
            let result = outcome.unwrap_or(None);
            let _ = tx.send(Event::Picked(result));
            ctx.request_repaint();
        });
    }

    pub fn spawn_hotkey_listener(tx: Sender<Event>, ctx: eframe::egui::Context) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = Arc::clone(&stop);

        thread::spawn(move || unsafe {
            let mut msg = zeroed_msg();
            // Make sure the thread has a message queue before registering.
            let _ = PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);

            let registered = RegisterHotKey(
                ptr::null_mut(),
                HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_C,
            ) != 0;
            let _ = tx.send(Event::HotkeyRegistered(registered));
            ctx.request_repaint();

            if !registered {
                return;
            }

            while !stop_in_thread.load(Ordering::Relaxed) {
                while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_HOTKEY && msg.w_param == HOTKEY_ID as Wparam {
                        let _ = tx.send(Event::Hotkey);
                        ctx.request_repaint();
                    }
                }
                thread::sleep(Duration::from_millis(12));
            }

            UnregisterHotKey(ptr::null_mut(), HOTKEY_ID);
        });

        stop
    }

    /// Place the palette near the top-right of the primary work area.
    pub fn default_position(window_w: f32, _window_h: f32) -> [f32; 2] {
        unsafe {
            let mut work = Rect::default();
            let has_work =
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut Rect as *mut c_void, 0)
                    != 0;
            let dpi = (GetDpiForSystem().max(96)) as f32 / 96.0;

            let (left, top, right) = if has_work {
                (
                    work.left as f32 / dpi,
                    work.top as f32 / dpi,
                    work.right as f32 / dpi,
                )
            } else {
                (0.0, 0.0, GetSystemMetrics(0) as f32 / dpi)
            };

            let x = (right - window_w - 24.0).max(left + 8.0);
            let y = top + 24.0;
            [x, y]
        }
    }

    /// Given a desired window size in egui points, return a new outer position
    /// (in points) if the window needs to move to stay inside its monitor's
    /// work area. Returns `None` when the current position already fits.
    pub fn fit_window_position(
        hwnd: isize,
        desired_size: [f32; 2],
        pixels_per_point: f32,
    ) -> Option<[f32; 2]> {
        if hwnd == 0
            || !pixels_per_point.is_finite()
            || pixels_per_point <= 0.0
            || !desired_size[0].is_finite()
            || !desired_size[1].is_finite()
        {
            return None;
        }

        unsafe {
            let mut rect = Rect::default();
            if GetWindowRect(hwnd as Hwnd, &mut rect) == 0 {
                return None;
            }

            let monitor = MonitorFromWindow(hwnd as Hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() {
                return None;
            }

            let mut info: MonitorInfo = std::mem::zeroed();
            info.cb_size = std::mem::size_of::<MonitorInfo>() as Uint;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }

            let width = (desired_size[0] * pixels_per_point).round() as i32;
            let height = (desired_size[1] * pixels_per_point).round() as i32;
            let mut x = rect.left;
            let mut y = rect.top;

            if x + width > info.rc_work.right {
                x = info.rc_work.right - width;
            }
            if y + height > info.rc_work.bottom {
                y = info.rc_work.bottom - height;
            }
            if x < info.rc_work.left {
                x = info.rc_work.left;
            }
            if y < info.rc_work.top {
                y = info.rc_work.top;
            }

            if x == rect.left && y == rect.top {
                None
            } else {
                Some([x as f32 / pixels_per_point, y as f32 / pixels_per_point])
            }
        }
    }

    /// Cursor position in physical screen pixels.
    pub fn cursor_position() -> Option<[f32; 2]> {
        unsafe {
            let mut point = Point::default();
            if GetCursorPos(&mut point) == 0 {
                None
            } else {
                Some([point.x as f32, point.y as f32])
            }
        }
    }

    fn pack_point(point: Point) -> u64 {
        ((point.x as u32 as u64) << 32) | point.y as u32 as u64
    }

    fn unpack_point(value: u64) -> [f32; 2] {
        [
            ((value >> 32) as u32 as i32) as f32,
            (value as u32 as i32) as f32,
        ]
    }

    /// Tracks the active pen/touch pointer in absolute screen pixels. Winit's
    /// touch events only carry window-local coordinates, which lag behind
    /// asynchronous window moves and make the drag jitter.
    unsafe extern "system" fn pointer_subclass_proc(
        hwnd: Hwnd,
        msg: Uint,
        w_param: Wparam,
        l_param: Lparam,
        _id: usize,
        _ref_data: usize,
    ) -> Lresult {
        if matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
            let pointer_id = (w_param & 0xFFFF) as u32;
            let slot = pointer_id as u64 + 1;
            if msg == WM_POINTERDOWN {
                let active = TRACKED_POINTER.load(Ordering::Acquire);
                if active == 0 || active == slot {
                    TRACKED_POINTER.store(slot, Ordering::Release);
                } else {
                    // Replace a tracked pointer that is no longer in contact.
                    let mut old: PointerInfo = std::mem::zeroed();
                    let in_contact = GetPointerInfo((active - 1) as u32, &mut old) != 0
                        && (old.pointer_flags & 0x0000_0004) != 0;
                    if !in_contact {
                        TRACKED_POINTER.store(slot, Ordering::Release);
                    }
                }
            }
            if TRACKED_POINTER.load(Ordering::Acquire) == slot {
                let mut info: PointerInfo = std::mem::zeroed();
                if GetPointerInfo(pointer_id, &mut info) != 0 {
                    let packed = pack_point(info.pt_pixel_location);
                    POINTER_POS.store(packed, Ordering::Relaxed);
                    POINTER_VALID.store(true, Ordering::Release);
                    if msg == WM_POINTERDOWN {
                        PRESS_POS.store(packed, Ordering::Relaxed);
                        PRESS_VALID.store(true, Ordering::Release);
                    }
                }
                if msg == WM_POINTERUP {
                    TRACKED_POINTER.store(0, Ordering::Release);
                }
            }
        }
        DefSubclassProc(hwnd, msg, w_param, l_param)
    }

    pub fn track_pointer(hwnd: isize) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe {
            SetWindowSubclass(
                hwnd as Hwnd,
                Some(pointer_subclass_proc),
                POINTER_SUBCLASS_ID,
                0,
            ) != 0
        }
    }

    pub fn tracked_pointer_position() -> Option<[f32; 2]> {
        POINTER_VALID
            .load(Ordering::Acquire)
            .then(|| unpack_point(POINTER_POS.load(Ordering::Relaxed)))
    }

    pub fn tracked_press_position() -> Option<[f32; 2]> {
        PRESS_VALID
            .load(Ordering::Acquire)
            .then(|| unpack_point(PRESS_POS.load(Ordering::Relaxed)))
    }

    pub fn window_outer_position(hwnd: isize) -> Option<[f32; 2]> {
        if hwnd == 0 {
            return None;
        }
        unsafe {
            let mut rect = Rect::default();
            if GetWindowRect(hwnd as Hwnd, &mut rect) == 0 {
                None
            } else {
                Some([rect.left as f32, rect.top as f32])
            }
        }
    }

    /// Moves the window synchronously in physical pixels.
    pub fn move_window_to(hwnd: isize, x: f32, y: f32) -> bool {
        if hwnd == 0 || !x.is_finite() || !y.is_finite() {
            return false;
        }
        unsafe {
            SetWindowPos(
                hwnd as Hwnd,
                ptr::null_mut(),
                x.round() as i32,
                y.round() as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) != 0
        }
    }

    pub fn copy_text(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let mut opened = false;
            for _ in 0..6 {
                if OpenClipboard(ptr::null_mut()) != 0 {
                    opened = true;
                    break;
                }
                thread::sleep(Duration::from_millis(8));
            }
            if !opened {
                return false;
            }

            if EmptyClipboard() == 0 {
                CloseClipboard();
                return false;
            }

            let bytes = wide.len() * std::mem::size_of::<u16>();
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if mem.is_null() {
                CloseClipboard();
                return false;
            }

            let dst = GlobalLock(mem) as *mut u16;
            if dst.is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return false;
            }
            ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            GlobalUnlock(mem);

            if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return false;
            }

            CloseClipboard();
            true
        }
    }

    fn zeroed_msg() -> Msg {
        // SAFETY: MSG is a plain C struct; zero is its documented initial state.
        unsafe { std::mem::zeroed() }
    }

    fn key_down(vk: i32) -> bool {
        // SAFETY: GetAsyncKeyState has no pointer arguments.
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }

    fn read_screen_pixel(x: i32, y: i32) -> Option<[u8; 3]> {
        unsafe {
            let hdc = GetDC(ptr::null_mut());
            if hdc.is_null() {
                return None;
            }
            let color = GetPixel(hdc, x, y);
            ReleaseDC(ptr::null_mut(), hdc);

            if color == 0xFFFF_FFFF {
                None
            } else {
                Some([
                    (color & 0xFF) as u8,
                    ((color >> 8) & 0xFF) as u8,
                    ((color >> 16) & 0xFF) as u8,
                ])
            }
        }
    }

    fn read_cursor_pixel() -> Option<[u8; 3]> {
        unsafe {
            let mut pt = Point::default();
            if GetCursorPos(&mut pt) == 0 {
                return None;
            }
            read_screen_pixel(pt.x, pt.y)
        }
    }

    fn pump_messages() {
        unsafe {
            let mut msg = zeroed_msg();
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {}
        }
    }

    #[derive(Default)]
    struct PickState {
        result: Option<Option<[u8; 3]>>,
        /// Buttons whose down event we swallowed and whose up event must be swallowed too.
        swallow: u8,
        done: bool,
    }

    thread_local! {
        static PICK: RefCell<PickState> = RefCell::new(PickState::default());
    }

    unsafe extern "system" fn mouse_hook_proc(
        code: i32,
        w_param: Wparam,
        l_param: Lparam,
    ) -> Lresult {
        if code >= 0 {
            let message = w_param as Uint;
            match message {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                    let is_left = message == WM_LBUTTONDOWN;
                    // Sample before returning so the pixel is what the user saw.
                    let sampled = if is_left { read_cursor_pixel() } else { None };

                    PICK.with(|cell| {
                        let mut state = cell.borrow_mut();
                        if !state.done {
                            state.done = true;
                            state.result = Some(sampled);
                        }
                        state.swallow |= if is_left { BTN_LEFT } else { BTN_RIGHT };
                    });

                    // Swallow the click: never draw a brush stroke in CSP.
                    return 1;
                }
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    let bit = if message == WM_LBUTTONUP {
                        BTN_LEFT
                    } else {
                        BTN_RIGHT
                    };
                    let was_swallowed = PICK.with(|cell| {
                        let mut state = cell.borrow_mut();
                        let was = state.swallow & bit != 0;
                        state.swallow &= !bit;
                        was
                    });
                    if was_swallowed {
                        return 1;
                    }
                }
                _ => {}
            }
        }

        CallNextHookEx(ptr::null_mut(), code, w_param, l_param)
    }

    struct HookGuard(Hook);

    impl Drop for HookGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    UnhookWindowsHookEx(self.0);
                }
            }
        }
    }

    fn pick_blocking() -> Option<[u8; 3]> {
        // Let the palette finish hiding before the hook can sample the pointer.
        thread::sleep(Duration::from_millis(130));

        unsafe {
            PICK.with(|cell| *cell.borrow_mut() = PickState::default());

            let hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse_hook_proc),
                GetModuleHandleW(ptr::null()),
                0,
            );
            if hook.is_null() {
                // Extremely unlikely, but still give the user a working picker.
                return pick_polling();
            }
            let _guard = HookGuard(hook);

            loop {
                pump_messages();

                if PICK.with(|cell| cell.borrow().done) {
                    break;
                }
                if key_down(VK_ESCAPE) {
                    PICK.with(|cell| {
                        let mut state = cell.borrow_mut();
                        if !state.done {
                            state.done = true;
                            state.result = Some(None);
                        }
                    });
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }

            // Keep swallowing until the matching button-up arrives, so the app
            // underneath never sees a stray mouse-up. Bounded in case it never comes.
            let deadline = Instant::now() + Duration::from_millis(500);
            loop {
                pump_messages();
                let swallow = PICK.with(|cell| cell.borrow().swallow);
                if swallow == 0 || Instant::now() >= deadline {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }

            PICK.with(|cell| cell.borrow_mut().result.take().flatten())
        }
    }

    /// Fallback path if the hook cannot be installed.
    fn pick_polling() -> Option<[u8; 3]> {
        while key_down(VK_LBUTTON) {
            if key_down(VK_ESCAPE) || key_down(VK_RBUTTON) {
                return None;
            }
            thread::sleep(Duration::from_millis(8));
        }

        loop {
            if key_down(VK_ESCAPE) || key_down(VK_RBUTTON) {
                return None;
            }
            if key_down(VK_LBUTTON) {
                return read_cursor_pixel();
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Event;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    pub fn spawn_picker(tx: Sender<Event>, ctx: eframe::egui::Context) {
        let _ = tx.send(Event::Picked(None));
        ctx.request_repaint();
    }

    pub fn spawn_hotkey_listener(tx: Sender<Event>, ctx: eframe::egui::Context) -> Arc<AtomicBool> {
        let _ = tx.send(Event::HotkeyRegistered(false));
        ctx.request_repaint();
        Arc::new(AtomicBool::new(false))
    }

    pub fn default_position(_window_w: f32, _window_h: f32) -> [f32; 2] {
        [96.0, 96.0]
    }

    pub fn fit_window_position(
        _hwnd: isize,
        _desired_size: [f32; 2],
        _pixels_per_point: f32,
    ) -> Option<[f32; 2]> {
        None
    }

    pub fn cursor_position() -> Option<[f32; 2]> {
        None
    }

    pub fn track_pointer(_hwnd: isize) -> bool {
        false
    }

    pub fn tracked_pointer_position() -> Option<[f32; 2]> {
        None
    }

    pub fn tracked_press_position() -> Option<[f32; 2]> {
        None
    }

    pub fn window_outer_position(_hwnd: isize) -> Option<[f32; 2]> {
        None
    }

    pub fn move_window_to(_hwnd: isize, _x: f32, _y: f32) -> bool {
        false
    }

    pub fn copy_text(_text: &str) -> bool {
        false
    }
}

pub use imp::{
    copy_text, cursor_position, default_position, fit_window_position, move_window_to,
    spawn_hotkey_listener, spawn_picker, track_pointer, tracked_pointer_position,
    tracked_press_position, window_outer_position,
};

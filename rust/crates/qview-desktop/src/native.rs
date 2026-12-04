//! Windows raster presenter: no OpenGL context or UI font atlas on the startup path.
//! The UI thread owns all HWND/GDI handles. Worker callbacks only post a message.
use crate::bitmap::Bitmap;
use crate::surface::BackBuffer;
use qview_core::{
    album::{Album, EXTENSIONS},
    decode::DecodedImage,
    loader::Loader,
    view::{Transform, fit_scale},
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    num::NonZeroIsize,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicIsize, Ordering},
    },
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const READY: u32 = WM_APP + 1;
const ERROR: u32 = WM_APP + 2;
const OPEN: usize = 100;
const RELOAD: usize = 101;
const EXIT: usize = 102;
const PREVIOUS: usize = 110;
const NEXT: usize = 111;
const FIRST: usize = 112;
const LAST: usize = 113;
const FIT: usize = 120;
const ACTUAL: usize = 121;
const ZOOM_IN: usize = 122;
const ZOOM_OUT: usize = 123;
const ROTATE_RIGHT: usize = 124;
const ROTATE_LEFT: usize = 125;
const MIRROR: usize = 126;
const FLIP: usize = 127;
const FULLSCREEN: usize = 128;
const PIN: usize = 129;
const LOOP: usize = 130;
const SMOOTH: usize = 131;
const DEFAULT_APP: usize = 132;
const HELP: usize = 140;
const CLEAR_RECENTS: usize = 150;
const RECENT_BASE: usize = 200;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    loop_folder: bool,
    smooth: bool,
    recents: Vec<PathBuf>,
    rect: Option<[i32; 4]>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            loop_folder: true,
            smooth: true,
            recents: vec![],
            rect: None,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|path| PathBuf::from(path).join("qView++/native-settings.json"))
}

fn load_settings() -> Settings {
    let current = settings_path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok());
    let legacy = || {
        let path = PathBuf::from(std::env::var_os("APPDATA")?).join("qView++/data/app.ron");
        parse_legacy_settings(&std::fs::read_to_string(path).ok()?)
    };
    let mut settings = current.or_else(legacy).unwrap_or_default();
    settings.recents.truncate(10);
    settings
}

fn parse_legacy_settings(text: &str) -> Option<Settings> {
    let values: std::collections::HashMap<String, String> = ron::from_str(text).ok()?;
    ron::from_str(values.get("qview-rust-settings-v1")?).ok()
}

struct App {
    hwnd: HWND,
    wake: Arc<AtomicIsize>,
    loader: Loader,
    album: Option<Album>,
    image: Option<Arc<DecodedImage>>,
    bitmap: Option<Bitmap>,
    back_buffer: BackBuffer,
    pinned: bool,
    path: Option<PathBuf>,
    loading: bool,
    transform: Transform,
    fit: bool,
    scale: f32,
    pan: [f32; 2],
    drag: Option<[i32; 2]>,
    fullscreen: Option<WINDOWPLACEMENT>,
    settings: Settings,
    menu: HMENU,
    recent_menu: HMENU,
    error: Option<String>,
    probe: Option<(PathBuf, Instant)>,
    probed: bool,
}

impl App {
    fn new(initial: Option<PathBuf>, started: Instant) -> Result<Self, String> {
        let wake = Arc::new(AtomicIsize::new(0));
        let notify = wake.clone();
        let loader = Loader::new(move || {
            let hwnd = notify.load(Ordering::Acquire);
            if hwnd != 0 {
                // Posting does not dereference an HWND; the UI zeros it before destruction.
                unsafe {
                    PostMessageW(hwnd as HWND, READY, 0, 0);
                }
            }
        })?;
        let settings = load_settings();
        let mut app = Self {
            hwnd: null_mut(),
            wake,
            loader,
            album: None,
            image: None,
            bitmap: None,
            back_buffer: BackBuffer::default(),
            pinned: false,
            path: None,
            loading: false,
            transform: Transform::default(),
            fit: true,
            scale: 1.0,
            pan: [0.0; 2],
            drag: None,
            fullscreen: None,
            settings,
            menu: null_mut(),
            recent_menu: null_mut(),
            error: None,
            probe: std::env::var_os("QVIEW_NATIVE_STARTUP_REPORT")
                .map(|path| (path.into(), started)),
            probed: false,
        };
        if let Some(path) = initial {
            app.open(path, false);
        }
        Ok(app)
    }

    fn open(&mut self, path: PathBuf, reload: bool) {
        // Software drawing is not constrained by an uninitialized GPU texture limit.
        self.loader.request(path, 32768, reload);
        self.loading = true;
        self.error = None;
        if !self.hwnd.is_null() {
            self.title();
            self.invalidate();
        }
    }

    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn poll(&mut self) {
        let Some(completion) = self.loader.poll() else {
            return;
        };
        self.loading = false;
        match completion.result {
            Ok(loaded) => {
                let path = loaded.album.files[loaded.album.index].clone();
                self.transform = Transform::default();
                self.bitmap = Some(Bitmap::from_image(&loaded.image, self.transform));
                self.image = Some(loaded.image);
                self.album = Some(loaded.album);
                self.path = Some(path.clone());
                self.fit = true;
                self.pan = [0.0; 2];
                self.settings.recents.retain(|entry| entry != &path);
                self.settings.recents.insert(0, path);
                self.settings.recents.truncate(10);
                self.refresh_recents();
            }
            Err(error) => {
                self.error = Some(format!("{}\n{error}", completion.path.display()));
                if let (Some(album), Some(path)) = (&mut self.album, &self.path)
                    && let Some(index) = album.files.iter().position(|p| p == path)
                {
                    album.index = index;
                }
                unsafe {
                    PostMessageW(self.hwnd, ERROR, 0, 0);
                }
            }
        }
        self.title();
        self.invalidate();
    }

    fn title(&self) {
        let mut title = self
            .path
            .as_ref()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .unwrap_or_else(|| "qView++".into());
        if let (Some(image), Some(album)) = (&self.image, &self.album) {
            title.push_str(&format!(
                " — {} × {} — {:.0}% — {}/{} — qView++",
                image.width,
                image.height,
                self.scale * 100.0,
                album.index + 1,
                album.files.len()
            ));
        }
        if self.loading {
            title.push_str(" — Loading...");
        }
        if self.pinned {
            title.push_str(" — 置顶");
        }
        unsafe {
            SetWindowTextW(self.hwnd, wide(&title).as_ptr());
        }
    }

    fn client(&self) -> RECT {
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        rect
    }

    fn zoom(&mut self, factor: f32, point: [f32; 2]) {
        let rect = self.client();
        let center = [rect.right as f32 / 2.0, rect.bottom as f32 / 2.0];
        let old = self.scale;
        self.scale = (old * factor).clamp(0.01, 64.0);
        self.fit = false;
        for axis in 0..2 {
            let anchor = point[axis] - center[axis];
            self.pan[axis] = anchor - (anchor - self.pan[axis]) * (self.scale / old);
        }
        self.title();
        self.invalidate();
    }

    fn command(&mut self, command: usize) {
        match command {
            PIN => self.toggle_pin(),
            RELOAD => {
                if let Some(path) = self.path.clone() {
                    self.open(path, true);
                }
            }
            PREVIOUS | NEXT => {
                if let Some(path) = self.album.as_mut().and_then(|album| {
                    album.step(
                        if command == NEXT { 1 } else { -1 },
                        self.settings.loop_folder,
                    )
                }) {
                    self.open(path, false);
                }
            }
            FIRST | LAST => {
                if let Some(path) = self
                    .album
                    .as_mut()
                    .and_then(|album| album.edge(command == LAST))
                {
                    self.open(path, false);
                }
            }
            FIT => {
                self.fit = true;
                self.pan = [0.0; 2];
            }
            ACTUAL => {
                self.fit = false;
                self.scale = 1.0;
                self.pan = [0.0; 2];
            }
            ZOOM_IN | ZOOM_OUT => {
                let rect = self.client();
                self.zoom(
                    if command == ZOOM_IN { 1.25 } else { 0.8 },
                    [rect.right as f32 / 2.0, rect.bottom as f32 / 2.0],
                );
            }
            ROTATE_RIGHT | ROTATE_LEFT | MIRROR | FLIP => {
                match command {
                    ROTATE_RIGHT => self.transform.turns = (self.transform.turns + 1) % 4,
                    ROTATE_LEFT => self.transform.turns = (self.transform.turns + 3) % 4,
                    MIRROR => self.transform.mirror = !self.transform.mirror,
                    _ => self.transform.flip = !self.transform.flip,
                }
                if let Some(image) = &self.image {
                    self.bitmap = Some(Bitmap::from_image(image, self.transform));
                }
                self.fit = true;
                self.pan = [0.0; 2];
            }
            FULLSCREEN => self.toggle_fullscreen(),
            LOOP => self.settings.loop_folder = !self.settings.loop_folder,
            SMOOTH => self.settings.smooth = !self.settings.smooth,
            CLEAR_RECENTS => {
                self.settings.recents.clear();
                self.refresh_recents();
            }
            RECENT_BASE..=209 => {
                if let Some(path) = self.settings.recents.get(command - RECENT_BASE).cloned() {
                    self.open(path, false);
                }
            }
            _ => {}
        }
        unsafe {
            CheckMenuItem(
                self.menu,
                LOOP as u32,
                MF_BYCOMMAND
                    | if self.settings.loop_folder {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
            );
            CheckMenuItem(
                self.menu,
                SMOOTH as u32,
                MF_BYCOMMAND
                    | if self.settings.smooth {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
            );
        }
        self.title();
        self.invalidate();
    }

    fn toggle_pin(&mut self) {
        let requested = !self.pinned;
        unsafe {
            if SetWindowPos(
                self.hwnd,
                if requested {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            ) == 0
            {
                self.error = Some(format!(
                    "Cannot change window pin state: {}",
                    std::io::Error::last_os_error()
                ));
                PostMessageW(self.hwnd, ERROR, 0, 0);
                return;
            }
            self.pinned = requested;
            ModifyMenuW(
                self.menu,
                PIN as u32,
                MF_BYCOMMAND | MF_STRING | MF_RIGHTJUSTIFY,
                PIN,
                wide(if self.pinned {
                    "📌 取消置顶"
                } else {
                    "📌 置顶"
                })
                .as_ptr(),
            );
            CheckMenuItem(
                self.menu,
                PIN as u32,
                MF_BYCOMMAND
                    | if self.pinned {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
            );
            DrawMenuBar(self.hwnd);
        }
    }

    fn toggle_fullscreen(&mut self) {
        unsafe {
            if let Some(placement) = self.fullscreen.take() {
                SetWindowLongPtrW(
                    self.hwnd,
                    GWL_STYLE,
                    (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as isize,
                );
                SetMenu(self.hwnd, self.menu);
                SetWindowPlacement(self.hwnd, &placement);
                SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
            } else {
                let mut placement: WINDOWPLACEMENT = zeroed();
                placement.length = size_of::<WINDOWPLACEMENT>() as u32;
                GetWindowPlacement(self.hwnd, &mut placement);
                self.fullscreen = Some(placement);
                let mut monitor: MONITORINFO = zeroed();
                monitor.cbSize = size_of::<MONITORINFO>() as u32;
                GetMonitorInfoW(
                    MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                );
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as isize);
                SetMenu(self.hwnd, null_mut());
                let r = monitor.rcMonitor;
                SetWindowPos(
                    self.hwnd,
                    if self.pinned { HWND_TOPMOST } else { HWND_TOP },
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED,
                );
            }
        }
    }

    fn refresh_recents(&self) {
        if self.recent_menu.is_null() {
            return;
        }
        unsafe {
            while GetMenuItemCount(self.recent_menu) > 0 {
                DeleteMenu(self.recent_menu, 0, MF_BYPOSITION);
            }
            for (index, path) in self.settings.recents.iter().enumerate() {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .replace('&', "&&");
                AppendMenuW(
                    self.recent_menu,
                    MF_STRING,
                    RECENT_BASE + index,
                    wide(&name).as_ptr(),
                );
            }
            AppendMenuW(self.recent_menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                self.recent_menu,
                MF_STRING,
                CLEAR_RECENTS,
                wide("Clear history").as_ptr(),
            );
        }
    }

    fn paint(&mut self) {
        self.poll();
        unsafe {
            let mut paint: PAINTSTRUCT = zeroed();
            let window_dc = BeginPaint(self.hwnd, &mut paint);
            let rect = self.client();
            if rect.right <= 0 || rect.bottom <= 0 {
                EndPaint(self.hwnd, &paint);
                return;
            }
            let buffered = self.back_buffer.ensure(window_dc, rect.right, rect.bottom);
            let dc = buffered.unwrap_or(window_dc);
            let brush = CreateSolidBrush(25 | (25 << 8) | (27 << 16));
            // Background and image are composed off-screen. The window never
            // receives the intermediate cleared-black frame while dragging.
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
            if let Some(bitmap) = &self.bitmap {
                if self.fit {
                    self.scale = fit_scale(
                        [bitmap.width as f32, bitmap.height as f32],
                        [rect.right as f32, rect.bottom as f32],
                    );
                }
                let width = (bitmap.width as f32 * self.scale).round().max(1.0) as i32;
                let height = (bitmap.height as f32 * self.scale).round().max(1.0) as i32;
                let left = (rect.right - width) / 2 + self.pan[0].round() as i32;
                let top = (rect.bottom - height) / 2 + self.pan[1].round() as i32;
                let mut info: BITMAPINFO = zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bitmap.width,
                    biHeight: -bitmap.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..zeroed()
                };
                SetStretchBltMode(
                    dc,
                    if self.settings.smooth {
                        HALFTONE
                    } else {
                        COLORONCOLOR
                    },
                );
                SetBrushOrgEx(dc, 0, 0, null_mut());
                StretchDIBits(
                    dc,
                    left,
                    top,
                    width,
                    height,
                    0,
                    0,
                    bitmap.width,
                    bitmap.height,
                    bitmap.bgra.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            } else {
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0xdddddd);
                let text = wide(if self.loading {
                    "Loading image..."
                } else {
                    "Drop an image or folder here, or press Ctrl+O"
                });
                let mut text_rect = rect;
                DrawTextW(
                    dc,
                    text.as_ptr(),
                    -1,
                    &mut text_rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            if buffered.is_some() {
                let area = paint.rcPaint;
                BitBlt(
                    window_dc,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    dc,
                    area.left,
                    area.top,
                    SRCCOPY,
                );
            }
            EndPaint(self.hwnd, &paint);
            self.title();
            if self.bitmap.is_some()
                && !self.probed
                && let Some((path, started)) = &self.probe
            {
                GdiFlush();
                DwmFlush();
                let _ = std::fs::write(
                    path,
                    format!(
                        "{{\"first_image_present_ms\":{:.6},\"renderer\":\"win32-gdi\"}}",
                        started.elapsed().as_secs_f64() * 1000.0
                    ),
                );
                self.probed = true;
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
        }
    }

    fn save(&mut self) {
        if self.probe.is_some() {
            return;
        }
        if self.fullscreen.is_none() {
            let mut rect = RECT::default();
            unsafe {
                GetWindowRect(self.hwnd, &mut rect);
            }
            self.settings.rect = Some([
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
            ]);
        }
        if let Some(path) = settings_path()
            && let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_ok()
            && let Ok(json) = serde_json::to_vec_pretty(&self.settings)
        {
            // Same-directory staging avoids truncating settings if writing fails.
            let staged = path.with_extension("tmp");
            if std::fs::write(&staged, json).is_ok() {
                let _ = std::fs::rename(staged, path);
            }
        }
    }
}

struct NativeParent(HWND);
impl HasWindowHandle for NativeParent {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let handle =
            raw_window_handle::Win32WindowHandle::new(NonZeroIsize::new(self.0 as isize).unwrap());
        // The modal dialog's lifetime is contained within the owner window's message loop.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(handle.into()) })
    }
}
impl HasDisplayHandle for NativeParent {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(unsafe {
            raw_window_handle::DisplayHandle::borrow_raw(
                raw_window_handle::WindowsDisplayHandle::new().into(),
            )
        })
    }
}

fn menu_item(menu: HMENU, id: usize, label: &str) {
    unsafe {
        AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
    }
}
fn build_menu() -> (HMENU, HMENU) {
    unsafe {
        let root = CreateMenu();
        let file = CreatePopupMenu();
        let recents = CreatePopupMenu();
        let view = CreatePopupMenu();
        let settings = CreatePopupMenu();
        menu_item(file, OPEN, "Open...\tCtrl+O");
        AppendMenuW(file, MF_POPUP, recents as usize, wide("Recent").as_ptr());
        for (id, label) in [
            (RELOAD, "Reload\tF5"),
            (PREVIOUS, "Previous image\tLeft"),
            (NEXT, "Next image\tRight"),
            (FIRST, "First image\tHome"),
            (LAST, "Last image\tEnd"),
            (EXIT, "Close"),
        ] {
            menu_item(file, id, label);
        }
        for (id, label) in [
            (FIT, "Fit to window\tF"),
            (ACTUAL, "Actual size\t1"),
            (ZOOM_IN, "Zoom in\t+"),
            (ZOOM_OUT, "Zoom out\t-"),
            (ROTATE_RIGHT, "Rotate clockwise\tR"),
            (ROTATE_LEFT, "Rotate counterclockwise\tShift+R"),
            (MIRROR, "Mirror horizontally\tH"),
            (FLIP, "Flip vertically\tV"),
            (FULLSCREEN, "Fullscreen\tF11"),
        ] {
            menu_item(view, id, label);
        }
        menu_item(settings, LOOP, "Loop folders");
        menu_item(settings, SMOOTH, "Smooth scaling");
        menu_item(settings, DEFAULT_APP, "Set default image app...");
        AppendMenuW(root, MF_POPUP, file as usize, wide("File").as_ptr());
        AppendMenuW(root, MF_POPUP, view as usize, wide("View").as_ptr());
        AppendMenuW(root, MF_POPUP, settings as usize, wide("Settings").as_ptr());
        menu_item(root, HELP, "Help");
        AppendMenuW(
            root,
            MF_STRING | MF_RIGHTJUSTIFY,
            PIN,
            wide("📌 置顶").as_ptr(),
        );
        (root, recents)
    }
}

fn keyboard(key: usize, fullscreen: bool) -> Option<usize> {
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) < 0 };
    let control = unsafe { GetKeyState(VK_CONTROL as i32) < 0 };
    Some(match key as u16 {
        VK_LEFT => PREVIOUS,
        VK_RIGHT => NEXT,
        VK_HOME => FIRST,
        VK_END => LAST,
        VK_F5 => RELOAD,
        VK_F11 => FULLSCREEN,
        VK_ESCAPE if fullscreen => FULLSCREEN,
        0x4f if control => OPEN,
        0x54 if control => PIN,
        0x46 => FIT,
        0x31 => ACTUAL,
        0x52 => {
            if shift {
                ROTATE_LEFT
            } else {
                ROTATE_RIGHT
            }
        }
        0x48 => MIRROR,
        0x56 => FLIP,
        VK_OEM_PLUS | VK_ADD => ZOOM_IN,
        VK_OEM_MINUS | VK_SUBTRACT => ZOOM_OUT,
        _ => return None,
    })
}

fn coordinate(value: isize, high: bool) -> i32 {
    ((if high { value >> 16 } else { value }) as u16 as i16) as i32
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The RefCell lives in run() until the HWND has been destroyed. Reentrant native
    // calls never obtain a second mutable borrow; modal actions are dispatched outside it.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<App>;
        if pointer.is_null() {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        let cell = &*pointer;
        if message == WM_NCDESTROY {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        if message == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        if message == WM_GETMINMAXINFO {
            let limits = &mut *(lparam as *mut MINMAXINFO);
            limits.ptMinTrackSize = POINT { x: 480, y: 320 };
            return 0;
        }
        if message == WM_CLOSE {
            if let Ok(mut app) = cell.try_borrow_mut() {
                app.save();
                app.wake.store(0, Ordering::Release);
            }
            DestroyWindow(hwnd);
            return 0;
        }
        if message == WM_COMMAND && wparam & 0xffff == OPEN {
            let directory = cell.try_borrow().ok().and_then(|app| {
                app.path
                    .as_ref()
                    .and_then(|p| p.parent().map(PathBuf::from))
            });
            let parent = NativeParent(hwnd);
            let mut dialog = rfd::FileDialog::new()
                .add_filter("Images", EXTENSIONS)
                .add_filter("All files", &["*"])
                .set_parent(&parent);
            if let Some(path) = directory {
                dialog = dialog.set_directory(path);
            }
            if let Some(path) = dialog.pick_file()
                && let Ok(mut app) = cell.try_borrow_mut()
            {
                app.open(path, false);
            }
            return 0;
        }
        if message == ERROR {
            let error = cell
                .try_borrow_mut()
                .ok()
                .and_then(|mut app| app.error.take());
            if let Some(error) = error {
                MessageBoxW(
                    hwnd,
                    wide(&error).as_ptr(),
                    wide("Cannot open image").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            return 0;
        }
        if message == WM_COMMAND && wparam & 0xffff == HELP {
            MessageBoxW(hwnd,wide("qView++ native Windows viewer\n\nCtrl+O: Open\nLeft/Right/Home/End: Browse\nWheel/+/-: Zoom; drag: Pan\nF/Double click: Fit; 1: Actual size\nR/Shift+R: Rotate; H/V: Mirror/Flip\nF11/Escape: Fullscreen\nCtrl+T: Always on top\nF5: Reload\n\nPNG, JPEG, BMP, ICO, GIF/WebP first frame, TIFF first page.\nGPL-3.0; based on qView.").as_ptr(),wide("qView++ Help").as_ptr(),MB_OK);
            return 0;
        }
        if message == WM_COMMAND && wparam & 0xffff == DEFAULT_APP {
            if let Err(error) = crate::platform::open_default_apps() {
                MessageBoxW(
                    hwnd,
                    wide(&error).as_ptr(),
                    wide("qView++").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            return 0;
        }
        if message == WM_CONTEXTMENU {
            let menu = CreatePopupMenu();
            for (id, label) in [
                (OPEN, "Open..."),
                (PREVIOUS, "Previous image"),
                (NEXT, "Next image"),
                (FIT, "Fit to window"),
                (ACTUAL, "Actual size"),
                (ROTATE_RIGHT, "Rotate clockwise"),
                (MIRROR, "Mirror horizontally"),
                (FLIP, "Flip vertically"),
                (FULLSCREEN, "Fullscreen"),
            ] {
                menu_item(menu, id, label);
            }
            let mut point = POINT {
                x: coordinate(lparam, false),
                y: coordinate(lparam, true),
            };
            if point.x == -1 && point.y == -1 {
                GetCursorPos(&mut point);
            }
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            if selected != 0 {
                PostMessageW(hwnd, WM_COMMAND, selected as usize, 0);
            }
            return 0;
        }
        let Ok(mut app) = cell.try_borrow_mut() else {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        };
        match message {
            WM_PAINT => {
                app.paint();
                0
            }
            WM_ERASEBKGND => 1,
            READY => {
                app.poll();
                0
            }
            WM_SIZE => {
                app.invalidate();
                0
            }
            WM_KEYDOWN => {
                if let Some(command) = keyboard(wparam, app.fullscreen.is_some()) {
                    PostMessageW(hwnd, WM_COMMAND, command, 0);
                }
                0
            }
            WM_COMMAND => {
                let command = wparam & 0xffff;
                if command == EXIT {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                } else {
                    app.command(command);
                }
                0
            }
            WM_LBUTTONDBLCLK => {
                app.command(FIT);
                0
            }
            WM_LBUTTONDOWN => {
                app.drag = Some([coordinate(lparam, false), coordinate(lparam, true)]);
                SetCapture(hwnd);
                0
            }
            WM_LBUTTONUP => {
                app.drag = None;
                ReleaseCapture();
                0
            }
            WM_CAPTURECHANGED => {
                app.drag = None;
                0
            }
            WM_MOUSEMOVE => {
                if let Some(previous) = app.drag {
                    let current = [coordinate(lparam, false), coordinate(lparam, true)];
                    app.pan[0] += (current[0] - previous[0]) as f32;
                    app.pan[1] += (current[1] - previous[1]) as f32;
                    app.drag = Some(current);
                    app.fit = false;
                    app.invalidate();
                }
                0
            }
            WM_MOUSEWHEEL => {
                let mut point = POINT {
                    x: coordinate(lparam, false),
                    y: coordinate(lparam, true),
                };
                ScreenToClient(hwnd, &mut point);
                let delta = ((wparam >> 16) as u16 as i16) as f32;
                app.zoom(
                    (delta / 120.0 * 1.25_f32.ln()).exp(),
                    [point.x as f32, point.y as f32],
                );
                0
            }
            WM_DPICHANGED => {
                let rect = &*(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                0
            }
            WM_DROPFILES => {
                let drop = wparam as HDROP;
                let length = DragQueryFileW(drop, 0, null_mut(), 0);
                let mut buffer = vec![0u16; length as usize + 1];
                DragQueryFileW(drop, 0, buffer.as_mut_ptr(), buffer.len() as u32);
                DragFinish(drop);
                use std::os::windows::ffi::OsStringExt;
                app.open(
                    PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length as usize])),
                    false,
                );
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

pub fn run(initial: Option<PathBuf>) -> Result<(), String> {
    let started = Instant::now();
    let cell = Box::new(RefCell::new(App::new(initial, started)?));
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let name = wide("qViewPlusPlusNativeRaster");
        // MAKEINTRESOURCEW(1): Win32 interprets this low word as a resource ID.
        #[allow(clippy::manual_dangling_ptr)]
        let icon = LoadIconW(instance, 1usize as *const u16);
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&class) == 0 {
            return Err(format!(
                "Cannot register native window: {}",
                std::io::Error::last_os_error()
            ));
        }
        let (menu, recents) = build_menu();
        let [x, y, width, height] = cell
            .borrow()
            .settings
            .rect
            .filter(|r| r[2] >= 480 && r[3] >= 320 && r[2] <= 16384 && r[3] <= 16384)
            .unwrap_or([CW_USEDEFAULT, CW_USEDEFAULT, 1000, 720]);
        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            name.as_ptr(),
            wide("qView++").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            width,
            height,
            null_mut(),
            menu,
            instance,
            (&*cell as *const RefCell<App>).cast(),
        );
        if hwnd.is_null() {
            DestroyMenu(menu);
            return Err(format!(
                "Cannot create native window: {}",
                std::io::Error::last_os_error()
            ));
        }
        {
            let mut app = cell.borrow_mut();
            app.hwnd = hwnd;
            app.menu = menu;
            app.recent_menu = recents;
            app.wake.store(hwnd as isize, Ordering::Release);
            app.refresh_recents();
            app.command(0);
            app.poll();
        }
        DragAcceptFiles(hwnd, 1);
        // The canvas has no text fields. Let R/F/H/V remain shortcuts even when
        // a Chinese IME is active; native file-dialog edit controls keep their own IME.
        windows_sys::Win32::UI::Input::Ime::ImmAssociateContextEx(hwnd, null_mut(), 0);
        let dark = 1i32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const _ as *const _,
            size_of::<i32>() as u32,
        );
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut message: MSG = zeroed();
        loop {
            let result = GetMessageW(&mut message, null_mut(), 0, 0);
            if result == 0 {
                break;
            }
            if result == -1 {
                cell.borrow().wake.store(0, Ordering::Release);
                DestroyWindow(hwnd);
                return Err(format!(
                    "Native event loop failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_preferences_migrate_without_starting_egui() {
        let mut values = std::collections::HashMap::new();
        values.insert(
            "qview-rust-settings-v1",
            "(loop_folder:false,smooth:false,recents:[\"C:/Pictures/图片.png\"])",
        );
        let serialized = ron::to_string(&values).unwrap();
        let settings = parse_legacy_settings(&serialized).unwrap();
        assert!(!settings.loop_folder);
        assert!(!settings.smooth);
        assert_eq!(
            settings.recents,
            vec![PathBuf::from("C:/Pictures/图片.png")]
        );
        assert!(settings.rect.is_none());
        assert!(parse_legacy_settings("invalid").is_none());
    }
}

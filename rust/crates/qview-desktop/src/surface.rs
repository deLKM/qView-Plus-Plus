//! Reusable GDI back buffer. Only complete frames are copied to the window.
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Default)]
pub struct BackBuffer {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    size: [i32; 2],
}

impl BackBuffer {
    pub fn ensure(&mut self, reference: HDC, width: i32, height: i32) -> Option<HDC> {
        if width <= 0 || height <= 0 {
            return None;
        }
        if self.size == [width, height] && !self.dc.is_null() {
            return Some(self.dc);
        }
        // Build replacement resources before releasing the old buffer. A failed
        // allocation leaves the old resources intact and never selects a dead bitmap.
        unsafe {
            let dc = CreateCompatibleDC(reference);
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut pixels = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let original = SelectObject(dc, bitmap);
            if original.is_null() || original as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            *self = Self {
                dc,
                bitmap,
                original,
                size: [width, height],
            };
            Some(dc)
        }
    }
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        // A selected bitmap must be removed from its DC before being deleted.
        unsafe {
            if !self.dc.is_null() {
                if !self.original.is_null() {
                    SelectObject(self.dc, self.original);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                }
                DeleteDC(self.dc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::{
        GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources,
    };
    #[test]
    fn buffer_reuses_frames_and_releases_replaced_gdi_objects() {
        let mut buffer = BackBuffer::default();
        let first = buffer.ensure(null_mut(), 64, 48).unwrap();
        assert_eq!(buffer.ensure(null_mut(), 64, 48), Some(first));
        assert!(buffer.ensure(null_mut(), 0, 0).is_none());
        assert_eq!(buffer.ensure(null_mut(), 64, 48), Some(first));
        let second = buffer.ensure(null_mut(), 80, 60).unwrap();
        assert_ne!(first, second);
        unsafe {
            let brush = CreateSolidBrush(0x00332211);
            let rect = windows_sys::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: 80,
                bottom: 60,
            };
            FillRect(second, &rect, brush);
            DeleteObject(brush);
            assert_eq!(GetPixel(second, 20, 20), 0x00332211);
        }
        drop(buffer);
        unsafe {
            // Stale DC handles are not reliable validity probes on Windows.
            // Measure actual live GDI resources across repeated resize/drop instead.
            GdiFlush();
            let before = GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
            assert!(before > 0);
            for _ in 0..100 {
                let mut buffer = BackBuffer::default();
                buffer.ensure(null_mut(), 64, 48).unwrap();
                buffer.ensure(null_mut(), 80, 60).unwrap();
            }
            GdiFlush();
            assert_eq!(GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS), before);
        }
    }
}

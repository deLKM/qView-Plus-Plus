#[cfg(windows)]
pub fn initialize(diagnostic: bool) {
    use windows_sys::Win32::System::Console;
    // Development windows retain their process identity instead of grouping with
    // the installed application, so inspectors can distinguish the two builds.
    #[cfg(not(debug_assertions))]
    {
        let id: Vec<u16> = "LilLock.qViewPlusPlus\0".encode_utf16().collect();
        // The API consumes the NUL-terminated ID synchronously.
        unsafe {
            windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
        }
    }
    if diagnostic {
        unsafe {
            Console::AttachConsole(Console::ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
pub fn initialize(_diagnostic: bool) {}

#[cfg(windows)]
pub fn open_default_apps() -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let uri: Vec<u16> = "ms-settings:defaultapps?registeredAppUser=qViewPlusPlus\0"
        .encode_utf16()
        .collect();
    // ShellExecute receives NUL-terminated strings alive for the entire synchronous call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        Err(format!(
            "Could not open Windows Default apps settings (code {})",
            result as isize
        ))
    } else {
        Ok(())
    }
}

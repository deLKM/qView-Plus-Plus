#[cfg(windows)]
pub fn initialize(diagnostic: bool) {
    use windows_sys::Win32::{System::Console, UI::Shell};
    let id: Vec<u16> = "LilLock.qViewPlusPlus\0".encode_utf16().collect();
    // Both calls consume valid process-local arguments and retain no borrowed pointers.
    unsafe {
        Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
        if diagnostic {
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

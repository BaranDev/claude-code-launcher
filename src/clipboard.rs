#[cfg(windows)]
pub fn copy_text(text: &str) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard};

    if !open_when_free() {
        return Err("another program is using the clipboard, try again".to_string());
    }
    let is_empty = unsafe { EmptyClipboard() != 0 };
    let is_copied = is_empty && place_text(text);
    unsafe { CloseClipboard() };
    is_copied
        .then_some(())
        .ok_or_else(|| "Windows did not take the text".to_string())
}

#[cfg(windows)]
fn open_when_free() -> bool {
    use windows_sys::Win32::System::DataExchange::OpenClipboard;

    (0..10).any(|attempt| {
        std::thread::sleep(std::time::Duration::from_millis(attempt * 10));
        unsafe { OpenClipboard(std::ptr::null_mut()) != 0 }
    })
}

#[cfg(windows)]
fn place_text(text: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::SetClipboardData;
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };

    let clean = text.replace('\0', "");
    let wide: Vec<u16> = clean.encode_utf16().chain([0]).collect();
    let unicode_text = 13;
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if memory.is_null() {
            return false;
        }
        let target = GlobalLock(memory).cast::<u16>();
        if target.is_null() {
            GlobalFree(memory);
            return false;
        }
        target.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
        GlobalUnlock(memory);
        let is_taken = !SetClipboardData(unicode_text, memory).is_null();
        if !is_taken {
            GlobalFree(memory);
        }
        is_taken
    }
}

#[cfg(not(windows))]
pub fn copy_text(text: &str) -> Result<(), String> {
    let tools: &[(&str, &[&str])] = match cfg!(target_os = "macos") {
        true => &[("pbcopy", &[])],
        false => &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ],
    };
    tools
        .iter()
        .any(|(program, arguments)| send_to_tool(program, arguments, text))
        .then_some(())
        .ok_or_else(|| "no clipboard program found, install wl-clipboard or xclip".to_string())
}

#[cfg(not(windows))]
fn send_to_tool(program: &str, arguments: &[&str], text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let started = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = started else {
        return false;
    };
    let is_sent = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|status| status.success()) && is_sent
}

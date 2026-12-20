pub struct Utf8Console {
    previous: Option<u32>,
}

impl Utf8Console {
    pub fn enter() -> Utf8Console {
        Utf8Console {
            previous: switch_to_utf8(),
        }
    }
}

impl Drop for Utf8Console {
    fn drop(&mut self) {
        if let Some(code_page) = self.previous {
            restore_code_page(code_page);
        }
    }
}

#[cfg(windows)]
fn switch_to_utf8() -> Option<u32> {
    use windows_sys::Win32::System::Console::{GetConsoleOutputCP, SetConsoleOutputCP};
    let previous = unsafe { GetConsoleOutputCP() };
    if previous == 0 || previous == UTF8_CODE_PAGE {
        return None;
    }
    let switched = unsafe { SetConsoleOutputCP(UTF8_CODE_PAGE) };
    (switched != 0).then_some(previous)
}

#[cfg(windows)]
fn restore_code_page(code_page: u32) {
    use windows_sys::Win32::System::Console::SetConsoleOutputCP;
    unsafe { SetConsoleOutputCP(code_page) };
}

#[cfg(windows)]
const UTF8_CODE_PAGE: u32 = 65001;

#[cfg(not(windows))]
fn switch_to_utf8() -> Option<u32> {
    None
}

#[cfg(not(windows))]
fn restore_code_page(_code_page: u32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entering_and_dropping_twice_leaves_no_state_behind() {
        drop(Utf8Console::enter());
        drop(Utf8Console::enter());
    }
}

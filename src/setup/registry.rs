use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
    REG_SZ, RRF_NOEXPAND, RRF_RT_ANY, RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Plain,
    Expandable,
}

pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn encode_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn convert_status_to_result(status: WIN32_ERROR, action: &str) -> Result<(), String> {
    match status {
        ERROR_SUCCESS => Ok(()),
        code => Err(format!("{action} failed with error {code}")),
    }
}

pub fn open_key(subkey: &str) -> Result<Key, String> {
    let name = encode_wide(subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            name.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_SET_VALUE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    convert_status_to_result(status, "opening the registry key")?;
    Ok(Key(handle))
}

fn read_value_size(key: &Key, name: &[u16]) -> Result<Option<u32>, String> {
    let mut size = 0u32;
    let status = unsafe {
        RegGetValueW(
            key.0,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_ANY | RRF_NOEXPAND,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    convert_status_to_result(status, "reading the registry value size")?;
    Ok(Some(size))
}

pub fn read_text(key: &Key, value_name: &str) -> Result<Option<(String, ValueKind)>, String> {
    let name = encode_wide(value_name);
    let Some(size) = read_value_size(key, &name)? else {
        return Ok(None);
    };
    let mut buffer = vec![0u16; size as usize / 2 + 1];
    let mut capacity = (buffer.len() * 2) as u32;
    let mut raw_kind = 0u32;
    let status = unsafe {
        RegGetValueW(
            key.0,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_ANY | RRF_NOEXPAND,
            &mut raw_kind,
            buffer.as_mut_ptr().cast(),
            &mut capacity,
        )
    };
    convert_status_to_result(status, "reading the registry value")?;
    let kind = match raw_kind {
        REG_SZ => ValueKind::Plain,
        REG_EXPAND_SZ => ValueKind::Expandable,
        other => return Err(format!("registry value has unsupported type {other}")),
    };
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    let text = String::from_utf16(&buffer[..length])
        .map_err(|_| "registry value is not valid text".to_string())?;
    Ok(Some((text, kind)))
}

pub fn write_text(key: &Key, value_name: &str, kind: ValueKind, text: &str) -> Result<(), String> {
    let name = encode_wide(value_name);
    let data = encode_wide(text);
    let raw_kind = match kind {
        ValueKind::Plain => REG_SZ,
        ValueKind::Expandable => REG_EXPAND_SZ,
    };
    let status = unsafe {
        RegSetValueExW(
            key.0,
            name.as_ptr(),
            0,
            raw_kind,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        )
    };
    convert_status_to_result(status, "writing the registry value")
}

pub fn broadcast_environment_change() {
    let area = encode_wide("Environment");
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            area.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        )
    };
}

#[cfg(test)]
pub fn delete_key(subkey: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::RegDeleteKeyW;
    let name = encode_wide(subkey);
    let status = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, name.as_ptr()) };
    convert_status_to_result(status, "deleting the registry key")
}

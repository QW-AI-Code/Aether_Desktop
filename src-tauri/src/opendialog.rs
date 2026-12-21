//! Native Windows "Open" dialog for importing custom configs and QR images.
//!
//! Same root cause as `savedialog.rs`'s "Save as" dialog: the webview's own
//! picker (`<input type="file">`) opens inside WebView2's own restricted
//! environment and cannot browse the real drives (`This PC` shows nothing to
//! pick from), so a config or QR image could never be chosen through it. The
//! shell's `IFileOpenDialog` is the native counterpart of `IFileSaveDialog`
//! and is not affected: it runs as a normal system Explorer dialog with full
//! access to every drive. Drag & drop and "Open with" already bypass the
//! webview picker entirely (they hand Explorer paths straight to
//! `importPaths` in `customconfigs.js`); this gives the in-app "Import a
//! file" / "QR code from an image" buttons the same real paths.
use std::path::PathBuf;

#[cfg(windows)]
pub fn pick_open_paths(
    owner: isize,
    filter_name: &str,
    filter_spec: &str,
    multiselect: bool,
) -> Result<Vec<PathBuf>, String> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
        FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, SIGDN_FILESYSPATH,
    };
    use windows::core::PCWSTR;

    fn run(
        owner: isize,
        filter_name: &str,
        filter_spec: &str,
        multiselect: bool,
    ) -> windows::core::Result<Vec<PathBuf>> {
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut opts = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST;
            if multiselect {
                opts |= FOS_ALLOWMULTISELECT;
            }
            dialog.SetOptions(opts)?;
            let name = HSTRING::from(filter_name);
            let spec = HSTRING::from(filter_spec);
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR::from_raw(name.as_ptr()),
                pszSpec: PCWSTR::from_raw(spec.as_ptr()),
            }])?;
            if let Err(e) = dialog.Show(HWND(owner as *mut core::ffi::c_void)) {
                if e.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(Vec::new());
                }
                return Err(e);
            }
            let mut out = Vec::new();
            if multiselect {
                let items = dialog.GetResults()?;
                let count = items.GetCount()?;
                for i in 0..count {
                    let item = items.GetItemAt(i)?;
                    let raw = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                    if let Ok(s) = raw.to_string() {
                        out.push(PathBuf::from(s));
                    }
                    CoTaskMemFree(Some(raw.0 as *const core::ffi::c_void));
                }
            } else {
                let item = dialog.GetResult()?;
                let raw = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                if let Ok(s) = raw.to_string() {
                    out.push(PathBuf::from(s));
                }
                CoTaskMemFree(Some(raw.0 as *const core::ffi::c_void));
            }
            Ok(out)
        }
    }

    // SAFETY: COM is initialised and released on this dedicated thread only.
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let result = run(owner, filter_name, filter_spec, multiselect).map_err(|e| e.message());
    if init.is_ok() {
        unsafe { CoUninitialize() };
    }
    result
}

#[cfg(not(windows))]
pub fn pick_open_paths(
    _owner: isize,
    _filter_name: &str,
    _filter_spec: &str,
    _multiselect: bool,
) -> Result<Vec<PathBuf>, String> {
    Err("Open dialog is only available on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_windows_stub_refuses_cleanly() {
        if cfg!(not(windows)) {
            assert!(pick_open_paths(0, "Config", "*.npvt", true).is_err());
        }
    }
}

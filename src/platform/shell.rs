use super::window::panel;
use crate::system::PathPicker;
use crate::{
    i18n::{fill, tr},
    store::{Item, Kind},
};
use anyhow::bail;
use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    mem::size_of,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        System::Com::*,
        UI::{
            Shell::{Common::COMDLG_FILTERSPEC, *},
            WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, PCSTR, PCWSTR, PWSTR, w},
};

pub fn open(item: &Item) {
    let target = if item.kind == Kind::Link {
        item.text.as_deref().unwrap_or_default().trim().to_owned()
    } else {
        item.path.to_string_lossy().into_owned()
    };
    shell_open(&target);
}

pub fn reveal(item: &Item) {
    if item.kind == Kind::Link {
        return open(item);
    }
    unsafe {
        let list = ILCreateFromPathW(&HSTRING::from(item.path.as_path()));
        if list.is_null() {
            return;
        }
        let _ = SHOpenFolderAndSelectItems(list, None, 0);
        ILFree(Some(list));
    }
}

pub fn shell_open(target: &str) {
    unsafe {
        ShellExecuteW(Some(panel()), w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL);
    }
}

unsafe fn take(text: PWSTR) -> Option<String> {
    let value = unsafe { text.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(text.0 as _)) };
    value
}

pub fn pick(title: &str, picker: PathPicker) -> anyhow::Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR;
        match picker {
            PathPicker::Folder => options |= FOS_PICKFOLDERS,
            PathPicker::File => options |= FOS_FILEMUSTEXIST,
            PathPicker::Program => {
                let name = HSTRING::from(tr().programs_filter);
                dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: w!("*.exe;*.bat;*.cmd;*.ps1"),
                }])?;
            }
        }
        dialog.SetOptions(options)?;
        dialog.SetTitle(&HSTRING::from(title))?;
        if dialog.Show(Some(panel())).is_err() {
            return Ok(None);
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(take(name).map(PathBuf::from))
    }
}

pub fn pick_files(title: &str) -> anyhow::Result<Vec<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR | FOS_ALLOWMULTISELECT,
        )?;
        dialog.SetTitle(&HSTRING::from(title))?;
        if dialog.Show(Some(panel())).is_err() {
            return Ok(Vec::new());
        }
        let results = dialog.GetResults()?;
        let mut paths = Vec::new();
        for index in 0..results.GetCount()? {
            let name = results.GetItemAt(index)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            paths.extend(take(name).map(PathBuf::from));
        }
        Ok(paths)
    }
}

pub fn display_name(path: &Path) -> String {
    let shown = unsafe {
        SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None::<&IBindCtx>)
            .and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY))
    };
    shown
        .ok()
        .and_then(|name| unsafe { take(name) })
        .unwrap_or_else(|| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned())
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(|p| take(p)).map(PathBuf::from) }
}

pub(super) fn downloads() -> anyhow::Result<PathBuf> {
    known_folder(&FOLDERID_Downloads).ok_or_else(|| anyhow::anyhow!("Downloads"))
}

pub fn desktop() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop)
}

fn wide_list(paths: &[PathBuf]) -> Vec<u16> {
    paths.iter().flat_map(|path| path.as_os_str().encode_wide().chain([0])).chain([0]).collect()
}

const SAME_FILE: i32 = 0x71;
const CANCELLED: i32 = 0x75;
const DESTINATION_SUBTREE: i32 = 0x76;
const DESTINATION_SAME_TREE: i32 = 0x7D;
const ERROR_CANCELLED: i32 = 1223;

pub fn recycle(paths: &[PathBuf]) -> anyhow::Result<()> {
    let from = wide_list(paths);
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    match unsafe { SHFileOperationW(&mut operation) } {
        0 => Ok(()),
        code => bail!(fill(tr().file_operation_failed, format!("0x{code:X}"))),
    }
}

fn recycle_info_path(data_path: &Path) -> Option<PathBuf> {
    let name = data_path.file_name()?.to_str()?;
    let suffix = name.strip_prefix("$R").or_else(|| name.strip_prefix("$r"))?;
    Some(data_path.with_file_name(format!("$I{suffix}")))
}

fn parse_recycle_info(bytes: &[u8]) -> Option<(u64, PathBuf)> {
    let version = u64::from_le_bytes(bytes.get(0..8)?.try_into().ok()?);
    let deleted = u64::from_le_bytes(bytes.get(16..24)?.try_into().ok()?);
    let (raw, limit) = match version {
        1 => (bytes.get(24..)?, usize::MAX),
        2 => {
            let count = u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?) as usize;
            (bytes.get(28..)?, count)
        }
        _ => return None,
    };
    let words: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .take(limit)
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|word| *word != 0)
        .collect();
    if words.is_empty() {
        return None;
    }
    Some((deleted, PathBuf::from(OsString::from_wide(&words))))
}

fn invoke_undelete(item: &IShellItem) -> windows::core::Result<()> {
    unsafe {
        let menu: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
        let popup = CreatePopupMenu()?;
        let result = (|| {
            menu.QueryContextMenu(popup, 0, 1, 0x7FFF, CMF_NORMAL).ok()?;
            let info = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                fMask: SEE_MASK_FLAG_NO_UI,
                lpVerb: PCSTR(c"undelete".as_ptr().cast()),
                ..Default::default()
            };
            menu.InvokeCommand(&info)
        })();
        let _ = DestroyMenu(popup);
        result
    }
}

fn restore_recycled(data_path: &Path, info_path: &Path, original: &Path) -> std::io::Result<()> {
    if original.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "destination already exists"));
    }
    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(data_path, original)?;
    let _ = fs::remove_file(info_path);
    Ok(())
}

pub fn unrecycle(paths: &[PathBuf]) -> anyhow::Result<Vec<PathBuf>> {
    let fold = |path: &Path| path.to_string_lossy().to_lowercase();
    let wanted: HashMap<String, &PathBuf> = paths.iter().map(|path| (fold(path), path)).collect();
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let bin: IShellItem = unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) }?;
    let entries: IEnumShellItems = unsafe { bin.BindToHandler(None, &BHID_EnumItems) }?;
    let mut matches: HashMap<String, (u64, PathBuf, PathBuf, PathBuf, IShellItem)> = HashMap::new();
    loop {
        let mut batch: [Option<IShellItem>; 1] = [None];
        let mut fetched = 0u32;
        if unsafe { entries.Next(&mut batch, Some(&mut fetched)) }.is_err() || fetched == 0 {
            break;
        }
        let [Some(item)] = batch else {
            continue;
        };
        let Ok(raw_path) = (unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }) else {
            continue;
        };
        let Some(data_path) = (unsafe { take(raw_path) }).map(PathBuf::from) else {
            continue;
        };
        let Some(info_path) = recycle_info_path(&data_path) else {
            continue;
        };
        let Some((deleted, original)) = fs::read(&info_path).ok().and_then(|b| parse_recycle_info(&b)) else {
            continue;
        };
        let key = fold(&original);
        if !wanted.contains_key(&key) {
            continue;
        }
        let replace = matches.get(&key).is_none_or(|(prev, ..)| deleted >= *prev);
        if replace {
            matches.insert(key, (deleted, data_path, info_path, original, item));
        }
    }
    let mut restored = Vec::new();
    let mut last_error: Option<anyhow::Error> = None;
    for path in paths {
        let key = fold(path);
        let Some((_, data_path, info_path, original, item)) = matches.remove(&key) else {
            if path.exists() {
                restored.push(path.clone());
            }
            continue;
        };
        if path.exists() {
            log::warn!("Cannot restore {} from the Recycle Bin: destination already exists", path.display());
            continue;
        }
        if let Some(parent) = original.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            log::warn!("Couldn't recreate folder for {}: {error}", original.display());
            last_error = Some(error.into());
            continue;
        }
        match restore_recycled(&data_path, &info_path, &original) {
            Ok(()) if path.exists() => {
                let wide = HSTRING::from(data_path.as_os_str());
                unsafe { SHChangeNotify(SHCNE_DELETE, SHCNF_PATHW, Some(wide.as_ptr().cast()), None) };
                restored.push(path.clone());
            }
            Ok(()) => {
                log::warn!("Restoring {} from the Recycle Bin left no file on disk", original.display());
            }
            Err(error) => {
                log::warn!("Direct restore failed for {}, trying Shell undelete: {error}", original.display());
                match invoke_undelete(&item) {
                    Ok(()) if path.exists() => restored.push(path.clone()),
                    Ok(()) => {
                        log::warn!("Shell undelete left no file on disk for {}", original.display());
                        last_error = Some(error.into());
                    }
                    Err(shell_error) => {
                        log::warn!("Shell undelete failed for {}: {shell_error}", original.display());
                        last_error = Some(shell_error.into());
                    }
                }
            }
        }
    }
    if restored.is_empty()
        && let Some(error) = last_error
    {
        return Err(error);
    }
    Ok(restored)
}

pub fn transfer(files: &[PathBuf], folder: &Path, copy: bool) -> anyhow::Result<()> {
    let from = wide_list(files);
    let to: Vec<u16> = folder.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: if copy { FO_COPY } else { FO_MOVE },
        pFrom: PCWSTR(from.as_ptr()),
        pTo: PCWSTR(to.as_ptr()),
        fFlags: (FOF_RENAMEONCOLLISION | FOF_NOCONFIRMMKDIR).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut operation) };
    if operation.fAnyOperationsAborted.as_bool() {
        bail!(tr().operation_cancelled);
    }
    match code {
        0 => {}
        SAME_FILE => bail!(tr().already_there),
        DESTINATION_SUBTREE | DESTINATION_SAME_TREE => bail!(tr().inside_itself),
        CANCELLED | ERROR_CANCELLED => bail!(tr().operation_cancelled),
        code => bail!(fill(tr().file_operation_failed, format!("0x{code:X}"))),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycle_info_parses_v1_and_v2_metadata() {
        let target = r"C:\Users\Игорь\Traydex\content\снимок экрана.png";
        let wide: Vec<u8> = target.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();

        let mut v1 = Vec::new();
        v1.extend_from_slice(&1u64.to_le_bytes());
        v1.extend_from_slice(&42u64.to_le_bytes());
        v1.extend_from_slice(&100u64.to_le_bytes());
        v1.extend_from_slice(&wide);
        assert_eq!(parse_recycle_info(&v1), Some((100, PathBuf::from(target))));

        let mut v2 = Vec::new();
        v2.extend_from_slice(&2u64.to_le_bytes());
        v2.extend_from_slice(&42u64.to_le_bytes());
        v2.extend_from_slice(&200u64.to_le_bytes());
        v2.extend_from_slice(&((target.encode_utf16().count() + 1) as u32).to_le_bytes());
        v2.extend_from_slice(&wide);
        assert_eq!(parse_recycle_info(&v2), Some((200, PathBuf::from(target))));

        assert_eq!(
            recycle_info_path(Path::new(r"C:\$Recycle.Bin\S-1-5\$RABC.png")),
            Some(PathBuf::from(r"C:\$Recycle.Bin\S-1-5\$IABC.png"))
        );
    }

    #[test]
    fn restore_recycled_moves_data_back_and_cleans_info_file() {
        let sandbox = crate::testing::Sandbox::new();
        let data = sandbox.file("$R123.png", "pixels");
        let info = sandbox.file("$I123.png", "meta");
        let original = sandbox.join("restored/pic.png");
        restore_recycled(&data, &info, &original).expect("restore");
        assert_eq!(fs::read_to_string(&original).expect("restored"), "pixels");
        assert!(!data.exists());
        assert!(!info.exists());
    }
}

//! What only Windows wants to know of the app: who it is, for the panel that shows what plays, and the picture there. On the
//! Mac all of this comes with ATLAS.app.
//!
//! Windows knows a program that was not installed by its store by a name of its own choosing, an "application user model id".
//! The program says it of itself as it starts (`name`), and the entry in the Start menu carries the same (`start_menu`).
//! Only then does the panel show "ATLAS" and its icon, and not "Unknown app".

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI64, Ordering};

use windows::Media::{MediaPlaybackType, SystemMediaTransportControls};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForSingleObject};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{DefSubclassProc, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SIGDN_FILESYSPATH, SetCurrentProcessExplicitAppUserModelID, SetWindowSubclass, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, RegisterWindowMessageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::{HSTRING, Interface, PCWSTR, factory, w};

/// Says who this program is. Before its first window: the taskbar goes by it too.
pub fn name(id: &str) {
    if let Err(why) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) } {
        eprintln!("Windows does not take the app's name: {why}");
    }
}

/// Windows' own panel for choosing a folder, over this window. None when it was closed without one. It holds up whoever asks, so
/// it has a thread of its own, with the kind of COM such a panel wants.
pub fn pick_folder(over: isize, words: &str) -> Result<Option<PathBuf>, String> {
    let title = HSTRING::from(words);
    let asked = std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let picked: windows::core::Result<Option<PathBuf>> = (|| {
            let panel: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            panel.SetOptions(panel.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            panel.SetTitle(&title)?;
            panel.Show((over != 0).then(|| HWND(over as *mut _)))?;
            let path = panel.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let folder = path.to_string().map(PathBuf::from);
            CoTaskMemFree(Some(path.0 as *const _));
            Ok(folder.ok())
        })();
        CoUninitialize();
        picked
    });
    match asked.join() {
        Ok(Ok(folder)) => Ok(folder),
        Ok(Err(why)) if why.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
        Ok(Err(why)) => Err(format!("Windows could not ask for a folder: {}.", why.message())),
        Err(_) => Err("Windows could not ask for a folder.".to_string()),
    }
}

/// The word that has a new ATLAS wait for the one before it to be gone. The number of that program follows it.
pub const AFTER: &str = "--after";

/// Waits for another program to end, and for its browser, which ends a moment later. Not for ever.
pub fn after(program: u32) {
    unsafe {
        // One that is gone already can't be opened.
        if let Ok(open) = OpenProcess(PROCESS_SYNCHRONIZE, false, program) {
            WaitForSingleObject(open, 15_000);
            let _ = CloseHandle(open);
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(800));
}

/// A press on ATLAS in the Start menu while it is open. The Mac brings the open one to the front by itself. Windows starts a
/// second one, which would play its own music and write over the first one's queue.
pub struct Calls(isize);

/// Sees to it that there is one ATLAS. None: another one is open, and was asked to come to the front. This one is to end.
pub fn only_one(id: &str) -> Option<Calls> {
    unsafe {
        // It is there for as long as the program that made it.
        match CreateEventW(None, false, false, &HSTRING::from(format!("{id}.front"))) {
            Ok(call) if GetLastError() == ERROR_ALREADY_EXISTS => {
                // Windows lets a program come to the front only when the one in front allows it, and that is this one.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(call);
                None
            }
            Ok(call) => Some(Calls(call.0 as isize)),
            // One that was started by an administrator is open. It can't be asked, but there is to be one all the same.
            Err(why) if why.code() == ERROR_ACCESS_DENIED.to_hresult() => None,
            Err(why) => {
                eprintln!("Whether ATLAS is open already could not be seen: {why}");
                Some(Calls(0))
            }
        }
    }
}

impl Calls {
    /// Does this each time ATLAS is opened while it is open.
    pub fn answer(self, come: impl Fn() + Send + 'static) {
        if self.0 != 0 {
            std::thread::spawn(move || {
                while unsafe { WaitForSingleObject(HANDLE(self.0 as _), INFINITE) } == WAIT_OBJECT_0 {
                    come();
                }
            });
        }
    }
}

/// Puts this program in the Start menu, for this user only. An entry that is there is written anew.
pub fn start_menu(id: &str) -> Result<PathBuf, String> {
    let menu = std::env::var_os("APPDATA").map(PathBuf::from).ok_or("Windows does not say where the Start menu is")?.join(r"Microsoft\Windows\Start Menu\Programs");
    let program = std::env::current_exe().map_err(|why| why.to_string())?;
    std::fs::create_dir_all(&menu).map_err(|why| why.to_string())?;
    // Under the program's own name: "ATLAS", or "ATLAS Canary" beside it.
    let entry = menu.join(program.file_name().unwrap_or_default()).with_extension("lnk");
    write_entry(&entry, &program, id).map_err(|why| why.to_string())?;
    Ok(entry)
}

fn write_entry(entry: &Path, program: &Path, id: &str) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        if let Some(folder) = program.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        let about: IPropertyStore = link.cast()?;
        about.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id))?;
        about.Commit()?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(entry), true)
    }
}

/// Round corners for the mini player, which has no title bar and no frame. Windows 11 cuts them as it does those of every
/// window, by 8 points, and gives the window its shadow with them. The page fills its corners up to the end (mini.css).
/// Windows 10 has none, and says no.
pub fn round_corners(window: &tauri::WebviewWindow) {
    if let Ok(above) = window.hwnd() {
        let round = DWMWCP_ROUND;
        if let Err(why) = unsafe { DwmSetWindowAttribute(above, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32) } {
            eprintln!("The mini player keeps its corners: {why}");
        }
    }
}

/// The number ATLAS's icon has inside ATLAS.exe (tauri-build).
const ICON: usize = 32512;

/// Gives the window its icon in the two sizes this screen asks for, for the taskbar and for the lists of windows. Tauri gives
/// it the largest one only, which Windows makes smaller itself: the small ones, drawn for their size, would never be seen.
pub fn icons(window: &tauri::WebviewWindow) {
    let Ok(own) = window.hwnd() else { return };
    unsafe {
        let Ok(program) = GetModuleHandleW(None) else { return };
        let sharp = GetDpiForWindow(own);
        for (kind, side) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let side = GetSystemMetricsForDpi(side, sharp);
            match LoadImageW(Some(program.into()), PCWSTR(ICON as *const u16), IMAGE_ICON, side, side, LR_DEFAULTCOLOR) {
                Ok(icon) => {
                    SendMessageW(own, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0 as isize)));
                }
                Err(why) => eprintln!("The window keeps the icon it has: {why}"),
            }
        }
    }
}

/// Has Windows look at the programs' icons again, after an update. It keeps the old one for the Start menu otherwise.
pub fn icons_anew() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// The number on the icon, kept because Windows forgets it: a window that is put out of sight loses its button on the taskbar,
/// and gets a new one with nothing on it.
static NUMBER: AtomicI64 = AtomicI64::new(0);
/// The word Windows sends the large window when its button is there, and the window.
static BUTTON: OnceLock<(u32, tauri::WebviewWindow)> = OnceLock::new();

/// Puts this number on the icon, or takes it away at 0.
pub fn number(window: &tauri::WebviewWindow, count: i64) {
    NUMBER.store(count, Ordering::SeqCst);
    let side = audio_probe::badge::SIDE as u32;
    let _ = window.set_overlay_icon(audio_probe::badge::picture(count).map(|dots| tauri::image::Image::new_owned(dots, side, side)));
}

/// Listens for a new button. Run once, on the main thread, with the window that is there for as long as the app runs.
pub fn follow(window: &tauri::WebviewWindow) {
    let Ok(own) = window.hwnd() else { return };
    let word = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    if word != 0 && BUTTON.set((word, window.clone())).is_ok() {
        let _ = unsafe { SetWindowSubclass(own, Some(hears), 1, 0) };
    }
}

unsafe extern "system" fn hears(own: HWND, what: u32, wide: WPARAM, long: LPARAM, _: usize, _: usize) -> LRESULT {
    if let Some((_, window)) = BUTTON.get().filter(|(word, _)| *word == what)
        && NUMBER.load(Ordering::SeqCst) > 0
    {
        // Not from here: this is in the middle of whatever Windows and Tauri are doing with the window.
        std::thread::spawn(|| number(window, NUMBER.load(Ordering::SeqCst)));
    }
    unsafe { DefSubclassProc(own, what, wide, long) }
}

/// A song as the panel shows it.
pub struct Shown<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub cover: Option<&'a Path>,
}

/// Tells the panel what the library that does the rest (playwire) can't.
///
/// - The picture of the song. The library hands Windows an address, and Windows opens addresses on the network only. The words
///   are said once more with it: they go together, and would be empty otherwise.
/// - That nothing plays any more. The library would leave a name there that is not ours.
pub fn panel(window: &tauri::WebviewWindow, song: Option<&Shown>) -> Result<(), String> {
    let above = window.hwnd().map_err(|why| why.to_string())?;
    let told = || -> windows::core::Result<()> {
        let controls: SystemMediaTransportControls = unsafe { factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(above)? };
        let panel = controls.DisplayUpdater()?;
        controls.SetIsEnabled(song.is_some())?;
        let Some(song) = song else {
            panel.ClearAll()?;
            // Cleared with the rest, and said by the library only once.
            panel.SetType(MediaPlaybackType::Music)?;
            return panel.Update();
        };
        let Some(picture) = song.cover else { return Ok(()) };
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(picture))?.join()?;
        panel.SetType(MediaPlaybackType::Music)?;
        let words = panel.MusicProperties()?;
        words.SetTitle(&HSTRING::from(song.title))?;
        words.SetArtist(&HSTRING::from(song.artist))?;
        words.SetAlbumArtist(&HSTRING::from(song.artist))?;
        words.SetAlbumTitle(&HSTRING::from(song.album))?;
        panel.SetThumbnail(&RandomAccessStreamReference::CreateFromFile(&file)?)?;
        panel.Update()
    };
    told().map_err(|why| why.to_string())
}

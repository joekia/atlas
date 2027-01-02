//! What only Windows wants to know of the app: who it is, for the panel that shows what plays, and the picture there. On the
//! Mac all of this comes with ATLAS.app.
//!
//! Windows knows a program that was not installed by its store by a name of its own choosing, an "application user model id".
//! The program says it of itself as it starts (`name`), and the entry in the Start menu carries the same (`start_menu`).
//! Only then does the panel show "ATLAS" and its icon, and not "Unknown app".

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use audio_probe::system::Press;
use audio_probe::taskbar::{self, Key};

use windows::Media::{MediaPlaybackType, SystemMediaTransportControls};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForSingleObject};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DefSubclassProc, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellLinkW, ITaskbarList3, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SIGDN_FILESYSPATH,
    SetCurrentProcessExplicitAppUserModelID, SetWindowSubclass, ShellLink, THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CreateIcon, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsZoomed, LR_DEFAULTCOLOR, LoadImageW, RegisterWindowMessageW, SM_CXICON, SM_CXSMICON,
    SendMessageW, WM_COMMAND, WM_DPICHANGED, WM_SETICON, WM_SETTINGCHANGE,
};
use windows::core::{HSTRING, Interface, PCWSTR, factory, w};

use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED};
use webview2_com::ProcessFailedEventHandler;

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

/// Whether the window fills its screen. Tauri knows it a moment later than the window is told that it was moved.
pub fn fills(window: &tauri::Window) -> bool {
    window.hwnd().is_ok_and(|own| unsafe { IsZoomed(own) }.as_bool())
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

/// The keys under ATLAS's picture in the taskbar, as they were told last. Windows forgets them with the button too.
static KEYS: Mutex<Option<[Key; 3]>> = Mutex::new(None);
/// Whether the button that is there now has them: a button is given keys once, and from then on they are changed.
static GIVEN: AtomicBool = AtomicBool::new(false);
/// Who is told of a press on one.
static PRESSED: OnceLock<Box<dyn Fn(Press) + Send + Sync>> = OnceLock::new();

/// Tells this of each press on a key under the picture. It is called on the window's own thread, so it must not wait.
pub fn when_pressed(tell: impl Fn(Press) + Send + Sync + 'static) {
    let _ = PRESSED.set(Box::new(tell));
}

/// Shows these keys under ATLAS's picture in the taskbar.
pub fn keys(window: &tauri::WebviewWindow, keys: [Key; 3]) {
    *KEYS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(keys);
    keys_anew(window);
}

/// Hands them to Windows, in the size and the colour that suit the taskbar as it is now. On the thread the window is on: the
/// taskbar is spoken to from there.
fn keys_anew(window: &tauri::WebviewWindow) {
    let own = window.clone();
    let _ = window.run_on_main_thread(move || {
        let keys = KEYS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        let (Some(keys), Ok(own)) = (keys, own.hwnd()) else { return };
        if let Err(why) = unsafe { give_keys(own, &keys) } {
            // Once: it would be said again with every song.
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::SeqCst) {
                eprintln!("The taskbar shows no keys for what plays: {why}");
            }
        }
    });
}

unsafe fn give_keys(own: HWND, keys: &[Key; 3]) -> windows::core::Result<()> {
    unsafe {
        let bar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        bar.HrInit()?;
        let (side, on_light) = (GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(own)).max(16), light_taskbar());
        let mut buttons = [THUMBBUTTON::default(); 3];
        for (place, (button, key)) in buttons.iter_mut().zip(keys).enumerate() {
            button.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
            button.iId = place as u32;
            button.hIcon = icon(taskbar::picture(key.sign, side as usize, on_light, key.can), side)?;
            button.dwFlags = if key.can { THBF_ENABLED } else { THBF_DISABLED };
            // It ends with a nought, so one place less than there is.
            for (to, letter) in button.szTip.iter_mut().take(259).zip(key.words.encode_utf16()) {
                *to = letter;
            }
        }
        let done = if GIVEN.load(Ordering::SeqCst) { bar.ThumbBarUpdateButtons(own, &buttons) } else { bar.ThumbBarAddButtons(own, &buttons) };
        // The taskbar has its own by now.
        for button in &buttons {
            let _ = DestroyIcon(button.hIcon);
        }
        done?;
    }
    GIVEN.store(true, Ordering::SeqCst);
    Ok(())
}

/// An icon of these dots: red, green, blue and how solid.
unsafe fn icon(mut dots: Vec<u8>, side: i32) -> windows::core::Result<HICON> {
    // Windows wants blue first, and beside it a mask, which it leaves alone when the dots say themselves how solid they are.
    dots.chunks_exact_mut(4).for_each(|dot| dot.swap(0, 2));
    let mask = vec![0; ((side as usize).div_ceil(16) * 2) * side as usize];
    unsafe { CreateIcon(None, side, side, 1, 32, mask.as_ptr(), dots.as_ptr()) }
}

/// Whether the taskbar is light. Windows has a setting for it beside the one for programs, and writes both here.
fn light_taskbar() -> bool {
    let (mut light, mut size) = (0u32, size_of::<u32>() as u32);
    let place = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, place, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some((&raw mut light).cast()), Some(&mut size)) };
    read.is_ok() && light == 1
}

/// Listens for a new button, and for presses on its keys. Run once, on the main thread, with the window that is there for as long as the app runs.
pub fn follow(window: &tauri::WebviewWindow) {
    let Ok(own) = window.hwnd() else { return };
    let word = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    if word != 0 && BUTTON.set((word, window.clone())).is_ok() {
        let _ = unsafe { SetWindowSubclass(own, Some(hears), 1, 0) };
    }
}

unsafe extern "system" fn hears(own: HWND, what: u32, wide: WPARAM, long: LPARAM, _: usize, _: usize) -> LRESULT {
    if let Some((word, window)) = BUTTON.get() {
        // Not from here: this is in the middle of whatever Windows and Tauri are doing with the window.
        if what == *word {
            GIVEN.store(false, Ordering::SeqCst);
            std::thread::spawn(|| {
                keys_anew(window);
                if NUMBER.load(Ordering::SeqCst) > 0 {
                    number(window, NUMBER.load(Ordering::SeqCst));
                }
            });
        } else if matches!(what, WM_SETTINGCHANGE | WM_DPICHANGED) {
            // The taskbar may have gone from dark to light, or the window to a sharper screen.
            std::thread::spawn(|| keys_anew(window));
        }
    }
    if what == WM_COMMAND && wide.0 >> 16 & 0xffff == THBN_CLICKED as usize {
        if let (Some(tell), Some(press)) = (PRESSED.get(), taskbar::press(wide.0 & 0xffff)) {
            tell(press);
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(own, what, wide, long) }
}

/// Loads the page again when the part of Windows' browser that draws it has died, of too little memory for one. The browser leaves
/// an empty page there while the music plays on. Its other parts come back by themselves.
pub fn stands_up(window: &tauri::WebviewWindow) {
    let own = window.clone();
    let asked = window.with_webview(move |page| {
        // When it was loaded again last, or will be.
        let mut last: Option<Instant> = None;
        let hears = ProcessFailedEventHandler::create(Box::new(move |_, what| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(what) = what {
                unsafe { what.ProcessFailedKind(&mut kind)? };
            }
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                let wait = audio_probe::window::again_in(last.map(|last| last.elapsed()));
                last = Some(Instant::now() + wait);
                eprintln!("The page of the window \"{}\" died. It is loaded again in {} seconds.", own.label(), wait.as_secs());
                // Not from here: this is in the middle of what the browser is doing.
                let own = own.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(wait);
                    let _ = own.reload();
                });
            }
            Ok(())
        }));
        // (it is heard for as long as the window is there)
        let mut heard = 0;
        if let Err(why) = unsafe { page.controller().CoreWebView2().and_then(|view| view.add_ProcessFailed(&hears, &mut heard)) } {
            eprintln!("Whether the page dies can't be heard: {why}");
        }
    });
    if let Err(why) = asked {
        eprintln!("Whether the page dies can't be heard: {why}");
    }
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

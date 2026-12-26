//! What only Windows wants to know of the app: who it is, for the panel that shows what plays, and the picture there. On the
//! Mac all of this comes with ATLAS.app.
//!
//! Windows knows a program that was not installed by its store by a name of its own choosing, an "application user model id".
//! The program says it of itself as it starts (`name`), and the entry in the Start menu carries the same (`start_menu`).
//! Only then does the panel show "ATLAS" and its icon, and not "Unknown app".

use std::path::{Path, PathBuf};

use windows::Media::{MediaPlaybackType, SystemMediaTransportControls};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForSingleObject};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{IShellLinkW, SetCurrentProcessExplicitAppUserModelID, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{HSTRING, Interface, factory};

/// Says who this program is. Before its first window: the taskbar goes by it too.
pub fn name(id: &str) {
    if let Err(why) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) } {
        eprintln!("Windows does not take the app's name: {why}");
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
    let entry = menu.join("ATLAS.lnk");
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

/// Round corners for the mini player, which has no title bar. Windows 11 cuts them as it does those of every window, by 8
/// points, and what the page draws there is as round (mini.css). Windows 10 has none, and says no.
pub fn round_corners(window: &tauri::WebviewWindow) {
    if let Ok(above) = window.hwnd() {
        let round = DWMWCP_ROUND;
        let _ = unsafe { DwmSetWindowAttribute(above, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32) };
    }
}

/// A song as the panel shows it.
pub struct Shown<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
}

/// Gives the panel the picture of the song it shows. The library that does the rest (playwire) hands Windows an address, and
/// Windows opens addresses on the network only. The words are said once more with it: they go together, and would be empty
/// otherwise.
pub fn cover(window: &tauri::WebviewWindow, song: &Shown, picture: &Path) -> Result<(), String> {
    let above = window.hwnd().map_err(|why| why.to_string())?;
    let told = || -> windows::core::Result<()> {
        let controls: SystemMediaTransportControls = unsafe { factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(above)? };
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(picture))?.join()?;
        let panel = controls.DisplayUpdater()?;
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

use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW, HICON, ICONINFO,
    MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SetForegroundWindow, SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WNDCLASSEXW,
};

use super::wide;
use crate::i18n::t;

const CLASS_NAME: &str = "shanyaActivityTray";
const TRAY_MESSAGE: u32 = 0x8000 + 1;
const ICON_SIZE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Time,
    Processes,
    Quit,
}

const MENU: [(usize, TrayEvent); 4] =
    [(1, TrayEvent::Show), (2, TrayEvent::Time), (3, TrayEvent::Processes), (4, TrayEvent::Quit)];

type Handler = Box<dyn Fn(TrayEvent) + Send>;

struct State {
    on_event: Handler,
    taskbar_created: u32,
    icon: HICON,
}

pub struct Tray {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    pub fn spawn(on_event: impl Fn(TrayEvent) + Send + 'static) -> Option<Self> {
        let (ready, hwnd) = mpsc::channel();
        let on_event: Handler = Box::new(on_event);
        let thread = std::thread::Builder::new().name("tray".into()).spawn(move || run(on_event, &ready)).ok()?;
        let hwnd = hwnd.recv().ok().flatten()?;
        Some(Self { hwnd, thread: Some(thread) })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe { PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(on_event: Handler, ready: &mpsc::Sender<Option<isize>>) {
    let class = wide(CLASS_NAME);
    let instance = unsafe { GetModuleHandleW(null()) };
    let window_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassExW(&window_class) };
    let hwnd = unsafe {
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance, null())
    };
    if hwnd.is_null() {
        let _ = ready.send(None);
        return;
    }

    let state = Box::new(State {
        on_event,
        taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        icon: create_icon(),
    });
    let icon = state.icon;
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize) };
    add_icon(hwnd, icon);
    let _ = ready.send(Some(hwnd as isize));

    let mut message: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    if state.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let current = unsafe { &*state };
    match msg {
        TRAY_MESSAGE => {
            match (lparam & 0xffff) as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => (current.on_event)(TrayEvent::Show),
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    if let Some(event) = show_menu(hwnd) {
                        (current.on_event)(event);
                    }
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            remove_icon(hwnd);
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let state = Box::from_raw(state);
                DestroyIcon(state.icon);
                PostQuitMessage(0);
            }
            0
        }
        _ if msg == current.taskbar_created => {
            add_icon(hwnd, current.icon);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_menu(hwnd: HWND) -> Option<TrayEvent> {
    let text = t();
    let labels = [text.tray_open, text.mode_time, text.mode_processes, text.tray_quit];
    unsafe {
        let menu = CreatePopupMenu();
        for ((id, event), label) in MENU.iter().zip(labels) {
            if *event == TrayEvent::Quit {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, *id, wide(label).as_ptr());
        }
        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        let chosen = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, hwnd, null()) as usize;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        MENU.iter().find(|(id, _)| *id == chosen).map(|(_, event)| *event)
    }
}

fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..unsafe { std::mem::zeroed() } }
}

fn add_icon(hwnd: HWND, icon: HICON) {
    let mut data = notify_data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = TRAY_MESSAGE;
    data.hIcon = icon;
    for (slot, c) in data.szTip.iter_mut().zip(wide("shanyaActivity")) {
        *slot = c;
    }
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

fn remove_icon(hwnd: HWND) {
    let data = notify_data(hwnd);
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

fn create_icon() -> HICON {
    let rgba = crate::icon::render(ICON_SIZE);
    let bgra: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|[r, g, b, a]| [*b, *g, *r, *a]).collect();
    let mask = [0u8; ICON_SIZE * ICON_SIZE / 8];
    let size = ICON_SIZE as i32;
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, bgra.as_ptr().cast());
        let mask = CreateBitmap(size, size, 1, 1, mask.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

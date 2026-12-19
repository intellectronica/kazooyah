//! Windows child `HWND` host bridge for `rune::embed::LayerHost`.

use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::sync::{Arc, OnceLock};

use kazooyah_ui::{KazooyahUiState, WINDOW_HEIGHT, WINDOW_WIDTH};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use rune::embed::LayerHost;
use rune::{Key, KeyEvent, Mods, WheelEvent};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE,
    VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, KillTimer,
    RegisterClassW, SetTimer, SetWindowLongPtrW, GWLP_USERDATA, WM_DESTROY, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_SIZE, WM_TIMER, WNDCLASSW,
    WS_CHILD, WS_VISIBLE,
};

use super::EditorContext;

const TIMER_ID: usize = 1;
const CLASS_NAME: &[u16] = &[
    b'K' as u16, b'a' as u16, b'z' as u16, b'o' as u16, b'o' as u16, b'y' as u16, b'a' as u16,
    b'h' as u16, b'R' as u16, b'u' as u16, b'n' as u16, b'e' as u16, b'V' as u16, b'i' as u16,
    b'e' as u16, b'w' as u16, 0,
];

struct WinViewState {
    host: LayerHost<KazooyahUiState>,
    scale: f32,
}

fn ensure_class_registered() -> HINSTANCE {
    static REGISTERED: OnceLock<usize> = OnceLock::new();
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    REGISTERED.get_or_init(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: CLASS_NAME.as_ptr() as PCWSTR,
            ..unsafe { std::mem::zeroed() }
        };
        unsafe { RegisterClassW(&wc) };
        hinst as usize
    });
    hinst
}

fn current_mods() -> Mods {
    let down = |vk: i32| unsafe { GetKeyState(vk) < 0 };
    Mods {
        shift: down(VK_SHIFT as i32),
        ctrl: down(VK_CONTROL as i32),
        alt: down(VK_MENU as i32),
        logo: false,
        cmd: down(VK_CONTROL as i32),
    }
}

fn translate_vk(vk: u16) -> Option<Key> {
    match vk {
        VK_RETURN => Some(Key::Enter),
        VK_BACK => Some(Key::Backspace),
        VK_ESCAPE => Some(Key::Escape),
        VK_TAB => Some(Key::Tab),
        VK_LEFT => Some(Key::Left),
        VK_RIGHT => Some(Key::Right),
        VK_UP => Some(Key::Up),
        VK_DOWN => Some(Key::Down),
        b' '..=b'~' => Some(Key::Text((vk as u8 as char).to_ascii_lowercase().to_string().into())),
        _ => None,
    }
}

fn mouse_xy(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam & 0xFFFF) as i16 as f32 / scale;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / scale;
    (x, y)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinViewState };
    if let Some(state) = unsafe { ptr.as_mut() } {
        match msg {
            WM_TIMER if wparam == TIMER_ID => {
                state.host.frame();
                return 0;
            }
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as f32 / state.scale;
                let h = ((lparam >> 16) & 0xFFFF) as f32 / state.scale;
                state.host.resize((w, h), state.scale);
                return 0;
            }
            WM_MOUSEMOVE => {
                let (x, y) = mouse_xy(lparam, state.scale);
                state.host.runtime_mut().pointer_move(x, y);
                return 0;
            }
            WM_LBUTTONDOWN => {
                unsafe {
                    SetCapture(hwnd);
                    SetFocus(hwnd);
                }
                let (x, y) = mouse_xy(lparam, state.scale);
                state.host.runtime_mut().pointer_down(x, y);
                state.host.frame();
                return 0;
            }
            WM_LBUTTONUP => {
                let (x, y) = mouse_xy(lparam, state.scale);
                state.host.runtime_mut().pointer_up(x, y);
                state.host.frame();
                unsafe { ReleaseCapture() };
                return 0;
            }
            WM_MOUSEWHEEL => {
                let (x, y) = mouse_xy(lparam, state.scale);
                let delta = ((wparam >> 16) & 0xFFFF) as i16 as f32 / 120.0 * 40.0;
                let mut ev = WheelEvent::default();
                ev.x = x;
                ev.y = y;
                ev.dx = 0.0;
                ev.dy = delta;
                state.host.runtime_mut().wheel_event(ev);
                state.host.frame();
                return 0;
            }
            WM_KEYDOWN => {
                if let Some(key) = translate_vk(wparam as u16) {
                    state.host.runtime_mut().key(KeyEvent {
                        key,
                        mods: current_mods(),
                    });
                    state.host.frame();
                }
                return 0;
            }
            WM_KEYUP => {
                if let Some(key) = translate_vk(wparam as u16) {
                    let _ = state.host.runtime_mut().key_up(KeyEvent {
                        key,
                        mods: current_mods(),
                    });
                    state.host.frame();
                }
                return 0;
            }
            WM_DESTROY => {
                unsafe { KillTimer(hwnd, TIMER_ID) };
                return 0;
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct WindowsEditorHandle {
    hwnd: HWND,
    state: *mut WinViewState,
}

// SAFETY: Host DAWs create and destroy plugin editors on the UI thread.
unsafe impl Send for WindowsEditorHandle {}

impl Drop for WindowsEditorHandle {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.hwnd, TIMER_ID);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            if !self.state.is_null() {
                let mut boxed = Box::from_raw(self.state);
                boxed.host.detach_surface();
                drop(boxed);
            }
            DestroyWindow(self.hwnd);
        }
    }
}

pub fn spawn(parent_hwnd: *mut c_void, ctx: EditorContext) -> Result<WindowsEditorHandle, String> {
    if parent_hwnd.is_null() {
        return Err("null parent HWND pointer".to_owned());
    }
    let scale = ctx.scale_factor.max(1.0);
    let hinst = ensure_class_registered();
    let w = (WINDOW_WIDTH * scale).round() as i32;
    let h = (WINDOW_HEIGHT * scale).round() as i32;

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            CLASS_NAME.as_ptr(),
            CLASS_NAME.as_ptr(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            w,
            h,
            parent_hwnd as HWND,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW failed for child editor window".to_owned());
    }

    let nz_hwnd = NonZeroIsize::new(hwnd as isize)
        .ok_or_else(|| "child HWND was unexpectedly zero".to_owned())?;
    let mut win_handle = Win32WindowHandle::new(nz_hwnd);
    win_handle.hinstance = NonZeroIsize::new(hinst as isize);

    let spec = kazooyah_ui::build_app_spec(
        Arc::clone(&ctx.shared_params),
        Arc::clone(&ctx.meters),
        Arc::clone(&ctx.ui_events),
        Some(Arc::clone(&ctx.on_param)),
    );
    let ui_state = kazooyah_ui::make_initial_state(
        ctx.shared_params,
        ctx.meters,
        ctx.ui_events,
        Some(ctx.on_param),
    );
    let wake: rune::Waker = Arc::new(|| {});

    // SAFETY: `hwnd` is a live child window that outlives `LayerHost`.
    let mut host = unsafe {
        LayerHost::from_window_handle(
            RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            RawWindowHandle::Win32(win_handle),
            &spec,
            ui_state,
            (WINDOW_WIDTH, WINDOW_HEIGHT),
            scale,
            true,
            wake,
        )?
    };
    host.frame();

    let boxed = Box::into_raw(Box::new(WinViewState { host, scale }));
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize);
        SetTimer(hwnd, TIMER_ID, 16, None);
    }

    Ok(WindowsEditorHandle { hwnd, state: boxed })
}

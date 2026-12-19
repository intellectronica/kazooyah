//! Linux X11 child-window host bridge for `rune::embed::LayerHost`.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use kazooyah_ui::{WINDOW_HEIGHT, WINDOW_WIDTH};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, XlibDisplayHandle, XlibWindowHandle,
};
use rune::embed::LayerHost;
use rune::{Key, KeyEvent, Mods, WheelEvent};
use x11_dl::xlib::{
    ButtonPress, ButtonPressMask, ButtonRelease, ButtonReleaseMask, ConfigureNotify, Display,
    ExposureMask, KeyPress, KeyPressMask, KeyRelease, KeyReleaseMask, MotionNotify,
    PointerMotionMask, StructureNotifyMask, Window, XEvent, Xlib,
};

use super::EditorContext;

pub struct LinuxEditorHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for LinuxEditorHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub fn spawn(parent_x11_window: u32, ctx: EditorContext) -> Result<LinuxEditorHandle, String> {
    if parent_x11_window == 0 {
        return Err("parent X11 window ID is 0".to_owned());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);

    let thread = std::thread::Builder::new()
        .name("kazooyah-x11-editor".to_owned())
        .spawn(move || {
            if let Err(err) = run_x11_loop(parent_x11_window, ctx, thread_stop) {
                eprintln!("kazooyah-plugin: X11 editor exited with error: {err}");
            }
        })
        .map_err(|e| format!("failed to spawn X11 editor thread: {e}"))?;

    Ok(LinuxEditorHandle {
        stop,
        thread: Some(thread),
    })
}

fn run_x11_loop(
    parent_x11_window: u32,
    ctx: EditorContext,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    let xlib = Xlib::open().map_err(|e| format!("failed to load libX11: {e}"))?;
    let display: *mut Display = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
    if display.is_null() {
        return Err("XOpenDisplay returned null".to_owned());
    }

    let scale = ctx.scale_factor.max(1.0);
    let width = (WINDOW_WIDTH * scale).round() as u32;
    let height = (WINDOW_HEIGHT * scale).round() as u32;

    let child: Window = unsafe {
        let win = (xlib.XCreateSimpleWindow)(
            display,
            parent_x11_window as Window,
            0,
            0,
            width,
            height,
            0,
            0,
            0,
        );
        (xlib.XSelectInput)(
            display,
            win,
            ExposureMask
                | ButtonPressMask
                | ButtonReleaseMask
                | PointerMotionMask
                | KeyPressMask
                | KeyReleaseMask
                | StructureNotifyMask,
        );
        (xlib.XMapWindow)(display, win);
        (xlib.XFlush)(display);
        win
    };

    let display_handle = RawDisplayHandle::Xlib(XlibDisplayHandle::new(
        NonNull::new(display as *mut c_void),
        unsafe { (xlib.XDefaultScreen)(display) },
    ));
    let window_handle = RawWindowHandle::Xlib(XlibWindowHandle::new(child));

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

    let host_res = unsafe {
        LayerHost::from_window_handle(
            display_handle,
            window_handle,
            &spec,
            ui_state,
            (WINDOW_WIDTH, WINDOW_HEIGHT),
            scale,
            true,
            wake,
        )
    };
    let mut host = match host_res {
        Ok(h) => h,
        Err(err) => {
            unsafe {
                (xlib.XDestroyWindow)(display, child);
                (xlib.XCloseDisplay)(display);
            }
            return Err(err);
        }
    };

    while !stop.load(Ordering::Acquire) {
        unsafe {
            while (xlib.XPending)(display) > 0 {
                let mut ev: XEvent = std::mem::zeroed();
                (xlib.XNextEvent)(display, &mut ev);
                match ev.get_type() {
                    MotionNotify => {
                        let e = ev.motion;
                        host.runtime_mut()
                            .pointer_move(e.x as f32 / scale, e.y as f32 / scale);
                    }
                    ButtonPress => {
                        let e = ev.button;
                        let (x, y) = (e.x as f32 / scale, e.y as f32 / scale);
                        match e.button {
                            1 => host.runtime_mut().pointer_down(x, y),
                            4 => {
                                let mut ev = WheelEvent::default();
                                ev.x = x;
                                ev.y = y;
                                ev.dx = 0.0;
                                ev.dy = 40.0;
                                host.runtime_mut().wheel_event(ev);
                            }
                            5 => {
                                let mut ev = WheelEvent::default();
                                ev.x = x;
                                ev.y = y;
                                ev.dx = 0.0;
                                ev.dy = -40.0;
                                host.runtime_mut().wheel_event(ev);
                            }
                            _ => {}
                        }
                    }
                    ButtonRelease => {
                        let e = ev.button;
                        if e.button == 1 {
                            host.runtime_mut()
                                .pointer_up(e.x as f32 / scale, e.y as f32 / scale);
                        }
                    }
                    KeyPress | KeyRelease => {
                        let mut ke = ev.key;
                        let mut buf = [0_i8; 8];
                        let len = (xlib.XLookupString)(
                            &mut ke,
                            buf.as_mut_ptr(),
                            buf.len() as i32,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                        );
                        if len > 0 {
                            let bytes = std::slice::from_raw_parts(
                                buf.as_ptr() as *const u8,
                                len as usize,
                            );
                            if let Ok(text) = std::str::from_utf8(bytes) {
                                let kev = KeyEvent {
                                    key: Key::Text(text.to_owned().into()),
                                    mods: Mods::default(),
                                };
                                if ev.get_type() == KeyPress {
                                    host.runtime_mut().key(kev);
                                } else {
                                    let _ = host.runtime_mut().key_up(kev);
                                }
                            }
                        }
                    }
                    ConfigureNotify => {
                        let e = ev.configure;
                        host.resize((e.width as f32 / scale, e.height as f32 / scale), scale);
                    }
                    _ => {}
                }
            }
        }
        host.frame();
        std::thread::sleep(Duration::from_millis(16));
    }

    host.detach_surface();
    drop(host);
    unsafe {
        (xlib.XDestroyWindow)(display, child);
        (xlib.XCloseDisplay)(display);
    }
    Ok(())
}

//! macOS `NSView` + `CAMetalLayer` host bridge for `rune::embed::LayerHost`.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;

use kazooyah_ui::{KazooyahUiState, WINDOW_HEIGHT, WINDOW_WIDTH};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSView};
use objc2_foundation::{
    NSDefaultRunLoopMode, NSObjectProtocol, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes,
    NSSize, NSTimer,
};
use objc2_quartz_core::{CALayer, CAMetalLayer};
use rune::embed::LayerHost;
use rune::{Key, KeyEvent, Mods, WheelEvent};

use super::EditorContext;

/// Ivars stored on the custom `KazooyahRuneView` AppKit subclass.
pub struct ViewIvars {
    host: RefCell<Option<LayerHost<KazooyahUiState>>>,
    scale: RefCell<f32>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "KazooyahRuneView"]
    #[ivars = ViewIvars]
    pub struct KazooyahRuneView;

    unsafe impl NSObjectProtocol for KazooyahRuneView {}

    impl KazooyahRuneView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(wantsLayer))]
        fn wants_layer(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _timer: Option<&NSTimer>) {
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.frame();
            }
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, new_size: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: new_size] };
            let scale = self.backing_scale();
            *self.ivars().scale.borrow_mut() = scale;
            if let Some(layer) = self.layer() {
                layer.setContentsScale(scale as f64);
            }
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.resize((new_size.width as f32, new_size.height as f32), scale);
            }
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn view_did_change_backing_properties(&self) {
            let _: () = unsafe { msg_send![super(self), viewDidChangeBackingProperties] };
            let scale = self.backing_scale();
            *self.ivars().scale.borrow_mut() = scale;
            if let Some(layer) = self.layer() {
                layer.setContentsScale(scale as f64);
            }
            let bounds = self.bounds();
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.resize((bounds.size.width as f32, bounds.size.height as f32), scale);
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if let Some(win) = self.window() {
                let _ = win.makeFirstResponder(Some(self));
            }
            let (x, y) = self.local_point(event);
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().pointer_down(x, y);
                host.frame();
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let (x, y) = self.local_point(event);
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().pointer_move(x, y);
                host.frame();
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let (x, y) = self.local_point(event);
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().pointer_up(x, y);
                host.frame();
            }
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let (x, y) = self.local_point(event);
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().pointer_move(x, y);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().pointer_leave();
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let (x, y) = self.local_point(event);
            let dx = event.scrollingDeltaX() as f32;
            let dy = event.scrollingDeltaY() as f32;
            let precise = event.hasPreciseScrollingDeltas();
            let mut ev = WheelEvent::default();
            ev.x = x;
            ev.y = y;
            ev.precise = precise;
            if precise {
                ev.dx = dx;
                ev.dy = dy;
            } else {
                ev.dx = dx * 16.0;
                ev.dy = dy * 16.0;
            }
            let mut slot = self.ivars().host.borrow_mut();
            if let Some(host) = slot.as_mut() {
                host.runtime_mut().wheel_event(ev);
                host.frame();
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if let Some(key_ev) = translate_ns_key(event) {
                let is_repeat = event.isARepeat();
                let mut slot = self.ivars().host.borrow_mut();
                if let Some(host) = slot.as_mut() {
                    if is_repeat {
                        host.runtime_mut().repeat_key(key_ev);
                    } else {
                        host.runtime_mut().key(key_ev);
                    }
                    host.frame();
                }
            }
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            if let Some(key_ev) = translate_ns_key(event) {
                let mut slot = self.ivars().host.borrow_mut();
                if let Some(host) = slot.as_mut() {
                    let _ = host.runtime_mut().key_up(key_ev);
                    host.frame();
                }
            }
        }
    }
);

impl KazooyahRuneView {
    fn new(mtm: MainThreadMarker, frame: NSRect, scale: f32) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars {
            host: RefCell::new(None),
            scale: RefCell::new(scale),
        });
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn local_point(&self, event: &NSEvent) -> (f32, f32) {
        let loc: NSPoint = event.locationInWindow();
        let pt: NSPoint = self.convertPoint_fromView(loc, None);
        // `isFlipped` returns `true`, so AppKit already delivers y-down logical points.
        (pt.x as f32, pt.y as f32)
    }

    fn backing_scale(&self) -> f32 {
        if let Some(win) = self.window() {
            let s = win.backingScaleFactor() as f32;
            if s.is_finite() && s >= 0.5 {
                return s;
            }
        }
        (*self.ivars().scale.borrow()).max(1.0)
    }
}

fn translate_ns_key(event: &NSEvent) -> Option<KeyEvent> {
    let flags = event.modifierFlags();
    let mods = Mods {
        shift: flags.contains(NSEventModifierFlags::Shift),
        ctrl: flags.contains(NSEventModifierFlags::Control),
        alt: flags.contains(NSEventModifierFlags::Option),
        logo: flags.contains(NSEventModifierFlags::Command),
        cmd: flags.contains(NSEventModifierFlags::Command),
    };

    let key = match event.keyCode() {
        36 => Key::Enter,
        51 => Key::Backspace,
        53 => Key::Escape,
        48 => Key::Tab,
        49 => Key::Text(" ".into()),
        123 => Key::Left,
        124 => Key::Right,
        125 => Key::Down,
        126 => Key::Up,
        _ => {
            let chars = event.charactersIgnoringModifiers()?;
            let s = chars.to_string();
            if s.is_empty() {
                return None;
            }
            Key::Text(s)
        }
    };

    Some(KeyEvent { key, mods })
}

/// Owned editor handle; `nih_plug` requires `Box<dyn Any + Send>`.
///
/// The underlying AppKit `NSView`, `CAMetalLayer`, `NSTimer`, and `LayerHost` are always
/// created and dropped on the main UI thread per AUv2/VST3/CLAP contract.
pub struct MacosEditorHandle {
    view: *mut KazooyahRuneView,
    timer: *mut NSTimer,
}

// SAFETY: Host DAWs always spawn and drop plugin editors on the macOS main thread.
unsafe impl Send for MacosEditorHandle {}

impl Drop for MacosEditorHandle {
    fn drop(&mut self) {
        if let Some(_mtm) = MainThreadMarker::new() {
            unsafe {
                // 1. Stop timer ticks first so no callback can race teardown.
                if let Some(timer) = Retained::from_raw(self.timer) {
                    timer.invalidate();
                }
                // 2. Detach swapchain surface and drop LayerHost before removing the NSView.
                if let Some(view) = Retained::from_raw(self.view) {
                    if let Some(mut host) = view.ivars().host.borrow_mut().take() {
                        host.detach_surface();
                        drop(host);
                    }
                    // 3. Remove child view from host parent view.
                    view.removeFromSuperview();
                }
            }
        }
    }
}

pub fn spawn(parent_ns_view: *mut c_void, ctx: EditorContext) -> Result<MacosEditorHandle, String> {
    if parent_ns_view.is_null() {
        return Err("null parent NSView pointer".to_owned());
    }
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| "plugin editor spawned off the macOS main thread".to_owned())?;

    // SAFETY: Host guarantees `parent_ns_view` is a live `NSView *` outliving this editor.
    let parent_view: &NSView = unsafe { &*(parent_ns_view as *const NSView) };

    let frame = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64),
    );
    let initial_scale = parent_view
        .window()
        .map(|w| w.backingScaleFactor() as f32)
        .filter(|s| s.is_finite() && *s >= 0.5)
        .unwrap_or_else(|| ctx.scale_factor.max(1.0));

    let view = KazooyahRuneView::new(mtm, frame, initial_scale);
    let metal_layer = CAMetalLayer::new();
    metal_layer.setContentsScale(initial_scale as f64);
    metal_layer.setOpaque(true);
    let layer_ref: &CALayer = &metal_layer;
    view.setWantsLayer(true);
    view.setLayer(Some(layer_ref));
    parent_view.addSubview(&view);

    let layer_ptr = Retained::as_ptr(&metal_layer) as *mut c_void;
    let spec = kazooyah_ui::build_app_spec(
        Arc::clone(&ctx.shared_params),
        Arc::clone(&ctx.meters),
        Arc::clone(&ctx.ui_events),
        Some(Arc::clone(&ctx.on_param)),
    );
    let state = kazooyah_ui::make_initial_state(
        ctx.shared_params,
        ctx.meters,
        ctx.ui_events,
        Some(ctx.on_param),
    );
    let wake: rune::Waker = Arc::new(|| {});

    // SAFETY: `metal_layer` is owned by `view` (retained until after `host.detach_surface()`
    // and `drop(host)` in `MacosEditorHandle::drop`), and we are on the main thread.
    let mut host = unsafe {
        LayerHost::from_core_animation_layer(
            layer_ptr,
            &spec,
            state,
            (WINDOW_WIDTH, WINDOW_HEIGHT),
            initial_scale,
            true,
            wake,
        )?
    };
    host.frame();
    *view.ivars().host.borrow_mut() = Some(host);

    // Drive 60 Hz frame pump in common run-loop modes so animations run during DAW drags.
    let timer = unsafe {
        let target: &AnyObject = &*(Retained::as_ptr(&view) as *const AnyObject);
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            1.0 / 60.0,
            target,
            objc2::sel!(tick:),
            None,
            true,
        )
    };
    let run_loop = NSRunLoop::currentRunLoop();
    unsafe {
        run_loop.addTimer_forMode(&timer, NSRunLoopCommonModes);
        run_loop.addTimer_forMode(&timer, NSDefaultRunLoopMode);
        let _: () = msg_send![&*view, setNeedsDisplay: true];
    }

    Ok(MacosEditorHandle {
        view: Retained::into_raw(view),
        timer: Retained::into_raw(timer),
    })
}

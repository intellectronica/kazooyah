//! Embedded Rune `nih_plug::editor::Editor` implementation across macOS, Windows, and Linux.

use std::any::Any;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use kazooyah_dsp::{MeterState, ParamState, UiEventQueue};
use kazooyah_ui::{ParamCallback, ParamGesture, WINDOW_HEIGHT, WINDOW_WIDTH};
use nih_plug::prelude::{Editor, GuiContext, ParentWindowHandle};

use crate::params::KazooyahParams;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

/// Shared handle bundle handed into the platform editor bridge.
pub struct EditorContext {
    pub shared_params: Arc<ParamState>,
    pub meters: Arc<MeterState>,
    pub ui_events: Arc<UiEventQueue>,
    pub on_param: ParamCallback,
    pub scale_factor: f32,
}

pub struct KazooyahEditor {
    params: Arc<KazooyahParams>,
    shared_params: Arc<ParamState>,
    meters: Arc<MeterState>,
    ui_events: Arc<UiEventQueue>,
    scale_bits: AtomicU32,
}

impl KazooyahEditor {
    pub fn new(
        params: Arc<KazooyahParams>,
        shared_params: Arc<ParamState>,
        meters: Arc<MeterState>,
        ui_events: Arc<UiEventQueue>,
    ) -> Self {
        Self {
            params,
            shared_params,
            meters,
            ui_events,
            scale_bits: AtomicU32::new(1.0_f32.to_bits()),
        }
    }

    fn make_param_callback(&self, context: Arc<dyn GuiContext>) -> ParamCallback {
        let params = Arc::clone(&self.params);
        let shared = Arc::clone(&self.shared_params);
        Arc::new(move |gesture| match gesture {
            ParamGesture::Begin(id) => {
                let ptr = params.param_ptr(id);
                // SAFETY: `ptr` refers to a live field of `params` owned by this plugin instance
                // and outliving the editor callback.
                unsafe { context.raw_begin_set_parameter(ptr) };
            }
            ParamGesture::Change(id, norm) => {
                let clamped = if norm.is_finite() {
                    norm.clamp(0.0, 1.0)
                } else {
                    id.normalize(id.default_plain())
                };
                shared.set_normalized(id, clamped);
                let ptr = params.param_ptr(id);
                // SAFETY: `ptr` refers to a live field of `params` owned by this plugin instance
                // and outliving the editor callback.
                unsafe { context.raw_set_parameter_normalized(ptr, clamped) };
            }
            ParamGesture::End(id) => {
                let ptr = params.param_ptr(id);
                // SAFETY: `ptr` refers to a live field of `params` owned by this plugin instance
                // and outliving the editor callback.
                unsafe { context.raw_end_set_parameter(ptr) };
            }
        })
    }
}

impl Editor for KazooyahEditor {
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        let scale_factor = f32::from_bits(self.scale_bits.load(Ordering::Relaxed)).max(1.0);
        let ed_ctx = EditorContext {
            shared_params: Arc::clone(&self.shared_params),
            meters: Arc::clone(&self.meters),
            ui_events: Arc::clone(&self.ui_events),
            on_param: self.make_param_callback(context),
            scale_factor,
        };

        #[cfg(target_os = "macos")]
        {
            match parent {
                ParentWindowHandle::AppKitNsView(ns_view) => {
                    match macos::spawn(ns_view, ed_ctx) {
                        Ok(handle) => return Box::new(handle),
                        Err(err) => {
                            eprintln!("kazooyah-plugin: failed to attach macOS editor: {err}");
                        }
                    }
                }
                _ => eprintln!("kazooyah-plugin: unexpected parent window handle on macOS"),
            }
        }

        #[cfg(target_os = "windows")]
        {
            match parent {
                ParentWindowHandle::Win32Hwnd(hwnd) => {
                    match windows::spawn(hwnd, ed_ctx) {
                        Ok(handle) => return Box::new(handle),
                        Err(err) => {
                            eprintln!("kazooyah-plugin: failed to attach Windows editor: {err}");
                        }
                    }
                }
                _ => eprintln!("kazooyah-plugin: unexpected parent window handle on Windows"),
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            match parent {
                ParentWindowHandle::X11Window(x11_window) => {
                    match linux::spawn(x11_window, ed_ctx) {
                        Ok(handle) => return Box::new(handle),
                        Err(err) => {
                            eprintln!("kazooyah-plugin: failed to attach X11 editor: {err}");
                        }
                    }
                }
                _ => eprintln!("kazooyah-plugin: unexpected parent window handle on Linux"),
            }
        }

        Box::new(())
    }

    fn size(&self) -> (u32, u32) {
        (WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32)
    }

    fn set_scale_factor(&self, factor: f32) -> bool {
        if factor.is_finite() && (0.5..=4.0).contains(&factor) {
            self.scale_bits.store(factor.to_bits(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {}

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {}

    fn param_values_changed(&self) {}
}

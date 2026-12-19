//! Standalone Kazooyah desktop application.

mod audio;
mod midi;

use std::sync::Arc;

use kazooyah_dsp::{MeterState, ParamState, UiEventQueue};

fn main() {
    let params = Arc::new(ParamState::new());
    let meters = Arc::new(MeterState::new());
    let ui_events = Arc::new(UiEventQueue::new());

    let midi = midi::MidiHandle::connect_all();
    let _audio = match audio::AudioHandle::start(
        Arc::clone(&params),
        Arc::clone(&meters),
        Arc::clone(&ui_events),
        midi.queues.clone(),
    ) {
        Ok(stream) => Some(stream),
        Err(err) => {
            eprintln!("kazooyah: audio unavailable ({err}); launching UI without sound");
            None
        }
    };

    let spec = kazooyah_ui::build_app_spec(
        Arc::clone(&params),
        Arc::clone(&meters),
        Arc::clone(&ui_events),
        None,
    );
    rune::App::new_with(spec, move || {
        kazooyah_ui::make_initial_state(params, meters, ui_events, None)
    })
    .run();
}

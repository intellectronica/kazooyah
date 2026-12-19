//! Runs Kazooyah's Rune UI with selectable scenes (`idle`, `playing`, `space_echo_menu`, `trim`)
//! and supports headless `--snap out.png --scene <name> --at <secs>` rendering.

use std::sync::Arc;

use kazooyah_dsp::{MeterState, ParamState, UiEventQueue};
use kazooyah_ui::{build_app_spec, make_initial_state};

fn main() {
    let params = Arc::new(ParamState::new());
    let meters = Arc::new(MeterState::new());
    let ui_events = Arc::new(UiEventQueue::new());
    let spec = build_app_spec(
        params.clone(),
        meters.clone(),
        ui_events.clone(),
        None,
    );
    let initial = make_initial_state(params, meters, ui_events, None);
    spec.with_state(initial).run();
}

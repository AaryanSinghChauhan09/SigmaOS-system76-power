//! SigmaOS-system76-power — thin CLI entry point.
//!
//! The library lives in `src/lib.rs`; this binary only wires argv/stdout.

use sigmaos_system76_power_lib::{Component, ComponentLifecycle};

fn main() {
    let mut component = Component::new();
    if let Err(e) = component.init().and_then(|_| component.run()) {
        eprintln!("SigmaOS-system76-power: {e}");
        std::process::exit(1);
    }
    println!("SigmaOS-system76-power: ok");
}

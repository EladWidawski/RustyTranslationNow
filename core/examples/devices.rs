//! Prints the sound devices the app sees: `cargo run --example devices`
fn main() {
    println!("inputs: {:#?}\noutputs: {:#?}", lt_core::audio::list(true), lt_core::audio::list(false));
}

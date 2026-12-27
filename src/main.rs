//! The program itself is in `lib.rs`, so the fuzz target can use it too.
fn main() {
    std::process::exit(clownpunk::start());
}

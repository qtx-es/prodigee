//! What the program does with `--plugin`, for the tests.

fn main() -> Result<(), String> {
    prodigee_plugins::serve(&std::env::args().nth(2).ok_or("prodigee starts this by itself")?)
}

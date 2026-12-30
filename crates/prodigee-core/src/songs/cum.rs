use crate::project::Project;
use crate::take::Takes;

/// An aria of the *Nisi Dominus* by Vivaldi. It was made in the window and not
/// here, so it is the project as it was saved. What it sings is in `library/sung`.
pub fn song() -> (Project, Takes) {
    crate::file::load(include_bytes!("cum.json")).expect("tested")
}

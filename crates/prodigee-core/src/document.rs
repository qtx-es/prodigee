//! A project being edited: with its undo and redo.

use crate::ops::Op;
use crate::project::Project;

const DEPTH: usize = 200;

struct Step {
    label: String,
    before: Project,
}

#[derive(Default)]
pub struct Document {
    project: Project,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// While a knob is being turned, all its values are one step.
    gesture: Option<String>,
    pub dirty: bool,
}

impl Document {
    pub fn new(project: Project) -> Self {
        Document { project, ..Default::default() }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Applies the operations as a single step of undo.
    pub fn edit(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        self.seal();
        self.change(label, ops)
    }

    /// The same, but it joins the previous step if it has the same label and
    /// nobody called `seal` in between.
    pub fn drag(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        if self.gesture.as_deref() == Some(label) {
            return self.project.apply(ops);
        }
        self.change(label, ops)?;
        self.gesture = Some(label.into());
        Ok(())
    }

    pub fn seal(&mut self) {
        self.gesture = None;
    }

    fn change(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        let before = self.project.clone();
        self.project.apply(ops)?;
        if self.project != before {
            self.undo.push(Step { label: label.into(), before });
            if self.undo.len() > DEPTH {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
        Ok(())
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    pub fn undo(&mut self) {
        self.seal();
        if let Some(mut step) = self.undo.pop() {
            std::mem::swap(&mut self.project, &mut step.before);
            self.redo.push(step);
            self.dirty = true;
        }
    }

    pub fn redo(&mut self) {
        self.seal();
        if let Some(mut step) = self.redo.pop() {
            std::mem::swap(&mut self.project, &mut step.before);
            self.undo.push(step);
            self.dirty = true;
        }
    }
}

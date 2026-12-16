//! Lets a test choose the shape its thread writes. Tests run on many
//! threads in one process, so a test cannot set the shape of the process.

use std::cell::Cell;

use super::WriteShape;

thread_local! {
    static SHAPE: Cell<Option<WriteShape>> = const { Cell::new(None) };
}

pub(super) fn current() -> Option<WriteShape> {
    SHAPE.get()
}

/// Puts back the shape the thread wrote before, when dropped.
pub(crate) struct WritingAs {
    previous: Option<WriteShape>,
}

pub(crate) fn write_as(shape: WriteShape) -> WritingAs {
    WritingAs {
        previous: SHAPE.replace(Some(shape)),
    }
}

impl Drop for WritingAs {
    fn drop(&mut self) {
        SHAPE.set(self.previous);
    }
}

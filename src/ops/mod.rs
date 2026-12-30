// File operations: copy, move, rename, bin, writing notes; every one can be undone. `plan` looks, `run` does, `journal` remembers.
// The promise: nothing is overwritten without a question, nothing is deleted but into the bin, and an original goes
// only when its copy has been checked.

pub mod action;
pub mod bin;
pub mod clean;
pub mod edit;
pub mod journal;
pub mod plan;
pub mod run;
pub mod shrink;
#[cfg(test)]
pub mod testing;

pub use action::{act, offered, Action};
pub use bin::{Bin, BinError, NoBin, SystemBin, Token};
pub use clean::{clean, Clean};
pub use edit::{edit, Change, Edit};
pub use journal::{Back, Entry, Journal, UndoOutcome, What};
pub use plan::{check, companions, is_jpeg, is_raw, Check};
pub use run::{
    checksum, into_folders, rename, run, same_disk, to_bin, Answer, Mode, Outcome, Progress, Question,
    Reason, Skipped,
};
pub use shrink::{shrink, How, Left, Mark, Rule};

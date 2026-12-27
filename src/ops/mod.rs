// File operations: copy, move, rename, bin; every one can be undone. `plan` looks, `run` does, `journal` remembers.
// The promise: nothing is overwritten without a question, nothing is deleted but into the bin, and an original goes
// only when its copy has been checked.

pub mod bin;
pub mod journal;
pub mod plan;
pub mod run;
#[cfg(test)]
pub mod testing;

pub use bin::{Bin, BinError, NoBin, SystemBin, Token};
pub use journal::{Back, Entry, Journal, UndoOutcome, What};
pub use plan::{check, companions, is_jpeg, is_raw, Check};
pub use run::{
    checksum, rename, run, same_disk, to_bin, Answer, Mode, Outcome, Progress, Question, Reason, Skipped,
};

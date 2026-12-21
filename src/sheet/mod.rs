//! A timeline written before, worked on as a table: read into memory, narrowed, marked by
//! the analyst, summed up, handed to agentc00pr. The window (`--ui`) and the table options
//! of the command line (`--filter-out`, `--mark`, `--density-out`, `--files-out`,
//! `--areas-out`, `--rules-out`, `--to-agentc00pr`, `--state`) are built on these same pieces, so
//! what one does the other does too. None of it needs the window: it is in every build.

pub mod agentlink;
pub mod err;
pub mod filter;
#[allow(unsafe_code)]
pub mod machine;
pub mod marks;
pub mod ops;
pub mod records;
pub mod remember;
pub mod statefile;
pub mod summary;
pub mod table;

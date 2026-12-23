pub mod encoding;
pub mod path;
pub mod watch;

pub use encoding::{detect_eol, read_text_file, write_text_file, TextFile};

//! # pieeg
//!
//! A Rust driver for the **PiEEG**, an ADS1299 hat for the Raspberry Pi: SPI
//! and a data-ready GPIO line (board id 56). Linux only; elsewhere the board reports itself unsupported.
//!
//! The API is the [`core::Board`] trait:
//! `prepare_session`, `start_stream`, `get_board_data` /
//! `get_current_board_data`, `insert_marker`, `stop_stream`,
//! `release_session`. Data comes back as one `Vec<f64>` per row of the board
//! descriptor ([`descr`]).
//!
//! ```no_run
//! use pieeg::prelude::*;
//!
//! # fn main() -> pieeg::Result<()> {
//! let mut board = PiEeg::new(InputParams::default()); // /dev/spidev0.0
//! board.prepare_session()?;
//! board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
//! std::thread::sleep(std::time::Duration::from_secs(1));
//! let data = board.get_board_data(None, Preset::Default)?;
//! board.release_session()?;
//! # Ok(())
//! # }
//! ```

pub mod board;
pub mod core;
pub mod descr;
#[cfg(feature = "lsl")]
mod lsl;

pub use crate::core::{Error, Result};

/// The `rlsl` the LSL outlets are built on (feature `rlsl-013`). Use it from
/// here rather than depending on `rlsl` yourself, so both stay one version.
#[cfg(feature = "rlsl-013")]
pub use rlsl;

pub mod prelude {
    pub use crate::board::PiEeg;
    pub use crate::core::{Board, InputParams, DEFAULT_BUFFER_SIZE};
    pub use crate::descr::{BoardDescr, Preset};
}

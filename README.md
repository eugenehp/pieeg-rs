# pieeg

Rust driver for the **PiEEG** Raspberry Pi hat (board id 56): SPI on `params.serial_port`
(`/dev/spidev0.0` by default; mode 1, 1 MHz), data-ready on GPIO 26 of
`/dev/gpiochip0` (falling edge, 1 s poll), the ADS1299 register set
and SDATAC / START on `start_stream`, STOP on `stop_stream`, and 27-byte
frames scaled by 0.27 to µV with a host timestamp and package counter.

Linux only (the SPI and GPIO character devices, through `spidev` and
`gpiocdev`); on other systems every call reports the board unsupported. Enable SPI on the Pi
(`raspi-config`) and run with access to `/dev/spidev0.0` and
`/dev/gpiochip0`.

```rust
use pieeg::prelude::*;

fn main() -> pieeg::Result<()> {
    let mut board = PiEeg::new(InputParams::default()); // /dev/spidev0.0
    board.prepare_session()?;
    board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
    std::thread::sleep(std::time::Duration::from_secs(1));
    let data = board.get_board_data(None, Preset::Default)?;
    board.release_session()?;
    Ok(())
}
```

The API is one `Board` trait: `prepare_session`, `start_stream`,
`get_board_data` / `get_current_board_data`, `insert_marker`, `stop_stream`,
`release_session`. Data comes back as one `Vec<f64>` per row of the board
descriptor (`descr`).

Streamers: pass `file://<path>:w`,
`streaming_board://<multicast ip>:<port>` or `plotjuggler_udp://<ip>:<port>` to
`start_stream`, or add and remove them with `add_streamer` / `delete_streamer`.

With the `rlsl-013` feature, `lsl://<name>:<group>` streams a preset to a Lab
Streaming Layer outlet (through [`rlsl`](https://crates.io/crates/rlsl), re-exported
as `pieeg::rlsl`). `rlsl` is GPL-3.0, so a build with that feature is GPL-3.0.

MIT licensed.

//! The PiEEG driver.
//!
//! PiEEG is an ADS1299 hat for the Raspberry Pi: SPI on
//! `params.serial_port` (`/dev/spidev0.0` by default; mode 1, 1 MHz, MSB
//! first) and its data-ready line on GPIO 26 of `/dev/gpiochip0`. Starting
//! the stream writes the ADS1299 register set and starts conversions; each
//! falling edge of data-ready is a 27-byte frame (3 status bytes, then 8
//! big-endian 24-bit channels), scaled by 0.27 to µV.
//!
//! Linux only; elsewhere
//! the board reports itself unsupported.

use crate::core::{Board, Buffers, Error, InputParams, Result};
use crate::descr::{self, BoardDescr};

/// The default SPI device.
pub const DEFAULT_SPI: &str = "/dev/spidev0.0";
/// The data-ready line.
pub const DRDY_GPIO: u32 = 26;
/// The GPIO chip.
pub const GPIO_CHIP: &str = "/dev/gpiochip0";
/// Counts to µV.
pub const SCALE: f64 = 0.27;
/// Bytes per frame.
pub const FRAME: usize = 27;

/// The start sequence: `(register, value)` writes, then the SDATAC
/// and START commands.
pub const REGISTERS: [(u8, u8); 13] = [
    (0x14, 0x80), // GPIO: LED
    (0x05, 0x00), // CH1SET
    (0x06, 0x00),
    (0x07, 0x00),
    (0x08, 0x00),
    (0x09, 0x00),
    (0x0A, 0x00),
    (0x0B, 0x00),
    (0x0C, 0x00), // CH8SET
    (0x15, 0x20), // MISC1
    (0x01, 0x96), // CONFIG1
    (0x02, 0xD4), // CONFIG2
    (0x03, 0xFF), // CONFIG3
];
pub const SDATAC: u8 = 0x10;
pub const START: u8 = 0x08;
pub const STOP: u8 = 0x0A;

/// The bytes that write `val` to register `reg` (WREG, one register).
pub fn write_reg_bytes(reg: u8, val: u8) -> [u8; 3] {
    [0x40 | reg, 0x00, val]
}

/// One row from a frame: channel `i` at bytes `3 + 3i`.
pub fn decode_frame(buf: &[u8; FRAME], d: &BoardDescr, package: &mut [f64]) {
    for (i, &ch) in d.eeg_channels.iter().enumerate() {
        let o = 3 * i + 3;
        let v = i32::from_be_bytes([
            if buf[o] > 127 { 0xFF } else { 0 },
            buf[o],
            buf[o + 1],
            buf[o + 2],
        ]);
        package[ch] = SCALE * f64::from(v);
    }
}

#[cfg(target_os = "linux")]
mod hw {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use gpiocdev::line::EdgeKind;
    use gpiocdev::Request;
    use spidev::{SpiModeFlags, Spidev, SpidevOptions, SpidevTransfer};

    use super::*;
    use crate::core::timestamp;
    use crate::descr::Preset;

    pub struct Hw {
        pub spi: Arc<Mutex<Spidev>>,
        pub drdy: Arc<Request>,
    }

    pub fn open(spi_path: &str) -> Result<Hw> {
        let drdy = Request::builder()
            .on_chip(GPIO_CHIP)
            .with_consumer("pieeg")
            .with_line(DRDY_GPIO)
            .as_input()
            .with_edge_detection(gpiocdev::line::EdgeDetection::FallingEdge)
            .request()
            .map_err(|e| Error::UnableToOpenPort(format!("{GPIO_CHIP} line {DRDY_GPIO}: {e}")))?;
        let mut spi = Spidev::open(spi_path)
            .map_err(|e| Error::UnableToOpenPort(format!("{spi_path}: {e}")))?;
        let opts = SpidevOptions::new()
            .bits_per_word(8)
            .max_speed_hz(1_000_000)
            .lsb_first(false)
            .mode(SpiModeFlags::SPI_MODE_1)
            .build();
        spi.configure(&opts)
            .map_err(|e| Error::UnableToOpenPort(format!("{spi_path}: {e}")))?;
        Ok(Hw {
            spi: Arc::new(Mutex::new(spi)),
            drdy: Arc::new(drdy),
        })
    }

    pub fn write(spi: &Mutex<Spidev>, bytes: &[u8]) -> Result<()> {
        let mut rx = vec![0u8; bytes.len()];
        let mut t = SpidevTransfer::read_write(bytes, &mut rx);
        spi.lock()
            .expect("spi")
            .transfer(&mut t)
            .map_err(|e| Error::BoardWrite(e.to_string()))?;
        let _ = std::io::stdout().flush();
        Ok(())
    }

    pub fn read_loop(
        hw: &Hw,
        keep_alive: Arc<AtomicBool>,
        buffers: Buffers,
        d: &'static BoardDescr,
    ) {
        let mut package = vec![0.0; d.num_rows];
        let mut counter: u32 = 0;
        let zero = [0u8; FRAME];
        while keep_alive.load(Ordering::SeqCst) {
            let ready = hw.drdy.wait_edge_event(Duration::from_millis(1000));
            let ts = timestamp();
            match ready {
                Ok(true) => {}
                Ok(false) => {
                    log::trace!("timeout on gpio poll");
                    continue;
                }
                Err(e) => {
                    log::error!("gpio poll failed: {e}");
                    continue;
                }
            }
            let Ok(ev) = hw.drdy.read_edge_event() else {
                continue;
            };
            if ev.kind != EdgeKind::Falling {
                continue;
            }
            let mut buf = [0u8; FRAME];
            {
                let mut t = SpidevTransfer::read_write(&zero, &mut buf);
                if hw.spi.lock().expect("spi").transfer(&mut t).is_err() {
                    continue;
                }
            }
            decode_frame(&buf, d, &mut package);
            package[d.timestamp_channel] = ts;
            if let Some(p) = d.package_num_channel {
                package[p] = f64::from(counter);
            }
            counter = counter.wrapping_add(1);
            buffers.push_package(&mut package, Preset::Default);
        }
    }
}

/// A PiEEG hat.
pub struct PiEeg {
    params: InputParams,
    buffers: Buffers,
    #[cfg(target_os = "linux")]
    hw: Option<hw::Hw>,
    #[cfg(target_os = "linux")]
    keep_alive: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(target_os = "linux")]
    thread: Option<std::thread::JoinHandle<()>>,
}

impl PiEeg {
    pub fn new(params: InputParams) -> Self {
        Self {
            params,
            buffers: Buffers::new(descr::PIEEG),
            #[cfg(target_os = "linux")]
            hw: None,
            #[cfg(target_os = "linux")]
            keep_alive: Default::default(),
            #[cfg(target_os = "linux")]
            thread: None,
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn unsupported<T>() -> Result<T> {
    Err(Error::Unsupported(
        "PiEEG needs Linux (SPI and GPIO character devices)".into(),
    ))
}

impl Board for PiEeg {
    fn board_id(&self) -> i32 {
        descr::PIEEG_ID
    }

    fn buffers(&self) -> &Buffers {
        &self.buffers
    }

    #[cfg(target_os = "linux")]
    fn is_prepared(&self) -> bool {
        self.hw.is_some()
    }

    #[cfg(not(target_os = "linux"))]
    fn is_prepared(&self) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    fn prepare_session(&mut self) -> Result<()> {
        if self.hw.is_some() {
            return Ok(());
        }
        let path = if self.params.serial_port.is_empty() {
            DEFAULT_SPI.to_string()
        } else {
            self.params.serial_port.clone()
        };
        self.hw = Some(hw::open(&path)?);
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn prepare_session(&mut self) -> Result<()> {
        let _ = &self.params;
        unsupported()
    }

    #[cfg(target_os = "linux")]
    fn start_stream(&mut self, buffer_size: usize, streamer_params: &str) -> Result<()> {
        use std::sync::atomic::Ordering;
        if self.thread.is_some() {
            return Err(Error::StreamAlreadyRunning);
        }
        let hw = self.hw.as_ref().ok_or(Error::BoardNotCreated)?;
        self.buffers.prepare(buffer_size, streamer_params)?;
        for (reg, val) in REGISTERS {
            hw::write(&hw.spi, &write_reg_bytes(reg, val)).map_err(|e| {
                log::error!("failed to write reg {reg}, error: {e}");
                e
            })?;
        }
        hw::write(&hw.spi, &[SDATAC])?;
        hw::write(&hw.spi, &[START])?;
        self.keep_alive.store(true, Ordering::SeqCst);
        let shared = hw::Hw {
            spi: std::sync::Arc::clone(&hw.spi),
            drdy: std::sync::Arc::clone(&hw.drdy),
        };
        let (keep_alive, buffers) = (
            std::sync::Arc::clone(&self.keep_alive),
            self.buffers.clone(),
        );
        let d = self
            .buffers
            .descr(crate::descr::Preset::Default)
            .expect("default preset");
        self.thread = Some(std::thread::spawn(move || {
            hw::read_loop(&shared, keep_alive, buffers, d)
        }));
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn start_stream(&mut self, _buffer_size: usize, _streamer_params: &str) -> Result<()> {
        unsupported()
    }

    #[cfg(target_os = "linux")]
    fn stop_stream(&mut self) -> Result<()> {
        use std::sync::atomic::Ordering;
        let t = self.thread.take().ok_or(Error::StreamThreadNotRunning)?;
        self.keep_alive.store(false, Ordering::SeqCst);
        let _ = t.join();
        match &self.hw {
            Some(hw) => hw::write(&hw.spi, &[STOP]),
            None => Ok(()),
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn stop_stream(&mut self) -> Result<()> {
        unsupported()
    }

    #[cfg(target_os = "linux")]
    fn release_session(&mut self) -> Result<()> {
        if self.hw.is_some() {
            if self.thread.is_some() {
                let _ = self.stop_stream();
            }
            self.buffers.free();
        }
        self.hw = None;
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    fn release_session(&mut self) -> Result<()> {
        unsupported()
    }

    fn config_board(&mut self, _config: &str) -> Result<String> {
        if !self.is_prepared() {
            return Err(Error::BoardNotReady("session is not prepared".into()));
        }
        Err(Error::Unsupported("PiEEG takes no configuration".into()))
    }
}

impl Drop for PiEeg {
    fn drop(&mut self) {
        let _ = self.release_session();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_registers() {
        let d = &descr::PIEEG[0].1;
        let mut buf = [0u8; FRAME];
        buf[3..6].copy_from_slice(&[0x00, 0x00, 0x0A]);
        buf[24..27].copy_from_slice(&[0xFF, 0xFF, 0xFF]);
        let mut p = vec![0.0; d.num_rows];
        decode_frame(&buf, d, &mut p);
        assert_eq!(p[d.eeg_channels[0]], 2.7);
        assert_eq!(p[d.eeg_channels[7]], -0.27);
        assert_eq!(write_reg_bytes(0x14, 0x80), [0x54, 0x00, 0x80]);
        assert_eq!(REGISTERS.len(), 13);
    }
}

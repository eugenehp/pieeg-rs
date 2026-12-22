//! Board descriptors — the row layout every sample follows.
//! Regenerate rather than edit by hand.

/// Presets: which stream of the board a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Preset {
    Default,
    Auxiliary,
    Ancillary,
}

/// One preset's layout: which row of a sample holds what.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardDescr {
    pub name: &'static str,
    pub sampling_rate: u32,
    pub num_rows: usize,
    pub timestamp_channel: usize,
    pub marker_channel: usize,
    pub package_num_channel: Option<usize>,
    pub battery_channel: Option<usize>,
    pub eeg_channels: &'static [usize],
    pub emg_channels: &'static [usize],
    pub ecg_channels: &'static [usize],
    pub eog_channels: &'static [usize],
    pub eda_channels: &'static [usize],
    pub ppg_channels: &'static [usize],
    pub accel_channels: &'static [usize],
    pub rotation_channels: &'static [usize],
    pub gyro_channels: &'static [usize],
    pub magnetometer_channels: &'static [usize],
    pub temperature_channels: &'static [usize],
    pub resistance_channels: &'static [usize],
    pub analog_channels: &'static [usize],
    pub optical_channels: &'static [usize],
    pub other_channels: &'static [usize],
    /// Comma-separated electrode names, where known.
    pub eeg_names: Option<&'static str>,
}

/// Board id 56 (`PIEEG`).
pub const PIEEG_ID: i32 = 56;

/// `PIEEG`'s presets.
pub static PIEEG: &[(Preset, BoardDescr)] = &[(
    Preset::Default,
    BoardDescr {
        name: "PIEEG",
        sampling_rate: 250,
        num_rows: 11,
        timestamp_channel: 9,
        marker_channel: 10,
        package_num_channel: Some(0),
        battery_channel: None,
        eeg_channels: &[1, 2, 3, 4, 5, 6, 7, 8],
        emg_channels: &[],
        ecg_channels: &[],
        eog_channels: &[],
        eda_channels: &[],
        ppg_channels: &[],
        accel_channels: &[],
        rotation_channels: &[],
        gyro_channels: &[],
        magnetometer_channels: &[],
        temperature_channels: &[],
        resistance_channels: &[],
        analog_channels: &[],
        optical_channels: &[],
        other_channels: &[],
        eeg_names: Some("Fp1,Fp2,C3,C4,P7,P8,O1,O2"),
    },
)];

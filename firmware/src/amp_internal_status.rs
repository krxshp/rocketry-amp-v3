#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, defmt::Format)]
pub enum OverwriteStatus {
    NotOverwritten,
    OverwriteEnabled,
    OverwriteDisabled,
}


#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd, defmt::Format)]
pub struct BatteryStatus {
    pub is_requested_enabled: bool, // the state of the enabled pin, not the actual eFuse state (can be disabled by PG)
    pub overwrite_status: OverwriteStatus,
    pub is_resetting: bool,
    pub is_power_good: bool, // the state of the PG pin: if its not good, the eFuse will disable
}

impl Default for BatteryStatus {
    fn default() -> Self {
        BatteryStatus {
            is_requested_enabled: false,
            overwrite_status: OverwriteStatus::NotOverwritten,
            is_resetting: false,
            is_power_good: false,
        }
    }
}

#[derive(Clone, Copy, Debug, defmt::Format)]
pub struct VoltageStatus {
    pub internal_bat_volt: f32,
}

#[derive(Clone, Debug, defmt::Format)]
// called True Status because its what AMP should be displaying
// 2+1*4 bytes: 6 (since each pin stores half a byte; but abv. its a full byte)
pub struct AmpTrueStatus {
    // for each pin:
    // 1. what state supposed to be in, 2. what set it in that state, 3. is power good for that pin

    // Can't use `#[packed_field(element_size_bits = "3")]` here due to packed_struct crate bug
    pub bat1: BatteryStatus,
    pub bat2: BatteryStatus,
    pub bat3: BatteryStatus,
    // pub bat4: BatteryStatus,
}

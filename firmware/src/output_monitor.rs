use crate::amp_internal_status::{AmpTrueStatus, OverwriteStatus};

use defmt::info;
use embassy_stm32::{exti::ExtiInput, gpio::Output};
use embassy_sync::{
    blocking_mutex::raw::NoopRawMutex,
    watch::{Receiver, Sender},
};
use embassy_time::Timer;

#[embassy_executor::task(pool_size = 3)]
pub async fn output_monitor_task(
    state_sender: Sender<'static, NoopRawMutex, AmpTrueStatus, 16>,
    mut state_reciever: Receiver<'static, NoopRawMutex, AmpTrueStatus, 16>,
    mut pg_pin: ExtiInput<'static>,
    battery_num: u16,
) {
    // have four instances of this task running
    loop {
        pg_pin.wait_for_any_edge().await;

        let mut current_state = state_reciever.get().await;

        // if the voltage is high
        if pg_pin.is_high() == true {
            // update watch depending on battery number
            match battery_num {
                1 => current_state.bat1.is_power_good = true,
                2 => current_state.bat2.is_power_good = true,
                3 => current_state.bat3.is_power_good = true,
                // 4 => current_state.bat4.is_power_good = true,
                _ => info!("Error 103: incorrect battery num."),
            }
        } else {
            // update watch depending on battery number
            match battery_num {
                1 => current_state.bat1.is_power_good = false,
                2 => current_state.bat2.is_power_good = false,
                3 => current_state.bat3.is_power_good = false,
                // 4 => current_state.bat4.is_power_good = false,
                _ => info!("Error 104: incorrect battery num."),
            }
        }
        state_sender.send(current_state);
    }
    // do NOT change the state of the EN pin based on the PG pin -- the eFuse itself will disable if PG == false
    // you need to keep the state of the current request in the EN pin
}

#[embassy_executor::task(pool_size = 3)]
pub async fn output_control_task(
    state_sender: Sender<'static, NoopRawMutex, AmpTrueStatus, 16>,
    mut enable_pin: Output<'static>,
    mut state_reciever: Receiver<'static, NoopRawMutex, AmpTrueStatus, 16>,
    battery_num: u16,
) {
    // await the watch for a change
    loop {
        let mut current_state = state_reciever.changed().await;

        let mut battery_status = match battery_num {
            1 => current_state.bat1,
            2 => current_state.bat2,
            3 => current_state.bat3,
            // 4 => current_state.bat4,
            _ => unreachable!(),
        };

        if battery_status.is_resetting {
            // wait 500ms when reseting a pin
            enable_pin.set_low();
            // we're fine "blocking" this pin because while reseting it should NOT change the enable pin
            Timer::after_millis(500).await;

            // since in that 500ms amps internal state could have changed get a new state
            // not waiting for the change, just get it so we can move on
            current_state = state_reciever.get().await;
            battery_status.is_resetting = false;

            // a reset is requested while the device is reseting: it will ignore the request message and countinue with whatever it was before

            match battery_status.overwrite_status {
                OverwriteStatus::OverwriteEnabled => enable_pin.set_high(),
                OverwriteStatus::OverwriteDisabled => enable_pin.set_low(),
                OverwriteStatus::NotOverwritten => {
                    if battery_status.is_requested_enabled {
                        enable_pin.set_high();
                    } else {
                        enable_pin.set_low();
                    }
                }
            }

            // have to send the current state back
            state_sender.send(current_state);

        // check the overwrite status and see if it should overwrite enable or disable
        } else if battery_status.overwrite_status == OverwriteStatus::OverwriteEnabled {
            enable_pin.set_high();
        } else if battery_status.overwrite_status == OverwriteStatus::OverwriteDisabled {
            enable_pin.set_low();

        // since OverwriteStatus::NotOverwritten is not a case covered by these if statements; it will be ignored
        // and amp will follow the following if statements where the "requested enable" case is covered
        } else if battery_status.is_requested_enabled {
            enable_pin.set_high();
        } else {
            enable_pin.set_low();
        }
    }
}

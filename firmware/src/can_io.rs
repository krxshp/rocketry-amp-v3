use crate::amp_internal_status::{AmpTrueStatus, BatteryStatus, OverwriteStatus, VoltageStatus};

use defmt::info;
use embassy_sync::{
    blocking_mutex::raw::NoopRawMutex,
    watch::{Receiver, Sender},
};
use embassy_time::{Duration, Instant, Ticker};
use firmware_common_new::can_bus::{
    messages::{
        amp_control::AmpControlMessage, amp_overwrite::{AmpOverwriteMessage, PowerOutputOverwrite}, amp_reset_output::AmpResetOutputMessage, amp_status::{AmpOutputStatus, AmpStatusMessage, PowerOutputStatus}, node_status::{NodeHealth, NodeMode, NodeStatusMessage}, CanBusMessageEnum
    },
    receiver::CanReceiver,
    sender::CanSender,
};

#[embassy_executor::task]
pub async fn can_listen_task(
    state_sender: Sender<'static, NoopRawMutex, AmpTrueStatus, 16>,
    can_receiver: &'static CanReceiver<NoopRawMutex, 4, 2>,
    mut state_reciever: Receiver<'static, NoopRawMutex, AmpTrueStatus, 16>,
) {
    let mut subscriber = can_receiver.subscriber().unwrap();
    // listen to CAN and update the watch depending on what overrides go through
    loop {
        let can_message = subscriber.next_message_pure().await.data.message;
        let mut current_state = state_reciever.get().await;

        // reset message: will turn on reset state for one second, and then turn off
        if let CanBusMessageEnum::AmpResetOutput(AmpResetOutputMessage { output }) = can_message {
            // match to corret reset
            info!("reseting output: {}", output);
            if output == 1 {
                current_state.bat1.is_resetting = true
            } else if output == 2 {
                current_state.bat2.is_resetting = true
            } else if output == 3 {
                current_state.bat3.is_resetting = true
            } 
            // else if output == 4 {
            //     current_state.bat4.is_resetting = true
            // }
        }
        // overwrite message: change the overwrite status, but don't change the enable pin (battery control task does this)
        // not changing enable pin means it can be set when the overwrite is dropped
        else if let CanBusMessageEnum::AmpOverwrite(AmpOverwriteMessage {
            out1,
            out2,
            out3,
            // out4,
        }) = can_message
        {
            // match to correct overwrite, including disable/enable/no overwrite
            info!("overwritting: {} // {} // {}", out1, out2, out3);
            
            if out1 == PowerOutputOverwrite::ForceDisabled {
                current_state.bat1.overwrite_status = OverwriteStatus::OverwriteDisabled;
            } else if out1 == PowerOutputOverwrite::ForceEnabled {
                current_state.bat1.overwrite_status = OverwriteStatus::OverwriteEnabled;
            } else if out1 == PowerOutputOverwrite::NoOverwrite {
                current_state.bat1.overwrite_status = OverwriteStatus::NotOverwritten;
            }

            if out2 == PowerOutputOverwrite::ForceDisabled {
                current_state.bat2.overwrite_status = OverwriteStatus::OverwriteDisabled;
            } else if out2 == PowerOutputOverwrite::ForceEnabled {
                current_state.bat2.overwrite_status = OverwriteStatus::OverwriteEnabled;
            } else if out2 == PowerOutputOverwrite::NoOverwrite {
                current_state.bat2.overwrite_status = OverwriteStatus::NotOverwritten;
            }

            if out3 == PowerOutputOverwrite::ForceDisabled {
                current_state.bat3.overwrite_status = OverwriteStatus::OverwriteDisabled;
            } else if out3 == PowerOutputOverwrite::ForceEnabled {
                current_state.bat3.overwrite_status = OverwriteStatus::OverwriteEnabled;
            } else if out3 == PowerOutputOverwrite::NoOverwrite {
                current_state.bat3.overwrite_status = OverwriteStatus::NotOverwritten;
            }

            // if out4 == PowerOutputOverwrite::ForceDisabled {
            //     current_state.bat4.overwrite_status = OverwriteStatus::OverwriteDisabled;
            // }
            // } else if out4 == PowerOutputOverwrite::ForceEnabled {
            //     current_state.bat4.overwrite_status = OverwriteStatus::OverwriteEnabled;
            // } else if out4 == PowerOutputOverwrite::NoOverwrite {
            //     current_state.bat4.overwrite_status = OverwriteStatus::NotOverwritten;
            // }
        } else if let CanBusMessageEnum::AmpControl(AmpControlMessage { 
            out1_enable, 
            out2_enable, 
            out3_enable, 
            // out4_enable 
        }) = can_message
        {
            if out1_enable {
                current_state.bat1.is_requested_enabled = true
            } else {
                current_state.bat1.is_requested_enabled = false
            };
            if out2_enable {
                current_state.bat2.is_requested_enabled = true
            } else {
                current_state.bat2.is_requested_enabled = false
            };
            if out3_enable {
                current_state.bat3.is_requested_enabled = true
            } else {
                current_state.bat3.is_requested_enabled = false
            };
            // if out4_enable {
            //     current_state.bat4.is_requested_enabled = true
            // } else {
            //     current_state.bat4.is_requested_enabled = false
            // };
        }

        // regardless of what message it was we want to send the current state back to the watch
        state_sender.send(current_state);
    }
}

fn amp_true_status_to_amp_output_status (bat: BatteryStatus) -> AmpOutputStatus {
    AmpOutputStatus {
        overwrote: (if bat.overwrite_status == OverwriteStatus::NotOverwritten { false } else { true }),
        status: (
            if bat.overwrite_status == OverwriteStatus::OverwriteDisabled {
                PowerOutputStatus::Disabled
            } else if bat.is_requested_enabled == false && bat.overwrite_status == OverwriteStatus::NotOverwritten {
                PowerOutputStatus::Disabled
            } else if bat.overwrite_status == OverwriteStatus::OverwriteEnabled && bat.is_power_good == false {
                PowerOutputStatus::PowerBad
            } else if bat.overwrite_status == OverwriteStatus::NotOverwritten && bat.is_power_good == false && bat.is_requested_enabled == true {
                PowerOutputStatus::PowerBad
            } else if bat.overwrite_status == OverwriteStatus::OverwriteEnabled && bat.is_power_good == true {
                PowerOutputStatus::PowerGood
            } else if bat.overwrite_status == OverwriteStatus::NotOverwritten && bat.is_power_good == true && bat.is_requested_enabled == true {
                PowerOutputStatus::PowerGood
            } else {
                unreachable!();
            }
        ),
    }
}

// recieve the state from watch and set the can message every 500ms
#[embassy_executor::task]
pub async fn amp_status_task(
    can_sender: &'static CanSender<NoopRawMutex, 4>,
    mut state_reciever: Receiver<'static, NoopRawMutex, AmpTrueStatus, 16>,
    mut status_reciever: Receiver<'static, NoopRawMutex, VoltageStatus, 16>,
) {
    let mut ticker = Ticker::every(Duration::from_millis(500));
    loop {
        // get from the watches the current state and status, and put into an amp status message
        let current_state = state_reciever.get().await;
        let current_status = status_reciever.get().await;
        can_sender.send(
            AmpStatusMessage {
                // dependent on the AMP true state, just feed in a value from that line (match statements)
                shared_battery_mv: (current_status.internal_bat_volt * 1000.0) as u16,

                out1: amp_true_status_to_amp_output_status(current_state.bat1),
                out2: amp_true_status_to_amp_output_status(current_state.bat2),
                out3: amp_true_status_to_amp_output_status(current_state.bat3),
                // out4: amp_true_status_to_amp_output_status(current_state.bat4),
            }
            .into(),
        );
        ticker.next().await;
    }
}

#[embassy_executor::task]
pub async fn node_status_task(
    can_sender: &'static CanSender<NoopRawMutex, 4>) {
        let mut ticker = Ticker::every(Duration::from_millis(500));
        loop {
            can_sender.send(NodeStatusMessage::new_no_custom_status(Instant::now().as_secs() as u32, NodeHealth::Healthy, NodeMode::Operational).into());

            ticker.next().await;
        }

    }
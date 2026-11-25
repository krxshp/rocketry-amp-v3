use crate::amp_internal_status::{AmpTrueStatus, OverwriteStatus, VoltageStatus};

use embassy_futures::select::{Either, select};
use embassy_stm32::gpio::Output;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, watch::Receiver};
use embassy_time::{Duration, Ticker, Timer};

#[derive(defmt::Format, Clone, Copy, PartialEq, Eq)]
pub enum LedState {
    FullyOn,
    FastBlink,
    SlowBlink,
    FullyOff,
}

async fn blink_led(led: &mut Output<'static>, blink_type: LedState) -> ! {
    match blink_type {
        LedState::FullyOff => {
            led.set_low();
            //info!("off");
            loop {
                Timer::after(Duration::from_millis(100)).await;
            }
        }
        LedState::SlowBlink => {
            let mut ticker = Ticker::every(Duration::from_millis(350));
            led.set_low();
            //info!("slow");
            loop {
                led.toggle();
                ticker.next().await;
            }
        }
        LedState::FastBlink => {
            let mut ticker = Ticker::every(Duration::from_millis(125));
            led.set_low();
            //info!("fast");
            loop {
                led.toggle();
                ticker.next().await;
            }
        }
        LedState::FullyOn => {
            //info!("on");
            led.set_high();
            loop {
                Timer::after(Duration::from_millis(100)).await;
            }
        }
    }
}

fn voltage_status_to_status_led_state(new_state: VoltageStatus) -> LedState {
    if new_state.internal_bat_volt < 7.0 {
        return LedState::FastBlink;
    }
    return LedState::FullyOn;
}

#[embassy_executor::task]
pub async fn status_led_task(
    mut status_led: Output<'static>,
    mut status_reciever: Receiver<'static, NoopRawMutex, VoltageStatus, 16>,
) {
    let mut current_led_state = LedState::SlowBlink;
    loop {
        let wait_for_watch = async {
            let new_status = status_reciever
                .changed_and(|s| voltage_status_to_status_led_state(s.clone()) != current_led_state)
                .await;

            voltage_status_to_status_led_state(new_status)
        };

        current_led_state = match select(
            blink_led(&mut status_led, current_led_state),
            wait_for_watch,
        )
        .await
        {
            Either::Second(second) => second,
        };
    }
}

fn battery_status_to_led_state(new_state: AmpTrueStatus, battery_num: u16) -> LedState {
    let bat = match battery_num {
        1 => new_state.bat1,
        2 => new_state.bat2,
        3 => new_state.bat3,
        // 4 => new_state.bat4,
        _ => unreachable!(),
    };

    if bat.overwrite_status == OverwriteStatus::OverwriteDisabled {
        LedState::FullyOff
    } else if bat.is_requested_enabled == false && bat.overwrite_status == OverwriteStatus::NotOverwritten {
        LedState::FullyOff
    } else if bat.overwrite_status == OverwriteStatus::OverwriteEnabled && bat.is_power_good == false {
        LedState::FastBlink
    } else if bat.overwrite_status == OverwriteStatus::NotOverwritten && bat.is_power_good == false && bat.is_requested_enabled == true {
        LedState::FastBlink
    } else if bat.overwrite_status == OverwriteStatus::OverwriteEnabled && bat.is_power_good == true {
        LedState::FullyOn
    } else if bat.overwrite_status == OverwriteStatus::NotOverwritten && bat.is_power_good == true && bat.is_requested_enabled == true {
        LedState::FullyOn
    } else {
        unreachable!();
    }
    
}


// SOLUTION: first of all, five seperate tasks here; second, create an async function that consumes an enum which matches what to type of blink to loop
// since you can await async functions you should have more luck here
#[embassy_executor::task(pool_size = 3)]
pub async fn power_led_task(
    mut bat_led: Output<'static>,
    mut state_reciever: Receiver<'static, NoopRawMutex, AmpTrueStatus, 16>,
    battery_num: u16,
) {
    let mut current_led_state = LedState::FullyOff;
    loop {
        let wait_for_watch = async {
            let new_state = state_reciever
                .changed_and(|s| {
                    battery_status_to_led_state(s.clone(), battery_num) != current_led_state
                })
                .await;

            battery_status_to_led_state(new_state, battery_num)
        };

        // note that its initially off and you're waiting for an update to be pushed to the watch in order for current_led_state to change
        current_led_state =
            match select(blink_led(&mut bat_led, current_led_state), wait_for_watch).await {
                Either::Second(second) => second,
            };
    }
}

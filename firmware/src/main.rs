#![no_std]
#![no_main]
#![feature(impl_trait_in_assoc_type)]

use crate::{
    amp_internal_status::{AmpTrueStatus, BatteryStatus, VoltageStatus},
    bootloader::{BootOption, configure_next_boot, watchdog_task},
    can::start_can_bus_tasks,
    can_io::{amp_status_task, can_listen_task, node_status_task},
    led::{power_led_task, status_led_task},
    output_monitor::{output_control_task, output_monitor_task},
    voltage_monitor::voltage_monitor_task,
};

use {defmt_rtt_pipe as _, panic_probe as _};

use cortex_m::singleton;
use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::pac::afio::vals::SwjCfg;
use embassy_stm32::time::mhz;
use embassy_stm32::{
    exti::ExtiInput,
    gpio::{Level, Output, Pull, Speed},
};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, watch::Watch};

use firmware_common_new::can_bus::{
    messages::{CanBusMessageEnum, reset::ResetMessage},
    receiver::CanReceiver,
};

mod amp_internal_status;
mod bootloader;
mod can;
mod can_io;
mod led;
mod output_monitor;
mod voltage_monitor;

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let config = {
        use embassy_stm32::rcc::*;
        let mut config = embassy_stm32::Config::default();
        let rcc = &mut config.rcc;

        rcc.hsi = false;
        rcc.hse = Some(Hse {
            freq: mhz(16),
            mode: HseMode::Oscillator,
        });

        rcc.pll = Some(Pll {
            src: PllSource::HSE,
            prediv: PllPreDiv::DIV2,
            mul: PllMul::MUL9,
        });

        rcc.sys = Sysclk::PLL1_P;
        rcc.ahb_pre = AHBPrescaler::DIV1;
        rcc.apb1_pre = APBPrescaler::DIV2;
        rcc.apb2_pre = APBPrescaler::DIV2;

        rcc.adc_pre = ADCPrescaler::DIV4;

        rcc.ls = LsConfig::off();

        config
    };
    let p = embassy_stm32::init(config);
    embassy_stm32::pac::AFIO.mapr().write(|w| {
        // disable JTAG so we can use PA15 as normal gpio
        w.set_swj_cfg(SwjCfg::JTAG_DISABLE);
    });

    info!("Hello AMP!");

    let (can_sender, can_receiver) = start_can_bus_tasks(&spawner, p.CAN, p.PA11, p.PA12).await;

    let state_watch = singleton!(:Watch::<NoopRawMutex, AmpTrueStatus, 16> = Watch::new()).unwrap();
    let status_watch =
        singleton!(:Watch::<NoopRawMutex, VoltageStatus, 16> = Watch::new()).unwrap();

    spawner.must_spawn(watchdog_task(p.IWDG));
    spawner.must_spawn(can_reset_task(can_receiver));

    let start_state = AmpTrueStatus {
        bat1: BatteryStatus::default(),
        bat2: BatteryStatus::default(),
        bat3: BatteryStatus::default(),
        // bat4: BatteryStatus::default(),
    };
    state_watch.sender().send(start_state);
    status_watch.sender().send(VoltageStatus {
        internal_bat_volt: 0.0,
    });

    spawner.must_spawn(power_led_task(
        Output::new(p.PB2, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        1,
    ));

    spawner.must_spawn(power_led_task(
        Output::new(p.PB3, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        2,
    ));

    spawner.must_spawn(power_led_task(
        Output::new(p.PB4, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        3,
    ));

    // spawner.must_spawn(power_led_task(
    //     Output::new(p.PB5, Level::Low, Speed::Low),
    //     state_watch.receiver().unwrap(),
    //     4,
    // ));

    spawner.must_spawn(status_led_task(
        Output::new(p.PA15, Level::Low, Speed::Low),
        status_watch.receiver().unwrap(),
    ));

    spawner.must_spawn(voltage_monitor_task(
        status_watch.sender(),
        status_watch.receiver().unwrap(),
        p.ADC1,
        p.PA1,
    ));

    spawner.must_spawn(output_monitor_task(
        state_watch.sender(),
        state_watch.receiver().unwrap(),
        ExtiInput::new(p.PB0, p.EXTI0, Pull::Up),
        1,
    ));

    spawner.must_spawn(output_monitor_task(
        state_watch.sender(),
        state_watch.receiver().unwrap(),
        ExtiInput::new(p.PA6, p.EXTI6, Pull::Up),
        2,
    ));

    spawner.must_spawn(output_monitor_task(
        state_watch.sender(),
        state_watch.receiver().unwrap(),
        ExtiInput::new(p.PA4, p.EXTI4, Pull::Up),
        3,
    ));

    // spawner.must_spawn(output_monitor_task(
    //     state_watch.sender(),
    //     state_watch.receiver().unwrap(),
    //     ExtiInput::new(p.PA2, p.EXTI2, Pull::Up),
    //     4,
    // ));

    spawner.must_spawn(output_control_task(
        state_watch.sender(),
        Output::new(p.PB1, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        1,
    ));

    spawner.must_spawn(output_control_task(
        state_watch.sender(),
        Output::new(p.PA7, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        2,
    ));

    spawner.must_spawn(output_control_task(
        state_watch.sender(),
        Output::new(p.PA5, Level::Low, Speed::Low),
        state_watch.receiver().unwrap(),
        3,
    ));

    // spawner.must_spawn(output_control_task(
    //     state_watch.sender(),
    //     Output::new(p.PA3, Level::Low, Speed::Low),
    //     state_watch.receiver().unwrap(),
    //     4,
    // ));

    spawner.must_spawn(can_listen_task(
        state_watch.sender(),
        can_receiver,
        state_watch.receiver().unwrap(),
    ));

    spawner.must_spawn(amp_status_task(
        can_sender,
        state_watch.receiver().unwrap(),
        status_watch.receiver().unwrap(),
    ));

    spawner.must_spawn(node_status_task(can_sender));

    let mut listener = state_watch.receiver().unwrap();
    loop {
        let true_state: AmpTrueStatus = listener.changed().await;
        info!("state changed: {}", true_state.bat1)
    }
}

#[embassy_executor::task]
async fn can_reset_task(can_receiver: &'static CanReceiver<NoopRawMutex, 4, 2>) {
    let mut subscriber = can_receiver.subscriber().unwrap();
    loop {
        let can_message = subscriber.next_message_pure().await.data.message;
        if let CanBusMessageEnum::Reset(ResetMessage { node_id, reset_all }) = can_message
            && (node_id == can_receiver.self_node_id() || reset_all)
        {
            configure_next_boot(BootOption::Application);
            cortex_m::peripheral::SCB::sys_reset();
        }
    }
}

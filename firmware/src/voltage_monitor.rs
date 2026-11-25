use crate::amp_internal_status::VoltageStatus;

use defmt::info;
use embassy_stm32::{
    adc::{self, Adc, SampleTime},
    bind_interrupts,
    peripherals::{ADC1, PA1},
    Peri,
};
use embassy_sync::{
    blocking_mutex::raw::NoopRawMutex, 
    watch::{
        Sender,
        Receiver,
    },
};
use embassy_time::{Duration, Ticker};

#[embassy_executor::task]
pub async fn voltage_monitor_task (
    status_sender: Sender<'static, NoopRawMutex, VoltageStatus, 16>,
    mut status_reciever: Receiver<'static, NoopRawMutex, VoltageStatus, 16>,
    adc1: Peri<'static, ADC1>,
    mut pa1: Peri<'static, PA1>,
){
    bind_interrupts!(struct Irqs {
        ADC1_2 => adc::InterruptHandler<ADC1>;
    });

    let mut adc = Adc::new(adc1);
    let mut vrefint_channel = adc.enable_vref();

    adc.set_sample_time(SampleTime::CYCLES239_5);

    let vrefint_sample = adc.read(&mut vrefint_channel).await as f32;
    info!("vrefint_sample: {}", vrefint_sample);
    let convert_to_volts = |sample: u16| {
        const VREFINT_V: f32 = 1.2f32;

        f32::from(sample) * VREFINT_V / vrefint_sample
    };

    let mut ticker = Ticker::every(Duration::from_hz(10));
    loop {
        let v: f32 = convert_to_volts(adc.read(&mut pa1).await) * 2.6;
        let mut current_status = status_reciever.get().await;
        current_status.internal_bat_volt = v;
        status_sender.send(current_status);
        ticker.next().await;
    }
}
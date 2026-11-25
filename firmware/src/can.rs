use core::mem;

use cortex_m::singleton;
use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::{
    bind_interrupts,
    can::{
        enums::{BusError, FrameCreateError},
        filter::Mask32,
        frame::Envelope,
        Can, CanRx, CanTx, ExtendedId, Fifo, Frame, Id, Rx0InterruptHandler, Rx1InterruptHandler,
        SceInterruptHandler, TxInterruptHandler,
    },
    peripherals::{CAN, PA11, PA12},
    Peri,
};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use firmware_common_new::can_bus::{
    id::{can_node_id_from_serial_number, create_can_bus_message_type_filter_mask},
    messages::{
        AMP_CONTROL_MESSAGE_TYPE, AMP_OVERWRITE_MESSAGE_TYPE, AMP_RESET_OUTPUT_MESSAGE_TYPE,
    },
    node_types::{AMP_NODE_TYPE},
    receiver::CanReceiver,
    sender::CanSender,
    CanBusFrame, CanBusRX, CanBusTX,
};
use stm32_device_signature::device_id;

pub async fn start_can_bus_tasks(
    spawner: &Spawner,
    can: Peri<'static, CAN>,
    pa11: Peri<'static, PA11>,
    pa12: Peri<'static, PA12>,
) -> (
    &'static CanSender<NoopRawMutex, 4>,
    &'static CanReceiver<NoopRawMutex, 4, 2>,
) {
    let can_node_id = can_node_id_from_serial_number(device_id());
    info!("CAN Device ID: {}", can_node_id);

    let can_sender =
        singleton!(: CanSender<NoopRawMutex, 4> = CanSender::new(AMP_NODE_TYPE, can_node_id, Some(&defmt_rtt_pipe::PIPE)))
            .unwrap();
    let can_receiver =
        singleton!(: CanReceiver<NoopRawMutex, 4, 2> = CanReceiver::new(can_node_id)).unwrap();

    bind_interrupts!(struct Irqs {
        USB_LP_CAN1_RX0 => Rx0InterruptHandler<CAN>;
        CAN1_RX1 => Rx1InterruptHandler<CAN>;
        CAN1_SCE => SceInterruptHandler<CAN>;
        USB_HP_CAN1_TX => TxInterruptHandler<CAN>;
    });

    let mut can = Can::new(can, pa11, pa12, Irqs);

    // Hardware-filter the bus down to the message types this node consumes
    // (plus Reset and UnixTime, which the mask helper always accepts). The
    // flight computer floods the bus with ~1k measurement frames/s; accepting
    // them costs an interrupt and a decode each, only to drop them, on the
    // node that switches the pyro channels.
    //
    // bxCAN mask mode accepts a frame iff `incoming & mask == filter_id & mask`,
    // which with filter_id = 0 is exactly the helper's `incoming & mask == 0`
    // contract. Ack still gets through, which OTA needs. Add DATA_TRANSFER
    // here if firmware-side OTA is ever implemented — today the bootloader
    // owns that, and it installs its own filter.
    let filter_mask = create_can_bus_message_type_filter_mask(&[
        AMP_CONTROL_MESSAGE_TYPE,
        AMP_OVERWRITE_MESSAGE_TYPE,
        AMP_RESET_OUTPUT_MESSAGE_TYPE,
    ]);
    can.modify_filters().enable_bank(
        0,
        Fifo::Fifo0,
        Mask32::frames_with_ext_id(
            ExtendedId::new(0).unwrap(),
            ExtendedId::new(filter_mask).unwrap(),
        ),
    );
    can.modify_config().set_bitrate(1_000_000);

    can.enable().await;

    let (tx, rx) = can.split();

    spawner.must_spawn(can_bus_tx_task(can_sender, tx));
    spawner.must_spawn(can_bus_rx_task(can_receiver, rx));

    mem::forget(can);

    (can_sender, can_receiver)
}

#[embassy_executor::task]
async fn can_bus_tx_task(can_sender: &'static CanSender<NoopRawMutex, 4>, tx: CanTx<'static>) {
    struct TxWrapper(CanTx<'static>);
    impl CanBusTX for TxWrapper {
        type Error = FrameCreateError;

        async fn send(&mut self, id: u32, data: &[u8]) -> Result<(), Self::Error> {
            let frame = Frame::new_extended(id, data)?;

            self.0.write(&frame).await;
            // FIXME: not a big problem for now, but will be a problem if we implement OTA
            // it needs to flush all the can frames before rebooting
            // tx.flush_all().await;

            Ok(())
        }
    }

    let mut tx_wrapper = TxWrapper(tx);
    can_sender.run_daemon(&mut tx_wrapper).await;
}

#[embassy_executor::task]
async fn can_bus_rx_task(
    can_receiver: &'static CanReceiver<NoopRawMutex, 4, 2>,
    rx: CanRx<'static>,
) {
    struct RxWrapper(CanRx<'static>);
    struct EnvelopeWrapper(Envelope);

    impl CanBusFrame for EnvelopeWrapper {
        fn timestamp_us(&self) -> u64 {
            self.0.ts.as_micros()
        }

        fn id(&self) -> u32 {
            match self.0.frame.id() {
                Id::Standard(standard_id) => standard_id.as_raw() as u32,
                Id::Extended(extended_id) => extended_id.as_raw() as u32,
            }
        }

        fn data(&self) -> &[u8] {
            self.0.frame.data()
        }
    }

    impl CanBusRX for RxWrapper {
        type Error = BusError;
        type Frame = EnvelopeWrapper;

        async fn receive(&mut self) -> Result<Self::Frame, Self::Error> {
            let frame = self.0.read().await.map(EnvelopeWrapper)?;
            Ok(frame)
        }
    }

    let mut rx_wrapper = RxWrapper(rx);
    can_receiver.run_daemon::<_, 8>(&mut rx_wrapper).await;
}

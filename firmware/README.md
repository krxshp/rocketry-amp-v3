# Titan Bulkhead PCB V4 Firmware (Application)

The application is flashed directly to the start of flash and boots on its own.

## Memory Layout

The memory layout is defined in `memory.x`.

- Flash: total 128KiB
  - 96KiB for application, linked at `0x08000000`
- RAM: total 20KiB
  - (20KiB - 8 bytes) for the application
  - 8 bytes reserved at the top of RAM (`BACKUP_RAM`), preserved across reset

## Notes

- Flash firmware: `cargo run`
- Check firmware size: `python size.py`

`dev` profile and `release` profile are the same, so its fine to use the run button for final production firmware.

## rocket-cli

`rocket-cli` is a tool that simplifies uploading code and monitoring logs. Install it globally to the system by first cd into `<path-to-rust-monorepo>/rocket-cli` then run `cargo install --profile rocket-cli --path . --locked`

`rocket-cli` uses ST-Link or bluetooth for uploading depending on if an ST-Link is connected.

## Troubleshooting

If you think your code should run but the stm does not start or stops in the middle of execution:

1. Switch back from `rocket-cli` to `probe-rs` in `.cargo/config.toml`
2. Do not connect to ST-Link, instead use an external power
3. Power cycle stm to reset bootloader state

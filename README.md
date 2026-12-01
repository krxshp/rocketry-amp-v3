# AMP v3

Avionics power board (AMP v3) for Osiris, McMaster Rocketry's 2025-2026 rocket.

This is a personal copy of a team snapshot from 25 November 2026. The original GitHub history was not available to copy, so these files are not dated as my work. Earlier team sheets in the project go back to 2024 (the ISO1044 block is dated 15 October 2024).

The board is one PCB with three pack domains:

- **Shared 2S** — STM32F103, three TPS25974 eFuse outputs, isolated CAN (ISO1044)
- **Void Lake (VL) 2S** — its own pack input, fuse, switch, and ground
- **Blue Raven (BR) 1S** — its own pack input, fuse, switch, and ground

An arming-switch sheet sits beside the power-distribution hierarchy. USB-PD and pack charging parts appear on the schematic (BQ25792 chargers and isolated DC-DCs) but are unfinished: they are not fully wired, and they are not on the PCB layout.

`pcb/rwar/` is a separate STM32WB BLE test board that shipped in the same snapshot.

## Firmware

Rust firmware for the AMP STM32F103 lives in `firmware/`. The application README still uses the older "Titan Bulkhead PCB V4" name. It depends on the team's [Rust_Monorepo](https://github.com/McMaster-Rocketry-Team/Rust_Monorepo) as a sibling of this repository (`../../Rust_Monorepo`). STM32Cube `.ioc` pin maps are in `cube/`.

## Opening the project

KiCad 10.x is required (the files are generator version 10.0). Open `pcb/AMP_v3.kicad_pro`.

## File map

| Path | What it is |
| --- | --- |
| `pcb/AMP_v3.kicad_pro` / `.kicad_sch` / `.kicad_pcb` | Main AMP v3 project, root sheet, and layout |
| `pcb/pd.kicad_sch`, `pcb/arming_sw.kicad_sch` | Power-distribution and arming hierarchical sheets |
| `pcb/ISO1044.kicad_sch`, `pcb/STM32L432KCUx.kicad_sch`, `pcb/untitled.kicad_sch` | Isolated CAN, MCU, and eFuse sub-sheets |
| `pcb/shared_output_1.kicad_sch` … `_3.kicad_sch` | Shared-output sheets present in the tree but not instantiated on the root |
| `pcb/production/` | Production gerber pack |
| `pcb/rwar/` | Unrelated STM32WB BLE test board |
| `firmware/` | Rust application for the AMP STM32F103 |
| `cube/` | STM32CubeMX `.ioc` files |

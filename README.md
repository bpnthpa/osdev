# osdev: an x86-64 kernel in Rust

A hobby x86-64 kernel written in Rust. It started from Philipp Oppermann's
[Writing an OS in Rust](https://os.phil-opp.com/) tutorial and moves it to the
newer [`bootloader`](https://github.com/rust-osdev/bootloader) 0.11, which boots
with UEFI or BIOS and gives the kernel a framebuffer instead of VGA text mode.

## What I added beyond the tutorial

- **Framebuffer console:** text output on the bootloader's framebuffer.
- **APIC interrupts:** Local APIC and I/O APIC set up from the ACPI MADT table,
  replacing the legacy 8259 PIC.
- **Timers:** TSC and APIC timers, calibrated against the PIT.
- **Test runner for bootloader 0.11:** a host-side runner that builds a disk
  image for each test and boots it in QEMU (UEFI with OVMF, or BIOS).
- **Tests on the new bootloader:** the tutorial's tests ported to bootloader 0.11
  as integration tests, booted in QEMU (UEFI, or BIOS) by a runner in
  `src/bin/runner.rs`.

Also included, following the tutorial: GDT and IDT, CPU exceptions, paging,
frame allocation, heap allocators and an async task executor with keyboard
input.

## Requirements

- Rust nightly (set by `rust-toolchain.toml`)
- QEMU on your `PATH`

```shell
rustup target add x86_64-unknown-none
rustup component add rust-src
```

## Run

```shell
cargo run uefi
cargo run bios
```

## Test

Run all integration tests:

```shell
cargo ktest --test '*' uefi
```

Run a single test:

```shell
cargo ktest --test basic_boot uefi
```

Replace `uefi` with `bios` to boot the tests with legacy BIOS. `ktest` is a
Cargo alias defined in `.cargo/config.toml`. Each test in `kernel/tests` is
booted in QEMU by `src/bin/runner.rs`.

## Layout

```
src/            host side: disk image builder and QEMU test runner
kernel/src/     the kernel
kernel/tests/   integration tests
templates/      file templates for new modules and tests
```

## Status

Work in progress. Some ACPI handler methods are still stubs (`todo!()`).

## Credits and license

Based on [Writing an OS in Rust](https://os.phil-opp.com/) by Philipp
Oppermann, which is dual-licensed under MIT and Apache-2.0. This project is
released under the MIT license. See [LICENSE](LICENSE).
//! The boot menu as a program of its own. Built for the firmware
//! (`--target x86_64-unknown-uefi`) this is `kirei-boot.efi`, the menu
//! itself, whose entry point is in the library's `firmware` module. Built
//! for Linux it is the installer, the same as `kirei boot`, kept so a
//! checkout can say where its own menu is: `cargo run --release -p
//! kirei-boot -- install` finds the `.efi` built beside it.

#![cfg_attr(target_os = "uefi", no_std)]
#![cfg_attr(target_os = "uefi", no_main)]

#[cfg(target_os = "uefi")]
use kirei_boot as _;

#[cfg(not(target_os = "uefi"))]
fn main() -> std::process::ExitCode {
    kirei_boot::main()
}

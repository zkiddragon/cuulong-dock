#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
#[cfg(windows)] extern crate dock_core as core_;
#[cfg(windows)] mod core { pub use core_::*; }
#[cfg(windows)] mod audio;
#[cfg(windows)] mod sys;
#[cfg(windows)] mod shell;
fn main() { #[cfg(windows)] shell::main(); }

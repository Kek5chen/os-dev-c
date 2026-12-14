#![cfg_attr(not(test), no_std)]

mod demo;
mod keyboard;
mod report;
mod screen;

pub use demo::{Action, Demo};
pub use keyboard::{KeyPress, Keyboard};
pub use report::PanicReport;
pub use screen::{Screen, ScreenError};

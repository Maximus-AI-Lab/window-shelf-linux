//! Window Shelf for Linux. The rules and the timing live here and know nothing about any desktop;
//! a thin layer per desktop (the GNOME Shell extension) reports events and carries out actions.
pub mod core;
pub mod settings;
pub mod store;

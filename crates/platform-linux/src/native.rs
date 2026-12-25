//! The calls into gtk4-layer-shell, a C library that is compiled into the
//! program from `vendor/`. This is the crate's only place for unsafe code.
//!
//! The library takes a window that GTK has not shown yet, and gives it to the
//! compositor as a surface of a layer instead of a window. For that it stands
//! between GTK and libwayland-client: the program has two functions with the
//! names of libwayland's, and the dynamic linker finds the program first.
//!
//! The functions need the thread of GTK. A `gtk::Window` exists only there,
//! and cannot leave it.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_uint};

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk::{ffi, gdk};

/// Above the windows, also above one that fills the screen.
const OVERLAY: c_int = 3;
/// The place counts from the edges of the output, and not from those of the
/// room that the panels of the desktop leave.
const WHOLE_OUTPUT: c_int = -1;

/// An edge of the output, with the numbers of the library.
#[derive(Clone, Copy)]
pub enum Edge {
    Left = 0,
    Right = 1,
    Top = 2,
    Bottom = 3,
}

/// How the surface gets the keyboard, with the numbers of the library. A new
/// one never does.
#[derive(Clone, Copy)]
pub enum Keyboard {
    /// It gets no key.
    Never = 0,
    /// At once, and nothing else has it as long as this lasts.
    Always = 1,
    /// As a window: a click elsewhere takes it away.
    AsWindow = 2,
}

/// The version of the protocol that knows [`Keyboard::AsWindow`].
const AS_WINDOW_SINCE: c_uint = 4;

unsafe extern "C" {
    fn gdk_wayland_display_query_registry(
        display: *mut gdk::ffi::GdkDisplay,
        global: *const c_char,
    ) -> c_int;
    fn gtk_layer_is_supported() -> c_int;
    fn gtk_layer_get_protocol_version() -> c_uint;
    fn gtk_layer_init_for_window(window: *mut ffi::GtkWindow);
    fn gtk_layer_set_namespace(window: *mut ffi::GtkWindow, name: *const c_char);
    fn gtk_layer_set_layer(window: *mut ffi::GtkWindow, layer: c_int);
    fn gtk_layer_set_monitor(window: *mut ffi::GtkWindow, monitor: *mut gdk::ffi::GdkMonitor);
    fn gtk_layer_set_anchor(window: *mut ffi::GtkWindow, edge: c_int, is_anchored: c_int);
    fn gtk_layer_set_margin(window: *mut ffi::GtkWindow, edge: c_int, size: c_int);
    fn gtk_layer_set_exclusive_zone(window: *mut ffi::GtkWindow, zone: c_int);
    fn gtk_layer_set_keyboard_mode(window: *mut ffi::GtkWindow, mode: c_int);
    fn gtk_layer_set_respect_close(window: *mut ffi::GtkWindow, is_told: c_int);
}

/// Whether the compositor has layers.
pub fn has_layers(display: &gdk::Display) -> bool {
    if display.type_().name() != "GdkWaylandDisplay" {
        return false;
    }
    let global = c"zwlr_layer_shell_v1".as_ptr();
    // SAFETY: the display is one of Wayland, and lives as long as the call.
    let is_known = unsafe { gdk_wayland_display_query_registry(display.to_glib_none().0, global) };
    // The library complains on standard error about a compositor without.
    // SAFETY: GTK has a display, so it is initialized, and this is its thread.
    is_known != 0 && unsafe { gtk_layer_is_supported() } != 0
}

/// A window that is a surface in the layer above all others.
#[derive(Clone)]
pub struct Layer(gtk::Window);

impl Layer {
    /// The window must not have been on the screen. [`has_layers`] has to be
    /// true, otherwise it stays an ordinary window. The rules of a compositor
    /// can use the name.
    pub fn new(window: &impl IsA<gtk::Window>, name: &CStr) -> Layer {
        let layer = Layer(window.clone().upcast());
        let window = layer.window();
        // SAFETY: the pointer is to a window that `layer` keeps alive, on the
        // thread of GTK. The library copies the name.
        unsafe {
            gtk_layer_init_for_window(window);
            gtk_layer_set_namespace(window, name.as_ptr());
            gtk_layer_set_layer(window, OVERLAY);
            gtk_layer_set_exclusive_zone(window, WHOLE_OUTPUT);
            // Otherwise nobody hears that it went with its output.
            gtk_layer_set_respect_close(window, 1);
        }
        layer
    }

    fn window(&self) -> *mut ffi::GtkWindow {
        self.0.to_glib_none().0
    }

    /// The output, or the one that the compositor chooses.
    pub fn put_on(&self, monitor: Option<&gdk::Monitor>) {
        // SAFETY: as in `new`. The library takes a reference to the monitor,
        // and lets go of it when the monitor goes.
        unsafe { gtk_layer_set_monitor(self.window(), monitor.to_glib_none().0) }
    }

    /// The distance from the edge. Without one the surface is not tied to it.
    pub fn tie(&self, edge: Edge, distance: Option<i32>) {
        let edge = edge as c_int;
        // SAFETY: as in `new`.
        unsafe {
            gtk_layer_set_anchor(self.window(), edge, distance.is_some().into());
            gtk_layer_set_margin(self.window(), edge, distance.unwrap_or_default());
        }
    }

    pub fn set_keyboard(&self, keyboard: Keyboard) {
        // SAFETY: as in `new`.
        let version = unsafe { gtk_layer_get_protocol_version() };
        if matches!(keyboard, Keyboard::AsWindow) && version < AS_WINDOW_SINCE {
            return;
        }
        // SAFETY: as in `new`.
        unsafe { gtk_layer_set_keyboard_mode(self.window(), keyboard as c_int) }
    }
}

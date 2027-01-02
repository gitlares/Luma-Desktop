import gi, sys

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib, Gdk

window = Gtk.Window(title="Graphics lab")
window.set_default_size(800, 600)
window.set_child(Gtk.Label(label="Graphics lab — Café, mañana"))
if "drag" in sys.argv:

    def pressed(gesture, count, x, y):
        device = gesture.get_current_event_device()
        when = gesture.get_current_event_time()
        if gesture.get_current_button() == 1:
            window.get_surface().begin_move(device, 1, x, y, when)
        else:
            window.get_surface().begin_resize(Gdk.SurfaceEdge.SOUTH_EAST, device, 3, x, y, when)

    gesture = Gtk.GestureClick.new()
    gesture.set_button(0)
    gesture.connect("pressed", pressed)
    window.add_controller(gesture)
window.present()
GLib.MainLoop().run()

"""Original GTK4 fixture with an exported menubar."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk

def start(app):
    win = Gtk.ApplicationWindow(application=app, title="Menu fixture")
    win.set_default_size(500, 300)
    label = Gtk.Label(label="waiting")
    win.set_child(label)
    def add(name, call=None, **kw):
        action = Gio.SimpleAction.new_stateful(name, None, GLib.Variant("b", True)) if kw.get("toggle") else Gio.SimpleAction.new(name, None)
        action.connect("activate", lambda *_: (label.set_text("ran " + name), print("RAN", name, flush=True)))
        action.set_enabled(kw.get("enabled", True))
        app.add_action(action)
    add("new"); add("save", enabled=False); add("sidebar", toggle=True); add("deep")
    bar, file, view, more = Gio.Menu(), Gio.Menu(), Gio.Menu(), Gio.Menu()
    first, second = Gio.Menu(), Gio.Menu()
    first.append("_New", "app.new"); first.append("Save", "app.save")
    more.append("Deep command", "app.deep"); second.append_submenu("More", more)
    file.append_section(None, first); file.append_section(None, second)
    view.append("Sidebar", "app.sidebar")
    bar.append_submenu("_File", file); bar.append_submenu("_View", view)
    app.set_accels_for_action("app.new", ["<Primary>n"])
    app.set_menubar(bar)
    win.set_show_menubar(True)
    win.present()

app = Gtk.Application(application_id="org.luma.MenuFixture")
app.connect("startup", lambda a: None)
app.connect("activate", start)
app.run()

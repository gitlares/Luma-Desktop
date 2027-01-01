"""A single GTK window simulating Luma-owned surfaces. No global key grab."""
from datetime import datetime
from concurrent.futures import ThreadPoolExecutor
import argparse
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gdk, GLib, Gio, Pango
from host import ROOT, GRANTS, load, run

H, V = Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL
CENTER = Gtk.Align.CENTER


def box(style="", direction=H, gap=0):
    widget = Gtk.Box(orientation=direction, spacing=gap)
    if style:
        widget.add_css_class(style)
    return widget


def label(text, style=""):
    widget = Gtk.Label(label=text)
    if style:
        widget.add_css_class(style)
    return widget


def button(text, action, hint="", icon=""):
    widget = Gtk.Button(icon_name=icon) if icon else Gtk.Button(label=text)
    widget.connect("clicked", lambda *_: action())
    if hint:
        widget.set_tooltip_text(hint)
        widget.update_property([Gtk.AccessibleProperty.LABEL], [hint])
    return widget


class Desktop:
    def __init__(self, app, safe):
        self.app = app
        self.pool = ThreadPoolExecutor(max_workers=2)
        self.active, self.pending, self.controls = {}, set(), {}
        self.full = False
        self.window = Gtk.ApplicationWindow(application=app, title="Luma Desktop")
        self.window.set_decorated(False)
        self.window.set_default_size(1100, 720)
        css = Gtk.CssProvider()
        css.load_from_path(str(ROOT / "style.css"))
        Gtk.StyleContext.add_provider_for_display(
            self.window.get_display(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        overlay = Gtk.Overlay()
        self.window.set_child(overlay)
        background = Gtk.Picture.new_for_filename(str(ROOT / "wallpaper.svg"))
        background.set_content_fit(Gtk.ContentFit.COVER)
        overlay.set_child(background)
        layout = box(direction=V)
        overlay.add_overlay(layout)
        overlay.set_measure_overlay(layout, True)
        bar = box("bar")
        layout.append(bar)
        self.frame = box("frame", V)
        self.frame.set_vexpand(True)
        workspace = box(direction=V)
        workspace.set_vexpand(True)
        workspace.append(self.frame)
        layout.append(workspace)
        head = Gtk.CenterBox()
        head.add_css_class("head")
        self.frame.append(head)
        lights = box(gap=8)
        lights.set_valign(CENTER)
        for color, icon, tip, action in [
            ("red", "×", "Close Window (⌘W)", self.close),
            ("yellow", "−", "Minimize (⌘M)", self.minimize),
            ("green", "⤢", "Full Screen (⌃⌘F)", self.zoom),
        ]:
            light = button(icon, action, tip)
            light.add_css_class("light")
            light.add_css_class(color)
            lights.append(light)
        head.set_start_widget(lights)
        head.set_center_widget(label("My First Note", "title"))
        self.tools = box()
        head.set_end_widget(self.tools)
        self.edit = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR, left_margin=44,
                                 right_margin=44, top_margin=36, bottom_margin=28,
                                 pixels_below_lines=7)
        self.buf = self.edit.get_buffer()
        self.buf.set_enable_undo(True)
        hint = ("Open View or right-click to estimate reading time. "
                "The menu bar clock runs independently.") if not safe else (
                "Safe mode. You can edit this note without loading extensions.")
        self.buf.set_text("A desktop of your own\n\n"
                          "Luma keeps this note in memory. Try editing it with keyboard shortcuts.\n\n"
                          + hint)
        title = self.buf.create_tag("title", weight=Pango.Weight.BOLD, size_points=23)
        self.buf.apply_tag(title, self.buf.get_start_iter(), self.buf.get_iter_at_offset(len("A desktop of your own")))
        self.buf.place_cursor(self.buf.get_end_iter())
        scroll = Gtk.ScrolledWindow(vexpand=True, child=self.edit)
        self.frame.append(scroll)
        self.status = label("Temporary note · Discarded on exit", "foot")
        self.status.set_xalign(0)
        self.status.set_ellipsize(Pango.EllipsizeMode.END)
        self.frame.append(self.status)
        self.buf.connect("changed", lambda *_: self.status.set_text("Temporary note · Discarded on exit"))
        self.context = Gio.Menu()
        self.edit.set_extra_menu(self.context)
        self.dock = box("dock", gap=9)
        self.dock.set_halign(CENTER)
        layout.append(self.dock)
        note = button("", self.restore, "Notes", "format-justify-left-symbolic")
        note.add_css_class("note")
        self.dock.append(note)
        self.note_icon = note
        self.plugins = self.menu(bar, "Luma")
        self.item(self.plugins, "Quit Demo", app.quit, "⌘Q")
        self.menus = box()
        bar.append(self.menus)
        self.item(self.menu(self.menus, "Notes"), "Quit Notes", app.quit, "⌘Q")
        self.item(self.menu(self.menus, "File"), "Close Window", self.close, "⌘W")
        edit = self.menu(self.menus, "Edit")
        self.edit_actions = {
            "z": ("Undo", self.undo), "x": ("Cut", lambda: self.edit.emit("cut-clipboard")),
            "c": ("Copy", lambda: self.edit.emit("copy-clipboard")),
            "v": ("Paste", lambda: self.edit.emit("paste-clipboard")),
            "a": ("Select All", lambda: self.buf.select_range(*self.buf.get_bounds())),
        }
        for key, (name, fn) in self.edit_actions.items():
            self.item(edit, name, fn, "⌘" + key.upper())
        self.view = self.menu(self.menus, "View")
        self.item(self.view, "Toggle Full Screen", self.zoom, "⌃⌘F")
        win = self.menu(self.menus, "Window")
        self.item(win, "Minimize", self.minimize, "⌘M")
        self.help = self.menu(self.menus, "Help")
        self.help.append(label("  Left Alt = ⌘ in this demo  "))
        self.help.append(label("  Quit the demo with Alt + Q  "))
        spacer = box()
        spacer.set_hexpand(True)
        bar.append(spacer)
        self.message = label("", "tag")
        bar.append(self.message)
        self.notice = label("", "tag")
        bar.append(self.notice)
        self.clock = label("")
        bar.append(self.clock)
        self.plugins.append(Gtk.Separator())
        self.plugins.append(label("Extensions", "tag"))
        if safe:
            self.notice.set_text("Safe mode")
            self.plugins.append(label("Disabled in safe mode"))
        else:
            for key in GRANTS:
                self.enable(key)
                if key in self.active:
                    self.plugins.append(label(self.active[key].name))
            self.item(self.plugins, "Simulate Clock Failure", self.crash)
            self.item(self.plugins, "Restart Extensions", self.retry)
            self.tick()
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.key)
        self.window.add_controller(keys)
        self.resize()
        self.window.present()
        self.edit.grab_focus()

    def menu(self, parent, name):
        popover = Gtk.Popover()
        content = box(direction=V)
        popover.set_child(content)
        widget = Gtk.MenuButton(popover=popover)
        widget.set_child(label(name))
        if name in ("Luma", "Notes"):
            widget.add_css_class("brand")
        parent.append(widget)
        return content

    def item(self, parent, name, action, shortcut=""):
        def clicked():
            parent.get_ancestor(Gtk.Popover).popdown()
            if self.frame.get_visible():
                self.edit.grab_focus()
            action()
        row = box(gap=24)
        title = label(name)
        title.set_hexpand(True)
        title.set_xalign(0)
        row.append(title)
        row.append(label(shortcut))
        widget = button("", clicked)
        widget.set_child(row)
        parent.append(widget)
        return widget

    def enable(self, key):
        try:
            ext = load(key)
        except (ValueError, KeyError, TypeError, OSError):
            self.notice.set_text(f"  {key} unavailable  ")
            return
        self.active[key] = ext
        widgets = self.controls[key] = []
        def activate(*_):
            self.request(key)
        if "view-menu" in ext.surfaces:
            widgets.append(self.item(self.view, ext.name, activate))
        if "toolbar" in ext.surfaces:
            tool = button(ext.name, activate, ext.name)
            self.tools.append(tool)
            widgets.append(tool)
        if "context-menu" in ext.surfaces:
            action = Gio.SimpleAction.new(key, None)
            action.connect("activate", activate)
            self.window.add_action(action)
            self.context.append(ext.name, "win." + key)

    def disable(self, key):
        ext = self.active.pop(key)
        for control in self.controls.pop(key):
            control.get_parent().remove(control)
        if "context-menu" in ext.surfaces:
            self.window.remove_action(key)
            self.context.remove_all()
        if "status" in ext.surfaces:
            self.clock.set_text("")
        self.notice.set_text(f"  {ext.name} unavailable  ")

    def retry(self):
        self.notice.set_text("")
        for key in GRANTS:
            if key not in self.active:
                self.enable(key)
        self.request("clock")

    def tick(self):
        self.request("clock")
        GLib.timeout_add_seconds(60 - datetime.now().second, self.tick)
        return False

    def crash(self):
        # 1440 is deliberately outside the plugin's valid minute range.
        self.request("clock", fault=True)

    def request(self, key, fault=False):
        if key in self.pending or key not in self.active:
            return
        ext = self.active[key]
        if ext.source == "local-minute":
            now = datetime.now()
            value = 1440 if fault else now.hour * 60 + now.minute
        else:
            value = len(self.buf.get_text(*self.buf.get_bounds(), True).split())
        self.pending.add(key)
        task = self.pool.submit(run, ext.module, value)
        task.add_done_callback(lambda future: GLib.idle_add(self.finish, key, value, future))

    def finish(self, key, value, task):
        self.pending.remove(key)
        if task.exception():
            self.disable(key)
        elif "status" in self.active[key].surfaces:
            self.clock.set_text("  " + task.result())
        elif self.frame.get_visible() and value == len(self.buf.get_text(*self.buf.get_bounds(), True).split()):
            self.status.set_text(f"{value} words  ·  Reading time: {task.result()}")
        return False

    def undo(self):
        if self.buf.get_can_undo():
            self.buf.undo()

    def resize(self):
        for side, margin in zip(("top", "bottom", "start", "end"), (65, 54, 135, 135)):
            getattr(self.frame, "set_margin_" + side)(0 if self.full else margin)
        self.dock.set_visible(not self.full)

    def zoom(self):
        self.full = not self.full
        self.resize()

    def minimize(self):
        self.full = False
        self.resize()
        self.note_icon.set_tooltip_text("Restore minimized note")
        self.frame.set_visible(False)
        self.menus.set_visible(False)
        self.dock.get_first_child().grab_focus()

    def close(self):
        self.minimize()
        self.note_icon.set_tooltip_text("Reopen note")
        self.message.set_text("Note closed · Reopen from the Dock    ")

    def restore(self):
        self.frame.set_visible(True)
        self.menus.set_visible(True)
        self.edit.grab_focus()
        self.message.set_text("")

    def key(self, controller, code, hardware, mods):
        mask = Gdk.ModifierType
        flags = mods & Gtk.accelerator_get_default_mod_mask()
        key = Gdk.keyval_name(code)
        if key == "Escape" and self.full and not flags:
            self.zoom()
            return True
        if flags == mask.ALT_MASK and key == "q":
            self.app.quit()
            return True
        if not self.frame.get_visible():
            return False
        if flags == (mask.ALT_MASK | mask.CONTROL_MASK) and key == "f":
            self.zoom()
            return True
        if flags == mask.ALT_MASK:
            actions = {"m": self.minimize, "w": self.close}
            if self.edit.has_focus():
                actions.update({k: fn for k, (_, fn) in self.edit_actions.items()})
            if key in actions:
                actions[key]()
                return True
        return False


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--safe", action="store_true")
    args = parser.parse_args()
    app = Gtk.Application(application_id="org.luma.ExtensionLab",
                          flags=Gio.ApplicationFlags.NON_UNIQUE)
    app.connect("activate", lambda app: Desktop(app, args.safe))
    app.run([])

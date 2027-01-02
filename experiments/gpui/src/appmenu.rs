//! Menus exported by other applications: DBusMenu for Qt and Chromium, and
//! GMenuModel for GTK. The compositor reports where the focused window keeps its
//! menu. Every call happens off the UI thread and nothing runs while idle.

/// Where the focused window publishes its menu, as the compositor relayed it.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Dbus {
        bus: String,
        path: String,
    },
    Gtk {
        bus: String,
        bar: String,
        app: Option<String>,
        window: Option<String>,
    },
}

impl Source {
    /// `kde BUS PATH` or `gtk BUS BAR APP WINDOW`, with `-` for a missing path.
    pub fn parse(message: &str) -> Option<Self> {
        let mut parts = message.split(' ');
        let optional = |p: &str| (p != "-").then(|| p.to_owned());
        match parts.next()? {
            "kde" => Some(Self::Dbus {
                bus: parts.next()?.into(),
                path: parts.next()?.into(),
            }),
            "gtk" => Some(Self::Gtk {
                bus: parts.next()?.into(),
                bar: parts.next()?.into(),
                app: optional(parts.next()?),
                window: optional(parts.next()?),
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub label: String,
    pub keys: String,
    pub enabled: bool,
    pub checked: bool,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Line,
    Click(Click),
    Sub { id: i32, rows: Vec<Node> },
}

#[derive(Clone, Debug)]
pub enum Click {
    #[cfg_attr(not(feature = "notifications"), allow(dead_code))]
    Dbus(i32),
    #[cfg(feature = "notifications")]
    Gtk {
        path: String,
        action: String,
        target: Option<std::sync::Arc<zbus::OwnedVariant>>,
    },
}

/// The menu of the focused window.
#[derive(Default)]
pub struct External {
    pub source: Option<Source>,
    pub menus: Vec<Node>,
    /// Replies for an earlier window are dropped.
    pub generation: u64,
}

/// A client controls these trees, so their size is bounded.
#[cfg(feature = "notifications")]
const DEPTH: usize = 6;
#[cfg(feature = "notifications")]
const NODES: usize = 1500;
#[cfg(feature = "notifications")]
const TITLES: usize = 12;

/// Drop the mnemonic marker. A doubled underscore is a literal one.
pub fn label(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().filter(|c| !c.is_control()).peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.next_if_eq(&'_').is_some() {
            out.push('_');
        }
    }
    out.chars().take(64).collect()
}

/// Show the keys that the application really listens to.
pub fn keys<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let (mut mods, mut key) = ([false; 4], String::new());
    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => mods[0] = true,
            "alt" => mods[1] = true,
            "shift" => mods[2] = true,
            "super" | "meta" => mods[3] = true,
            "" => (),
            _ if part.chars().count() == 1 => key = part.to_uppercase(),
            _ => key = part.to_owned(),
        }
    }
    let mut out: String = ['⌃', '⌥', '⇧', '⌘']
        .into_iter()
        .zip(mods)
        .filter_map(|(symbol, on)| on.then_some(symbol))
        .collect();
    out.extend(key.chars().take(12));
    out
}

/// Separators only between two visible rows.
pub fn tidy(rows: &mut Vec<Node>) {
    let mut line = true;
    rows.retain(|n| {
        let keep = !(line && matches!(n.kind, Kind::Line));
        line = matches!(n.kind, Kind::Line);
        keep
    });
    if rows.last().is_some_and(|n| matches!(n.kind, Kind::Line)) {
        rows.pop();
    }
}

#[cfg(feature = "notifications")]
pub use bus::{activate, load, start};

#[cfg(feature = "notifications")]
mod bus {
    use super::*;
    use std::{
        collections::{HashMap, HashSet},
        sync::{Arc, OnceLock},
        time::Duration,
    };
    use zbus::{
        Connection, Message, OwnedVariant, fdo,
        wire::{ObjectPath, OwnedObjectPath, Signature, Variant},
    };

    const MENU: &str = "com.canonical.dbusmenu";
    const GMENU: &str = "org.gtk.Menus";
    const GACTIONS: &str = "org.gtk.Actions";
    const REGISTRAR: &str = "/com/canonical/AppMenu/Registrar";
    static BUS: OnceLock<Connection> = OnceLock::new();

    /// Qt and Chromium only export a menu when this name exists. Wayland windows
    /// send their address to the compositor, so registration itself is not needed.
    struct Registrar;
    #[zbus::interface(name = "com.canonical.AppMenu.Registrar")]
    impl Registrar {
        fn register_window(&self, _window: u32, _path: ObjectPath<'_>) {}
        fn unregister_window(&self, _window: u32) {}
        fn get_menu_for_window(&self, _window: u32) -> fdo::Result<(String, OwnedObjectPath)> {
            Err(fdo::Error::Failed("Unknown window".into()))
        }
    }

    /// Only in Luma's private bus, so another desktop keeps its own menus.
    pub fn start() {
        if std::env::var("LUMA_PRIVATE_BUS").as_deref() != Ok("1") {
            return;
        }
        std::thread::spawn(|| {
            let built = zbus::block_on(async {
                zbus::connection::Builder::session()
                    .replace_existing_names(false)
                    .method_timeout(Duration::from_secs(2))
                    .serve_at(REGISTRAR, Registrar)
                    .name("com.canonical.AppMenu.Registrar")
                    .build()
                    .await
            });
            match built {
                Ok(bus) => drop(BUS.set(bus)),
                Err(e) => eprintln!("Luma: application menus unavailable: {e}"),
            }
        });
    }

    async fn call<B>(
        bus: &Connection,
        to: (&str, &str),
        interface: &str,
        method: &str,
        body: &B,
    ) -> zbus::Result<Message>
    where
        B: serde::Serialize + zbus::wire::DynamicType,
    {
        bus.call_method(Some(to.0), to.1, Some(interface), method, body)
            .await
    }

    /// Read the whole menu. `open` is the submenu about to be shown.
    pub async fn load(source: Source, open: Option<i32>) -> Vec<Node> {
        let Some(bus) = BUS.get() else {
            return Vec::new();
        };
        let read = match &source {
            Source::Dbus { bus: name, path } => dbus_menu(bus, (name, path), open).await,
            Source::Gtk { .. } => gtk_menu(bus, &source).await,
        };
        match read {
            Ok(mut menus) => {
                menus.retain(|n| matches!(n.kind, Kind::Sub { .. }) && !n.label.is_empty());
                menus.truncate(TITLES);
                menus
            }
            Err(e) => {
                eprintln!("Luma: could not read an application menu: {e}");
                Vec::new()
            }
        }
    }

    pub async fn activate(source: Source, click: Click) {
        let Some(bus) = BUS.get() else { return };
        let sent = match (&source, click) {
            (Source::Dbus { bus: name, path }, Click::Dbus(id)) => call(
                bus,
                (name, path),
                MENU,
                "Event",
                &(id, "clicked", Variant::from(0i32), 0u32),
            )
            .await
            .map(drop),
            (
                Source::Gtk { bus: name, .. },
                Click::Gtk {
                    path,
                    action,
                    target,
                },
            ) => {
                let parameter: Vec<&Variant> = target.iter().map(|t| &***t).collect();
                let platform: HashMap<&str, Variant> = HashMap::new();
                call(
                    bus,
                    (name, &path),
                    GACTIONS,
                    "Activate",
                    &(action.as_str(), parameter, platform),
                )
                .await
                .map(drop)
            }
            _ => Ok(()),
        };
        if let Err(e) = sent {
            eprintln!("Luma: the application did not accept a menu command: {e}");
        }
    }

    /// Variants arrive wrapped once for each `v` on the wire.
    fn plain<'a, 'v>(mut v: &'a Variant<'v>) -> &'a Variant<'v> {
        while let Variant::Variant(inner) = v {
            v = inner;
        }
        v
    }
    fn text<'a>(v: Option<&'a Variant<'_>>) -> Option<&'a str> {
        match v.map(plain) {
            Some(Variant::Str(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// One node of `(ia{sv}av)`.
    fn layout(v: &Variant<'_>, depth: usize, left: &mut usize) -> Option<Node> {
        let Variant::Structure(s) = plain(v) else {
            return None;
        };
        let [id, properties, children] = s.fields() else {
            return None;
        };
        let (Variant::I32(id), Variant::Dict(properties), Variant::Array(children)) =
            (id, properties, children)
        else {
            return None;
        };
        let properties: HashMap<&str, &Variant> = properties
            .iter()
            .filter_map(|(k, v)| Some((text(Some(k))?, plain(v))))
            .collect();
        let flag = |name| !matches!(properties.get(name), Some(Variant::Bool(false)));
        if !flag("visible") || *left == 0 {
            return None;
        }
        *left -= 1;
        let get = |name| text(properties.get(name).copied());
        let shortcut = match properties.get("shortcut") {
            Some(Variant::Array(chords)) => match chords.iter().next().map(plain) {
                Some(Variant::Array(chord)) => {
                    keys(chord.iter().filter_map(|k| text(Some(k))))
                }
                _ => String::new(),
            },
            _ => String::new(),
        };
        let sub = get("children-display") == Some("submenu") || !children.is_empty();
        let kind = if get("type") == Some("separator") {
            Kind::Line
        } else if sub {
            let mut rows: Vec<Node> = if depth < DEPTH {
                children
                    .iter()
                    .filter_map(|c| layout(c, depth + 1, left))
                    .collect()
            } else {
                Vec::new()
            };
            tidy(&mut rows);
            Kind::Sub { id: *id, rows }
        } else {
            Kind::Click(Click::Dbus(*id))
        };
        Some(Node {
            label: label(get("label").unwrap_or_default()),
            keys: shortcut,
            enabled: flag("enabled"),
            checked: matches!(properties.get("toggle-state"), Some(Variant::I32(1))),
            kind,
        })
    }

    async fn dbus_menu(
        bus: &Connection,
        to: (&str, &str),
        open: Option<i32>,
    ) -> zbus::Result<Vec<Node>> {
        // Many applications fill a submenu only when asked. Not every one answers.
        let _ = call(bus, to, MENU, "AboutToShow", &(open.unwrap_or(0))).await;
        let names: &[&str] = &[];
        let reply = call(bus, to, MENU, "GetLayout", &(0i32, -1i32, names)).await?;
        type Root = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);
        let (_, (_, _, children)): (u32, Root) = reply.body().deserialize()?;
        let mut left = NODES;
        Ok(children
            .iter()
            .filter_map(|c| layout(c, 1, &mut left))
            .collect())
    }

    type Row = HashMap<String, OwnedVariant>;
    type Groups = HashMap<(u32, u32), Vec<Row>>;
    type Actions = HashMap<String, (bool, Signature, Vec<OwnedVariant>)>;

    /// A `(uu)` link to another part of the model.
    fn link(row: &Row, name: &str) -> Option<(u32, u32)> {
        let Variant::Structure(s) = plain(row.get(name)?) else {
            return None;
        };
        match s.fields() {
            [Variant::U32(group), Variant::U32(menu)] => Some((*group, *menu)),
            _ => None,
        }
    }

    struct Model<'a> {
        groups: Groups,
        app: Actions,
        window: Actions,
        app_path: Option<&'a str>,
        window_path: Option<&'a str>,
        left: usize,
    }
    impl Model<'_> {
        fn rows(&mut self, at: (u32, u32), depth: usize) -> Vec<Node> {
            let mut out = Vec::new();
            if depth > DEPTH {
                return out;
            }
            for row in self.groups.get(&at).cloned_rows() {
                if self.left == 0 {
                    break;
                }
                self.left -= 1;
                if let Some(section) = link(&row, ":section") {
                    out.push(line());
                    out.extend(self.rows(section, depth + 1));
                    out.push(line());
                    continue;
                }
                let get = |name| text(row.get(name).map(|v| &**v));
                let name = label(get("label").unwrap_or_default());
                let accel = get("accel").map_or_else(String::new, |a| {
                    keys(a.split(['<', '>']))
                });
                if let Some(submenu) = link(&row, ":submenu") {
                    let mut rows = self.rows(submenu, depth + 1);
                    tidy(&mut rows);
                    out.push(Node {
                        label: name,
                        keys: String::new(),
                        enabled: true,
                        checked: false,
                        kind: Kind::Sub { id: 0, rows },
                    });
                    continue;
                }
                let action = get("action").unwrap_or_default();
                let target = row.get("target");
                let (path, actions, action) = match action.split_once('.') {
                    Some(("app", a)) => (self.app_path, &self.app, a),
                    Some(("win", a)) => (self.window_path, &self.window, a),
                    _ => (None, &self.app, action),
                };
                let found = path.zip(actions.get(action));
                let state = found.and_then(|(_, (_, _, state))| state.first());
                let checked = match (state.map(|s| plain(s)), target) {
                    (Some(state), Some(target)) => state == plain(target),
                    (Some(Variant::Bool(on)), None) => *on,
                    _ => false,
                };
                out.push(Node {
                    label: name,
                    keys: accel,
                    enabled: found.is_some_and(|(_, (enabled, _, _))| *enabled),
                    checked,
                    kind: match path {
                        Some(path) => Kind::Click(Click::Gtk {
                            path: path.into(),
                            action: action.into(),
                            target: target.and_then(|t| t.try_clone().ok()).map(Arc::new),
                        }),
                        None => Kind::Click(Click::Dbus(0)),
                    },
                });
            }
            out
        }
    }
    fn line() -> Node {
        Node {
            label: String::new(),
            keys: String::new(),
            enabled: false,
            checked: false,
            kind: Kind::Line,
        }
    }
    trait ClonedRows {
        fn cloned_rows(self) -> Vec<Row>;
    }
    impl ClonedRows for Option<&Vec<Row>> {
        fn cloned_rows(self) -> Vec<Row> {
            self.into_iter()
                .flatten()
                .map(|row| {
                    row.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.try_clone().ok()?)))
                        .collect()
                })
                .collect()
        }
    }

    async fn gtk_menu(bus: &Connection, source: &Source) -> zbus::Result<Vec<Node>> {
        let Source::Gtk {
            bus: name,
            bar,
            app,
            window,
        } = source
        else {
            return Ok(Vec::new());
        };
        let to = (name.as_str(), bar.as_str());
        let mut groups = Groups::new();
        let mut asked = HashSet::new();
        let mut wanted = vec![0u32];
        while !wanted.is_empty() && asked.len() < 128 {
            asked.extend(wanted.iter().copied());
            let reply = call(bus, to, GMENU, "Start", &(wanted.as_slice())).await?;
            let found: Vec<(u32, u32, Vec<Row>)> = reply.body().deserialize()?;
            let mut next = HashSet::new();
            for (group, menu, rows) in found {
                for row in &rows {
                    for name in [":section", ":submenu"] {
                        if let Some((g, _)) = link(row, name)
                            && !asked.contains(&g)
                        {
                            next.insert(g);
                        }
                    }
                }
                groups.insert((group, menu), rows);
            }
            wanted = next.into_iter().collect();
        }
        // The menu is read again when opened, so no subscription stays behind.
        let all: Vec<u32> = asked.into_iter().collect();
        let _ = call(bus, to, GMENU, "End", &(all.as_slice())).await;
        let actions = async |path: &Option<String>| -> Actions {
            let Some(path) = path else {
                return Actions::new();
            };
            let reply = call(bus, (name, path), GACTIONS, "DescribeAll", &()).await;
            reply
                .and_then(|r| r.body().deserialize())
                .unwrap_or_default()
        };
        let mut model = Model {
            groups,
            app: actions(app).await,
            window: actions(window).await,
            app_path: app.as_deref(),
            window_path: window.as_deref(),
            left: NODES,
        };
        let mut menus = model.rows((0, 0), 1);
        tidy(&mut menus);
        Ok(menus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn addresses_from_the_compositor() {
        assert_eq!(
            Source::parse("kde :1.5 /MenuBar/1"),
            Some(Source::Dbus {
                bus: ":1.5".into(),
                path: "/MenuBar/1".into()
            })
        );
        assert!(matches!(
            Source::parse("gtk :1.5 /a/menubar /a -"),
            Some(Source::Gtk { window: None, .. })
        ));
        for bad in ["none", "", "kde :1.5", "gtk :1.5 /a"] {
            assert_eq!(Source::parse(bad), None);
        }
    }
    #[::core::prelude::v1::test]
    fn labels_and_keys() {
        assert_eq!(label("_File"), "File");
        assert_eq!(label("snake__case\n"), "snake_case");
        assert_eq!(keys(["Control", "Shift", "s"].into_iter()), "⌃⇧S");
        assert_eq!(keys("<Primary>q".split(['<', '>'])), "⌃Q");
        assert_eq!(keys(["F11"].into_iter()), "F11");
    }
}

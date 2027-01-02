//! Match Wayland identities against the existing application catalog off the UI thread.
use super::*;
use std::fs;

pub struct Running {
    pub front: String,
    ids: Vec<String>,
    pins: Vec<String>,
    pub items: Vec<Item>,
    pub revision: u64,
}

pub struct Item {
    pub code: char,
    pub id: String,
    pub entry: Option<applications::Entry>,
    pub open: bool,
    pub pinned: bool,
}

impl Item {
    pub fn label(&self) -> &str {
        if self.code == 'A' {
            self.entry.as_ref().map_or(&self.id, |e| &e.name)
        } else {
            super::label(self.code)
        }
    }

    pub fn select(&self, cx: &mut App) {
        if self.fixed() {
            open_place(self.code, cx);
        } else if self.open {
            window_command(&format!("activate {}", self.id), "");
        } else if let Some(entry) = &self.entry {
            let file = entry.file.clone();
            cx.background_executor()
                .spawn(async move {
                    if !applications::launch(file) {
                        eprintln!("Luma: application launch failed");
                    }
                })
                .detach();
        }
    }
}

/// Downloads and the Trash stay at the end of the Dock and open in Files.
fn fixed_items() -> [Item; 2] {
    [('d', "org.luma.Downloads"), ('b', "org.luma.Trash")].map(|(code, id)| Item {
        code,
        id: id.into(),
        entry: None,
        open: false,
        pinned: false,
    })
}

fn open_place(code: char, cx: &mut App) {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let place = if code == 'b' {
        crate::finder::files::trash_for(&home).folder().to_owned()
    } else {
        crate::finder::files::user_folders(&home)
            .into_iter()
            .find(|p| p.file_name().is_some_and(|n| n == "Downloads"))
            .unwrap_or_else(|| home.join("Downloads"))
    };
    cx.background_executor()
        .spawn(async move {
            // Files opens a window in its running instance when there is one.
            let opened = fs::create_dir_all(&place)
                .and_then(|_| std::env::current_exe())
                .and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg("--finder")
                        .arg(&place)
                        .spawn()
                });
            match opened {
                Ok(mut child) => drop(child.wait()),
                Err(e) => eprintln!("Luma Dock: {e}"),
            }
        })
        .detach();
}

const HEADER: &str = "# Luma Dock 2";
const LAUNCHER: &str = "org.luma.Applications";
fn builtin(id: &str) -> Option<char> {
    PINS.iter().find(|p| p.1 == id).map(|p| p.0)
}
fn path() -> std::io::Result<PathBuf> {
    Ok(settings::Preferences::path()?.with_file_name("dock-pins"))
}

fn order<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut list = Vec::new();
    for id in ids {
        if list.len() >= MAX_ITEMS {
            break;
        }
        if !matches!(
            id,
            "org.luma.PDF" | "org.luma.About" | "org.luma.Alert" | "org.luma.Calculator"
        ) && valid_id(id)
            && !list.iter().any(|p| p == id)
        {
            list.push(id.to_owned());
        }
    }
    list
}
fn decode(text: &str) -> Vec<String> {
    let legacy = text.lines().next() != Some(HEADER);
    let defaults = PINS.iter().filter(move |_| legacy).map(|p| p.1);
    // Upgrade the old built-in pin without changing live Wayland identities.
    let saved = text.lines().take(MAX_ITEMS + 1).map(|id| match id {
        "org.gnome.Ptyxis" => "org.luma.Terminal",
        _ => id,
    });
    let mut pins = order(defaults.chain(saved));
    if !pins.iter().any(|id| id == LAUNCHER) {
        pins.truncate(MAX_ITEMS - 1);
        pins.insert(0, LAUNCHER.into());
    }
    pins
}
fn encode(pins: &[String]) -> String {
    format!("{HEADER}\n{}\n", pins.join("\n"))
}

impl Default for Running {
    fn default() -> Self {
        let pins = decode(
            &path()
                .ok()
                .and_then(|path| fs::read_to_string(path).ok())
                .unwrap_or_default(),
        );
        let items = pins
            .iter()
            .filter_map(|id| {
                Some(Item {
                    code: builtin(id)?,
                    id: id.clone(),
                    open: false,
                    pinned: true,
                    entry: None,
                })
            })
            .chain(fixed_items())
            .collect();
        Self {
            pins,
            items,
            ids: Vec::new(),
            front: String::new(),
            revision: 0,
        }
    }
}
impl Item {
    pub fn fixed(&self) -> bool {
        matches!(self.code, 'd' | 'b')
    }
    pub fn can_pin(&self) -> bool {
        !self.fixed() && self.code != 'L' && (self.code != 'A' || self.entry.is_some() || self.pinned)
    }
}

impl Running {
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|x| x == id)
    }
    pub fn update(
        &mut self,
        front: &str,
        mut ids: Vec<String>,
        opened: &str,
        cx: &mut Context<Desk>,
    ) -> bool {
        let changed = self.front != front;
        if changed {
            self.front = front.into()
        }
        for (code, id) in PINS {
            if opened.contains(code) {
                ids.push(id.into())
            }
        }
        if self.revision != 0 && self.ids == ids {
            return changed;
        }
        self.ids = ids;
        self.refresh(cx);
        true
    }
    fn refresh(&mut self, cx: &mut Context<Desk>) {
        self.revision += 1;
        let revision = self.revision;
        let pins = self.pins.clone();
        let ids = self.ids.clone();
        let mut visible = order(pins.iter().chain(&ids).map(String::as_str));
        visible.truncate(MAX_ITEMS - 2);
        let build = move || {
            let mut catalog = None;
            visible
                .into_iter()
                .filter_map(|id| {
                    let code = builtin(&id).unwrap_or('A');
                    let entry = if code == 'A' {
                        applications::resolve(
                            catalog.get_or_insert_with(applications::installed),
                            &id,
                        )
                        .cloned()
                    } else {
                        None
                    };
                    let open = ids.contains(&id);
                    if code == 'A' && !open && entry.is_none() {
                        return None;
                    }
                    Some(Item {
                        code,
                        open,
                        pinned: pins.contains(&id),
                        entry,
                        id,
                    })
                })
                .chain(fixed_items())
                .collect()
        };
        cx.spawn(async move |desk, cx| {
            let items = cx.background_executor().spawn(async move { build() }).await;
            let _ = desk.update(cx, |d, cx| {
                if d.running.revision == revision {
                    d.running.items = items;
                    d.running.revision += 1;
                    cx.notify()
                }
            });
        })
        .detach()
    }
    pub fn change(
        &mut self,
        id: &str,
        slot: Option<usize>,
        cx: &mut Context<Desk>,
    ) -> std::io::Result<bool> {
        let Some(item) = self.items.iter().find(|e| e.id == id) else {
            return Ok(false);
        };
        if !item.can_pin() && !(item.code == 'L' && slot.is_some()) {
            return Ok(false);
        }
        // Translate a visible destination to an anchor ID. Uninstalled, temporarily
        // inaccessible entries in the saved list must not shift the requested gap.
        let anchor = slot
            .and_then(|i| self.items.iter().filter(|e| e.id != id && e.pinned).nth(i))
            .map(|e| e.id.as_str());
        let Some(pins) = reorder(&self.pins, id, slot.is_some(), anchor) else {
            return Ok(false);
        };
        self.store(pins, cx)
    }
    /// Keep an application dropped on the Dock, even one that never ran.
    pub fn pin(&mut self, id: &str, cx: &mut Context<Desk>) -> std::io::Result<bool> {
        match reorder(&self.pins, id, true, None) {
            Some(pins) if !self.pins.iter().any(|p| p == id) => self.store(pins, cx),
            _ => Ok(false),
        }
    }
    fn store(&mut self, pins: Vec<String>, cx: &mut Context<Desk>) -> std::io::Result<bool> {
        let file = path()?;
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        if let Err(e) = fs::write(&tmp, encode(&pins)).and_then(|_| fs::rename(&tmp, &file)) {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        self.pins = pins;
        self.refresh(cx);
        cx.notify();
        Ok(true)
    }
}

fn reorder(previous: &[String], id: &str, keep: bool, before: Option<&str>) -> Option<Vec<String>> {
    if !valid_id(id) || (!keep && id == LAUNCHER) {
        return None;
    }
    let mut pins = previous.to_vec();
    pins.retain(|p| p != id);
    if keep {
        if pins.len() >= MAX_ITEMS {
            return None;
        }
        let index = before
            .and_then(|key| pins.iter().position(|p| p == key))
            .unwrap_or(pins.len());
        pins.insert(index, id.into());
    }
    (pins != previous).then_some(pins)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn terminal_upgrade_keeps_position_and_deduplicates() {
        let saved = format!("{HEADER}\nblender\norg.gnome.Ptyxis\n{LAUNCHER}\norg.luma.Terminal");
        let pins = decode(&saved);
        assert_eq!(pins, ["blender", "org.luma.Terminal", LAUNCHER]);
        assert_eq!(decode(&encode(&pins)), pins);
        assert_eq!(
            order(["org.gnome.Ptyxis"].into_iter()),
            ["org.gnome.Ptyxis"]
        );
    }

    #[::core::prelude::v1::test]
    fn legacy_migration_and_reload() {
        let mut pins = decode("blender\norg.luma.Terminal\nblender\ninvalid id\norg.luma.About");
        assert_eq!(pins.len(), PINS.len() + 1);
        assert_eq!(pins.last().unwrap(), "blender");
        for (_, id) in PINS {
            if id == LAUNCHER {
                assert!(reorder(&pins, id, false, None).is_none());
                continue;
            }
            pins = reorder(&pins, id, false, None).unwrap();
            assert_eq!(decode(&encode(&pins)), pins);
        }
        assert_eq!(pins, [LAUNCHER, "blender"]);
        assert_eq!(decode(HEADER), [LAUNCHER]);
    }
    #[::core::prelude::v1::test]
    fn dropped_running_app_survives_close_only_when_pinned() {
        let pins = decode("");
        let mut moved = reorder(&pins, "blender", true, Some(LAUNCHER)).unwrap();
        assert_eq!(moved[1], "blender");
        moved = reorder(&moved, "blender", true, None).unwrap();
        assert_eq!(moved.last().unwrap(), "blender");
        let pins = reorder(&moved, "blender", false, None).unwrap();
        assert_eq!(
            order(
                pins.iter()
                    .map(String::as_str)
                    .chain(["blender", "blender"])
            ),
            moved
        );
        assert_eq!(decode(&encode(&pins)), decode(""));
    }
}

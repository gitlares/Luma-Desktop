//! Match Wayland identities against the existing application catalog off the UI thread.
use super::*;
use std::fs;

#[derive(Default)]
pub struct Running {
    pub front: String,
    ids: Vec<String>,
    pins: Vec<String>,
    pub items: Vec<Item>,
    pub revision: u64,
    initialized: bool,
}

pub struct Item {
    pub id: String,
    pub entry: Option<applications::Entry>,
    pub open: bool,
    pub pinned: bool,
}

impl Item {
    pub fn label(&self) -> &str {
        self.entry.as_ref().map_or(&self.id, |e| &e.name)
    }

    pub fn select(&self, cx: &mut App) {
        if self.open {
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

fn order(pins: &[String], ids: &[String]) -> Vec<String> {
    let mut list = Vec::new();
    for id in pins.iter().chain(ids) {
        if list.len() == MAX_ITEMS - PINS.len() {
            break;
        }
        // Older panel builds could pin the native client before it shared slot T.
        // About and alerts have no Dock icon, as on macOS.
        if ![
            CALCULATOR_ID,
            "org.luma.Terminal",
            "org.luma.About",
            "org.luma.Alert",
        ]
        .contains(&id.as_str())
            && valid_id(id)
            && !PINS.iter().any(|p| p.1 == id)
            && !list.contains(id)
        {
            list.push(id.clone());
        }
    }
    list
}

impl Running {
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|x| x == id)
    }

    pub fn update(&mut self, front: &str, ids: Vec<String>, cx: &mut Context<Desk>) -> bool {
        let changed = self.front != front;
        self.front = front.into();
        if !self.initialized {
            self.initialized = true;
            if let Ok(path) = settings::Preferences::path()
                && let Ok(text) = fs::read_to_string(path.with_file_name("dock-pins"))
            {
                self.pins = order(
                    &[],
                    &text
                        .lines()
                        .take(MAX_ITEMS)
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                );
            }
        } else if self.ids == ids {
            return changed;
        }
        self.ids = ids;
        self.refresh(cx);
        true
    }

    fn refresh(&mut self, cx: &mut Context<Desk>) {
        self.revision += 1;
        let revision = self.revision;
        let order = order(&self.pins, &self.ids);
        if order.is_empty() {
            self.items.clear();
            return;
        }
        let ids = self.ids.clone();
        let pins = self.pins.clone();
        cx.spawn(async move |desk, cx| {
            let items = cx
                .background_executor()
                .spawn(async move {
                    let catalog = applications::installed();
                    order
                        .into_iter()
                        .filter_map(|id| {
                            let entry = applications::resolve(&catalog, &id).cloned();
                            let open = ids.contains(&id);
                            if !open && entry.is_none() {
                                return None;
                            }
                            Some(Item {
                                open,
                                pinned: pins.contains(&id),
                                entry,
                                id,
                            })
                        })
                        .collect()
                })
                .await;
            let _ = desk.update(cx, |d, cx| {
                if d.running.revision == revision {
                    d.running.items = items;
                    d.running.revision += 1;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn toggle(&mut self, id: &str, cx: &mut Context<Desk>) -> std::io::Result<()> {
        let mut pins = self.pins.clone();
        if pins.iter().any(|key| key == id) {
            pins.retain(|key| key != id);
        } else if self.items.iter().any(|e| e.id == id && e.entry.is_some()) {
            pins.push(id.into());
        } else {
            return Ok(());
        }
        let path = settings::Preferences::path()?.with_file_name("dock-pins");
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, pins.join("\n"))?;
        fs::rename(tmp, path)?;
        self.pins = pins;
        self.refresh(cx);
        cx.notify();
        Ok(())
    }
}

#[::core::prelude::v1::test]
fn pins_precede_running_windows_and_survive_close() {
    let pins = ["org.luma.Terminal".into(), "blender".into()];
    let ids = [
        "brave-browser".into(),
        "blender".into(),
        "brave-browser".into(),
        CALCULATOR_ID.into(),
        "org.luma.Notes".into(),
        "org.gnome.Ptyxis".into(),
        "org.luma.Terminal".into(),
        "org.luma.About".into(),
        "bad\nid".into(),
    ];
    assert_eq!(order(&pins, &ids), ["blender", "brave-browser"]);
    assert_eq!(order(&pins, &[]), ["blender"]);
    assert!(order(&[], &[]).is_empty());
}

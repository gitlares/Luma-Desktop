//! Only the two bundled Rust/Wasm modules are admitted. No WASI or host imports.
use serde::Deserialize;
use std::{
    error::Error,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    api: u32,
    name: String,
    input: String,
    surfaces: Vec<String>,
}

pub fn worker(id: &str, input: u32) -> Result<String, Box<dyn Error>> {
    let (manifest, wasm, source, allowed): (&str, &[u8], &str, &[&str]) = match id {
        "clock" => (
            include_str!("../../extensions/plugins/clock/plugin.toml"),
            include_bytes!("../../extensions/plugins/clock/plugin.wasm"),
            "local-minute",
            &["status"],
        ),
        "reading" => (
            include_str!("../../extensions/plugins/reading/plugin.toml"),
            include_bytes!("../../extensions/plugins/reading/plugin.wasm"),
            "word-count",
            &["view-menu", "toolbar", "context-menu"],
        ),
        _ => return Err("unknown plugin".into()),
    };
    let m: Manifest = toml::from_str(manifest)?;
    if m.id != id || m.api != 1 || m.input != source || m.name.is_empty() || m.surfaces != allowed {
        return Err("invalid manifest".into());
    }
    let engine = Engine::new(Config::default().consume_fuel(true));
    let module = Module::new(&engine, wasm)?;
    let mut store = Store::new(
        &engine,
        StoreLimitsBuilder::new()
            .memory_size(2 << 20)
            .memories(1)
            .table_elements(64)
            .tables(1)
            .build(),
    );
    store.limiter(|s| s);
    store.set_fuel(50_000)?;
    let instance = Linker::new(&engine)
        .instantiate(&mut store, &module)?
        .start(&mut store)?;
    let ptr = instance
        .get_typed_func::<u32, u32>(&store, "render")?
        .call(&mut store, input)?;
    let bytes = instance
        .get_memory(&store, "memory")
        .ok_or("memory")?
        .data(&store)
        .get(ptr as usize..)
        .ok_or("bounds")?;
    let end = bytes
        .iter()
        .take(65)
        .position(|b| *b == 0)
        .ok_or("length")?;
    let text = std::str::from_utf8(&bytes[..end])?;
    if text.is_empty() || text.chars().any(char::is_control) {
        return Err("bad output".into());
    }
    Ok(text.to_owned())
}

// Called on the background executor. Stop and reap even a stalled child.
pub fn invoke(id: &str, input: u32) -> Option<String> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .args(["--worker", id, &input.to_string()])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return String::from_utf8(child.wait_with_output().ok()?.stdout).ok();
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[test]
fn isolated_inputs() {
    assert_eq!(worker("clock", 65).unwrap(), "01:05");
    assert!(worker("clock", 1440).is_err());
    assert!(worker("other", 0).is_err());
    assert_eq!(worker("reading", 201).unwrap(), "2 min");
}

//! Facts for the About window. Read once, on demand, from files any user may read.
use std::{fs, path::Path};

const DMI: &str = "/sys/class/dmi/id";
/// Identifier, family and release, from Apple's "Identify your Mac" support pages.
const MACS: &str = include_str!("macs.tsv");

#[derive(Debug, PartialEq)]
pub struct Model {
    pub name: String,
    pub detail: String,
    pub laptop: bool,
}

fn line(path: impl AsRef<Path>) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    // Board vendors leave these placeholders in unfilled fields.
    let blank = [
        "",
        "System Product Name",
        "System manufacturer",
        "To Be Filled By O.E.M.",
        "Default string",
    ];
    (!blank.contains(&text)).then(|| text.chars().take(80).collect())
}
fn device_tree() -> Option<String> {
    line("/proc/device-tree/model")
}
pub fn is_mac() -> bool {
    line(format!("{DMI}/sys_vendor")).is_some_and(|v| v.starts_with("Apple"))
        || device_tree().is_some_and(|v| v.starts_with("Apple"))
}

fn mac(id: &str) -> Option<(String, String)> {
    MACS.lines().find_map(|row| {
        let mut f = row.split('\t');
        (f.next() == Some(id)).then(|| {
            (
                f.next().unwrap_or_default().into(),
                f.next().unwrap_or_default().into(),
            )
        })
    })
}
/// Name a Mac that is missing from the table by its family, and keep its identifier.
fn family(id: &str) -> Option<&'static str> {
    [
        ("MacBookPro", "MacBook Pro"),
        ("MacBookAir", "MacBook Air"),
        ("MacBook", "MacBook"),
        ("iMacPro", "iMac Pro"),
        ("iMac", "iMac"),
        ("Macmini", "Mac mini"),
        ("MacPro", "Mac Pro"),
        ("Xserve", "Xserve"),
    ]
    .into_iter()
    .find_map(|(prefix, name)| id.starts_with(prefix).then_some(name))
}
fn describe(tree: Option<&str>, product: Option<&str>, board: Option<&str>) -> (String, String) {
    // Apple silicon boards already carry "Apple MacBook Air (M1, 2020)".
    if let Some(name) = tree {
        let name = name.strip_prefix("Apple ").unwrap_or(name);
        return match name.split_once(" (") {
            Some((name, detail)) => (name.into(), detail.trim_end_matches(')').into()),
            None => (name.into(), String::new()),
        };
    }
    if let Some(id) = product {
        return mac(id)
            .or_else(|| family(id).map(|name| (name.into(), id.into())))
            .unwrap_or_else(|| (id.into(), String::new()));
    }
    (String::new(), board.unwrap_or_default().into())
}
impl Model {
    pub fn read() -> Self {
        let tree = device_tree();
        let product = line(format!("{DMI}/product_name"));
        let board = [
            line(format!("{DMI}/board_vendor")),
            line(format!("{DMI}/board_name")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let (name, detail) = describe(tree.as_deref(), product.as_deref(), Some(&board));
        // SMBIOS chassis types for portable computers.
        let chassis = line(format!("{DMI}/chassis_type")).and_then(|v| v.parse::<u8>().ok());
        let laptop = name.starts_with("MacBook")
            || (!is_mac() && matches!(chassis, Some(8..=10 | 14 | 30..=32)));
        Self {
            name,
            detail,
            laptop,
        }
    }
}

fn clean_cpu(name: &str) -> String {
    let name = name
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "");
    let words: Vec<_> = name
        .split_whitespace()
        .take_while(|w| *w != "@")
        .filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core"))
        .collect();
    words.join(" ")
}
/// The processor, with the clock that Apple lists for Intel Macs when the kernel reports it.
pub fn processor() -> String {
    let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    parse_cpu(&info)
}
fn parse_cpu(info: &str) -> String {
    let value = |key: &str| {
        info.lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    let Some(model) = value("model name") else {
        return std::env::consts::ARCH.into();
    };
    let clock = model
        .split_once('@')
        .and_then(|(_, v)| v.trim().strip_suffix("GHz"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map(|v| format!("{v} GHz "))
        .unwrap_or_default();
    format!("{clock}{}", clean_cpu(model))
}
/// The kernel hides memory reserved by firmware. Round up to an installable size.
fn installed(kib: u64) -> String {
    const SIZES: [u64; 20] = [
        1, 2, 3, 4, 6, 8, 12, 16, 18, 20, 24, 32, 36, 40, 48, 64, 96, 128, 192, 256,
    ];
    let gib = kib as f64 / (1 << 20) as f64;
    match SIZES.iter().find(|&&n| n as f64 >= gib) {
        Some(n) if gib >= *n as f64 * 0.84 => format!("{n} GB"),
        _ => format!("{gib:.1} GB"),
    }
}
pub fn memory() -> String {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("MemTotal:"))
                .and_then(|v| v.split_whitespace().next()?.parse().ok())
        })
        .map(installed)
        .unwrap_or_default()
}

fn pci_name(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let mut rows = ids.lines().skip_while(|l| !l.starts_with(vendor));
    rows.next()?;
    let name = rows
        .take_while(|l| l.starts_with('\t') || l.starts_with('#'))
        .find_map(|l| {
            l.strip_prefix('\t')
                .filter(|l| !l.starts_with('\t'))?
                .strip_prefix(device)
        })?
        .trim();
    // "Navi 24 [Radeon RX 6500 XT]" names the chip first and the product in brackets.
    Some(
        name.rsplit_once('[')
            .map_or(name, |(_, v)| v.trim_end_matches(']'))
            .into(),
    )
}
/// Used when the desktop renders in software, so the real adapter is still named.
pub fn graphics() -> Option<String> {
    let ids = ["/usr/share/misc/pci.ids", "/usr/share/hwdata/pci.ids"]
        .iter()
        .find_map(|p| fs::read(p).ok())?;
    let ids = String::from_utf8_lossy(&ids);
    let mut cards: Vec<_> = fs::read_dir("/sys/class/drm").ok()?.flatten().collect();
    cards.sort_by_key(|e| e.file_name());
    cards.iter().find_map(|card| {
        let dir = card.path().join("device");
        let id = |name| line(dir.join(name))?.strip_prefix("0x").map(str::to_owned);
        pci_name(&ids, &id("vendor")?, &id("device")?)
    })
}
/// Driver names end with their chip, as in "AMD Radeon RX 6500 XT (RADV NAVI24)".
pub fn adapter(name: &str) -> String {
    let name = name.split(" (").next().unwrap_or(name);
    name.replace("(R)", "").replace("(TM)", "").trim().into()
}

fn release(text: &str) -> Option<String> {
    let value = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?;
    Some(value.trim_matches(['"', '\'']).into())
}
pub fn system() -> String {
    ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|p| release(&fs::read_to_string(p).ok()?))
        .unwrap_or_else(|| std::env::consts::OS.into())
}
pub fn kernel() -> String {
    line("/proc/sys/kernel/osrelease").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_macs() {
        let name = |id| describe(None, Some(id), None);
        assert_eq!(
            name("MacBookPro12,1"),
            ("MacBook Pro".into(), "Retina, 13-inch, Early 2015".into())
        );
        assert_eq!(
            name("MacBookAir7,2"),
            ("MacBook Air".into(), "13-inch, Early 2015 or 2017".into())
        );
        // MacBookPro1,1 is absent, and must not match MacBookPro11,1 or 12,1.
        assert_eq!(
            name("MacBookPro1,1"),
            ("MacBook Pro".into(), "MacBookPro1,1".into())
        );
        assert_eq!(
            describe(Some("Apple MacBook Air (M1, 2020)"), None, None),
            ("MacBook Air".into(), "M1, 2020".into())
        );
        assert_eq!(name("ThinkPad X1").0, "ThinkPad X1");
        assert_eq!(
            describe(None, None, Some("ASUS PRIME")),
            (String::new(), "ASUS PRIME".into())
        );
        for row in MACS.lines() {
            let f: Vec<_> = row.split('\t').collect();
            assert!(f.len() == 3 && f.iter().all(|v| !v.is_empty()), "{row}");
            assert!(family(f[0]).is_some(), "{row}");
        }
    }
    #[test]
    fn reads_processor_and_memory() {
        assert_eq!(
            parse_cpu("processor\t: 0\nmodel name\t: Intel(R) Core(TM) i5-5257U CPU @ 2.70GHz\n"),
            "2.7 GHz Intel Core i5-5257U"
        );
        assert_eq!(
            parse_cpu("model name : AMD Ryzen 5 3600 6-Core Processor"),
            "AMD Ryzen 5 3600"
        );
        assert_eq!(installed(7_864_320), "8 GB");
        assert_eq!(installed(16_280_000), "16 GB");
        assert_eq!(installed(5_242_880), "5.0 GB");
    }
    #[test]
    fn names_graphics_and_system() {
        let ids = "1002  AMD\n\t743f  Navi 24 [Radeon RX 6500 XT]\n\t\t1002 743f  Board\n8086  Intel\n\t162b  Iris Graphics 6100\n";
        assert_eq!(pci_name(ids, "8086", "162b").unwrap(), "Iris Graphics 6100");
        assert_eq!(pci_name(ids, "1002", "743f").unwrap(), "Radeon RX 6500 XT");
        assert_eq!(pci_name(ids, "1002", "162b"), None);
        assert_eq!(
            adapter("AMD Radeon RX 6500 XT (RADV NAVI24)"),
            "AMD Radeon RX 6500 XT"
        );
        assert_eq!(
            adapter("Intel(R) Iris(R) Graphics 6100 (BDW GT3)"),
            "Intel Iris Graphics 6100"
        );
        assert_eq!(
            release("NAME=x\nPRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\n").unwrap(),
            "Ubuntu 26.04.1 LTS"
        );
    }
}

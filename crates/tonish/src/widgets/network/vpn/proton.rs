//! Proton's servers, from the list its app keeps in `~/.cache/Proton/VPN`,
//! fetched with the account's session, which tonish has not: the plan's
//! servers that are up, without Secure Core's and Tor's, the best of each
//! country by Proton's score, lowest first, as its app's "fastest" picks;
//! and the countries' flags, from its app's own files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::SystemTime;

use serde::Deserialize;

/// Secure Core's and Tor's servers, which route through more than one.
const ROUNDABOUT: u32 = 1 | 2;

/// Proton's app's folder, where Python found it.
static APP: OnceLock<PathBuf> = OnceLock::new();

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Server {
    /// Such as "DE#775".
    pub name: String,
    pub city: String,
    /// Its country's code, such as "DE".
    pub country: String,
    /// How busy it is, from 0 to 100.
    pub load: u8,
    pub score: f64,
    pub ip: String,
    /// Its WireGuard public key.
    pub key: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Country {
    pub code: String,
    pub name: String,
    pub best: Server,
    pub servers: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Proton {
    /// By name.
    pub countries: Vec<Country>,
    pub fastest: Option<Server>,
    /// Where each server is, by name, for the one in use.
    pub places: HashMap<String, (String, String, u8)>,
    /// The servers by the address a connection reaches them at, which
    /// tells a connection to one of them, whatever its name.
    pub entries: HashMap<String, String>,
}

impl Proton {
    pub fn country(&self, code: &str) -> Option<&Country> {
        self.countries.iter().find(|c| c.code == code)
    }

    pub fn server_at(&self, ip: &str) -> Option<&str> {
        self.entries.get(ip).map(String::as_str)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct List {
    logical_servers: Vec<Logical>,
    max_tier: Option<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Logical {
    name: String,
    tier: u8,
    features: u32,
    exit_country: String,
    city: Option<String>,
    load: Option<u8>,
    score: Option<f64>,
    status: Up,
    servers: Vec<Physical>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Physical {
    #[serde(rename = "EntryIP")]
    entry_ip: String,
    #[serde(rename = "X25519PublicKey")]
    key: Option<String>,
    status: Up,
}

/// Whether a server is up, which Proton's list writes as 1 or 0, and since
/// late 2026 as true or false for a logical server.
#[derive(Deserialize)]
#[serde(untagged)]
enum Up {
    Flag(bool),
    Number(u8),
}

impl Up {
    fn up(&self) -> bool {
        matches!(self, Up::Flag(true) | Up::Number(1))
    }
}

fn path() -> Option<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(cache.join("Proton/VPN/serverlist.json"))
}

pub(super) fn found_app(folder: PathBuf) {
    let _ = APP.set(folder);
}

/// The file of the flag of the country `code`, from Proton's app, where it
/// is here. The countries come from Proton's app, so their flags come from
/// it too, and tonish ships none. The files are named by Proton's codes in
/// lower case, its own `UK` among them, so that no table maps one to the
/// other.
pub(super) fn flag(code: &str) -> Option<String> {
    let file = format!("assets/icons/flags/{}.svg", code.to_lowercase());
    APP.get()
        .map(|app| app.join(file).to_string_lossy().into_owned())
}

pub(super) fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()?).ok()?.modified().ok()
}

pub(super) fn read() -> Option<Proton> {
    parse(&std::fs::read(path()?).ok()?)
}

/// The list Proton's app wrote, `text`.
fn parse(text: &[u8]) -> Option<Proton> {
    let list: List = serde_json::from_slice(text).ok()?;
    let tier = list.max_tier.unwrap_or(0);
    let names = country_names();
    let mut places = HashMap::new();
    let mut entries = HashMap::new();
    let mut best: HashMap<String, (Server, usize)> = HashMap::new();
    for l in list.logical_servers {
        let city = l.city.unwrap_or_default();
        let load = l.load.unwrap_or(0);
        places.insert(l.name.clone(), (city.clone(), l.exit_country.clone(), load));
        for s in &l.servers {
            entries
                .entry(s.entry_ip.clone())
                .or_insert_with(|| l.name.clone());
        }
        if !l.status.up() || l.tier > tier || l.features & ROUNDABOUT != 0 {
            continue;
        }
        let Some((ip, key)) = (l.servers.into_iter())
            .filter(|s| s.status.up())
            .find_map(|s| Some((s.entry_ip, s.key.filter(|k| !k.is_empty())?)))
        else {
            continue;
        };
        let server = Server {
            name: l.name,
            city,
            country: l.exit_country.clone(),
            load,
            score: l.score.unwrap_or(f64::MAX),
            ip,
            key,
        };
        let entry = best
            .entry(l.exit_country)
            .or_insert_with(|| (server.clone(), 0));
        entry.1 += 1;
        if server.score < entry.0.score {
            entry.0 = server;
        }
    }
    let fastest = (best.values())
        .map(|(s, _)| s)
        .min_by(|a, b| a.score.total_cmp(&b.score))
        .cloned();
    let mut countries: Vec<Country> = (best.into_iter())
        .map(|(code, (best, servers))| Country {
            name: names.get(&code).cloned().unwrap_or_else(|| code.clone()),
            code,
            best,
            servers,
        })
        .collect();
    countries.sort_by(|a, b| a.name.cmp(&b.name));
    Some(Proton {
        countries,
        fastest,
        places,
        entries,
    })
}

/// Countries' names by code, from iso-codes, by the short names people use
/// where it has them, and for the codes Proton spells its own way.
fn country_names() -> HashMap<String, String> {
    #[derive(Deserialize)]
    struct Entry {
        alpha_2: String,
        name: String,
        common_name: Option<String>,
    }
    #[derive(Deserialize)]
    struct File {
        #[serde(rename = "3166-1")]
        entries: Vec<Entry>,
    }
    let mut names: HashMap<String, String> =
        std::fs::read("/usr/share/iso-codes/json/iso_3166-1.json")
            .ok()
            .and_then(|t| serde_json::from_slice::<File>(&t).ok())
            .map(|f| {
                (f.entries.into_iter())
                    .map(|e| (e.alpha_2, e.common_name.unwrap_or(e.name)))
                    .collect()
            })
            .unwrap_or_default();
    for (code, name) in [
        ("UK", "United Kingdom"),
        ("XK", "Kosovo"),
        ("RU", "Russia"),
        ("CD", "DR Congo"),
        ("PS", "Palestine"),
        ("BN", "Brunei"),
        ("US", "United States"),
    ] {
        names.insert(code.into(), name.into());
    }
    names
}

#[cfg(test)]
pub(super) fn sample() -> Proton {
    let server = |name: &str, city: &str, country: &str, load| Server {
        name: name.into(),
        city: city.into(),
        country: country.into(),
        load,
        score: 1.0,
        ip: String::new(),
        key: String::new(),
    };
    let country = |code: &str, name: &str, best: Server, servers| Country {
        code: code.into(),
        name: name.into(),
        best,
        servers,
    };
    let de = server("DE#775", "Frankfurt", "DE", 41);
    Proton {
        countries: vec![
            country("AT", "Austria", server("AT#60", "Vienna", "AT", 22), 170),
            country(
                "CH",
                "Switzerland",
                server("CH#310", "Zurich", "CH", 35),
                410,
            ),
            country("DE", "Germany", de.clone(), 1120),
            country(
                "NL",
                "Netherlands",
                server("NL#212", "Amsterdam", "NL", 48),
                860,
            ),
        ],
        fastest: Some(de),
        places: HashMap::from([("DE#775".into(), ("Frankfurt".into(), "DE".into(), 41))]),
        entries: HashMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Proton's list as its app keeps it, cut to what is read: two servers
    /// in Germany, up as the list writes it now and as it wrote it before,
    /// one in the Netherlands that is down, and Secure Core's in
    /// Switzerland.
    const LIST: &str = r#"{
        "MaxTier": 2,
        "LogicalServers": [
            {
                "Name": "DE#775", "Tier": 2, "Features": 0, "ExitCountry": "DE",
                "City": "Frankfurt", "Load": 41, "Score": 1.4, "Status": true,
                "Servers": [{ "EntryIP": "185.1.1.1", "X25519PublicKey": "a=", "Status": 1 }]
            },
            {
                "Name": "DE#700", "Tier": 2, "Features": 0, "ExitCountry": "DE",
                "City": "Berlin", "Load": 20, "Score": 1.1, "Status": 1,
                "Servers": [{ "EntryIP": "185.1.1.2", "X25519PublicKey": "b=", "Status": 1 }]
            },
            {
                "Name": "NL#212", "Tier": 2, "Features": 0, "ExitCountry": "NL",
                "City": "Amsterdam", "Load": 48, "Score": 1.0, "Status": false,
                "Servers": [{ "EntryIP": "185.1.1.3", "X25519PublicKey": "c=", "Status": 1 }]
            },
            {
                "Name": "CH-DE#1", "Tier": 2, "Features": 1, "ExitCountry": "DE",
                "City": "Zurich", "Load": 5, "Score": 0.5, "Status": 1,
                "Servers": [{ "EntryIP": "185.1.1.4", "X25519PublicKey": "d=", "Status": 1 }]
            }
        ]
    }"#;

    #[test]
    fn a_country_s_flag_is_its_code_in_lower_case_in_proton_s_app() {
        found_app("/usr/lib/python3/site-packages/proton/vpn/app/gtk".into());
        let flags = "/usr/lib/python3/site-packages/proton/vpn/app/gtk/assets/icons/flags";
        assert_eq!(flag("UK"), Some(format!("{flags}/uk.svg")));
    }

    #[test]
    fn without_proton_s_app_there_is_no_flag() {
        assert_eq!(flag("DE"), None);
    }

    #[test]
    fn a_server_is_up_whether_the_list_writes_1_or_true() {
        let p = parse(LIST.as_bytes()).unwrap();
        let codes: Vec<&str> = p.countries.iter().map(|c| c.code.as_str()).collect();
        assert_eq!(codes, ["DE"], "the Netherlands' is down");
        let de = &p.countries[0];
        assert_eq!((de.best.name.as_str(), de.servers), ("DE#700", 2));
        assert_eq!(p.fastest.as_ref().map(|s| s.name.as_str()), Some("DE#700"));
        assert_eq!(p.server_at("185.1.1.1"), Some("DE#775"));
        assert_eq!(
            p.places.len(),
            4,
            "every server's place, for the one in use"
        );
    }
}

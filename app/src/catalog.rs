//! What can be picked (catalog.toml), and how picks become Ansible variables.
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The playbook's defaults: which list each item belongs to.
const DEFAULTS: &str = include_str!("../../group_vars/all.yml");
const LISTS: [&str; 6] = ["steps", "gaming_packages", "dnf_packages", "flatpak_apps", "uv_tools", "kde_unwanted"];
const SETTINGS: [&str; 4] = ["with_ollama", "amd_overdrive", "enable_sshd", "with_control_room"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub items: Vec<String>,
    pub about: String,
    /// What is left for the user to do, if it does nothing by itself.
    pub then: Option<String>,
    #[serde(default)]
    pub presets: Vec<String>,
    pub needs: Option<String>,
    pub parent: Option<String>,
    #[serde(default)]
    pub undo: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    /// Ticked entries are uninstalled.
    #[serde(default)]
    pub cleanup: bool,
    /// Heading for the entries that can be undone; it ticks them all.
    pub tweaks: Option<String>,
    /// Text for a group that presents one app, shown with its picture.
    pub page: Option<String>,
    pub link: Option<String>,
    /// Name and description.
    #[serde(default)]
    pub features: Vec<(String, String)>,
    #[serde(rename = "entry")]
    pub entries: Vec<Entry>,
}

impl Entry {
    /// The packages behind it, unless that only repeats the name.
    pub fn packages(&self) -> String {
        let internal = |item: &String| SETTINGS.contains(&item.as_str()) || list_items("steps").contains(&item.as_str());
        let plain = |text: &str| text.to_lowercase().replace([' ', '-'], "");
        let names: Vec<String> =
            self.items.iter().filter(|i| !internal(i)).map(|i| i.replace("{{ nodejs_major }}", setting("nodejs_major"))).collect();
        if names.len() == 1 && plain(&names[0]) == plain(&self.name) { String::new() } else { names.join(", ") }
    }
}

/// An entry's place: group, then entry.
pub type Id = (usize, usize);

pub struct Catalog {
    pub groups: Vec<Group>,
}

impl Catalog {
    pub fn load() -> Self {
        #[derive(Deserialize)]
        struct File {
            group: Vec<Group>,
        }
        let file: File = toml::from_str(include_str!("../catalog.toml")).expect("catalog.toml is tested");
        Self { groups: file.group }
    }

    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.groups.iter().enumerate().flat_map(|(g, group)| (0..group.entries.len()).map(move |e| (g, e)))
    }

    pub fn entry(&self, (g, e): Id) -> &Entry {
        &self.groups[g].entries[e]
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        let parent = self.entry(id).parent.as_ref()?;
        self.groups[id.0].entries.iter().position(|e| &e.name == parent).map(|e| (id.0, e))
    }

    /// The variables for the playbook: every list cut down to the wanted items.
    pub fn picks(&self, wanted: &BTreeSet<Id>, undo: &[Id]) -> Value {
        let items: BTreeSet<&str> = wanted.iter().flat_map(|id| &self.entry(*id).items).map(String::as_str).collect();
        let mut picks = Map::new();
        for list in LISTS {
            picks.insert(list.into(), list_items(list).into_iter().filter(|i| items.contains(i)).collect());
        }
        for setting in SETTINGS {
            picks.insert(setting.into(), json!(items.contains(setting)));
        }
        picks.insert("undo_steps".into(), undo.iter().flat_map(|id| &self.entry(*id).items).cloned().collect());
        Value::Object(picks)
    }

    /// The entries a saved picks file selects.
    pub fn picked_in(&self, picks: &Value) -> BTreeSet<Id> {
        let has = |item: &String| {
            picks[item.as_str()] == json!(true) || LISTS.iter().any(|l| picks[*l].as_array().is_some_and(|a| a.iter().any(|v| v == item)))
        };
        self.ids().filter(|id| self.entry(*id).items.iter().all(has)).collect()
    }
}

/// The items of a list in all.yml. Its format is `  - item  # comment`.
fn list_items(list: &str) -> Vec<&'static str> {
    let mut lines = DEFAULTS.lines().skip_while(|l| l.strip_suffix(':') != Some(list));
    lines.next();
    lines
        .take_while(|l| l.starts_with(' '))
        .filter_map(|l| l.strip_prefix("  - "))
        .map(|l| l.split(" #").next().unwrap_or(l).trim().trim_matches('"'))
        .collect()
}

/// A plain `name: value` setting in all.yml.
pub fn setting(name: &str) -> &'static str {
    DEFAULTS.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':')).map_or("", |v| v.split(" #").next().unwrap_or(v).trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_the_playbook() {
        let catalog = Catalog::load();
        let mut shown: Vec<&str> = catalog.ids().flat_map(|id| &catalog.entry(id).items).map(String::as_str).collect();
        let mut listed: Vec<&str> = LISTS.iter().flat_map(|l| list_items(l)).chain(SETTINGS).collect();
        shown.sort();
        listed.sort();
        assert!(LISTS.iter().all(|l| !list_items(l).is_empty()));
        assert!(SETTINGS.iter().all(|s| setting(s) == "false"));
        assert_eq!(shown, listed, "catalog.toml and group_vars/all.yml differ");
    }

    #[test]
    fn catalog_uses_known_words() {
        let catalog = Catalog::load();
        for id in catalog.ids() {
            let entry = catalog.entry(id);
            assert!(
                entry.presets.iter().all(|p| ["basics", "gaming", "developer", "creator", "never"].contains(&p.as_str())),
                "{}",
                entry.name
            );
            assert!(entry.needs.iter().all(|n| ["nvidia", "amd", "logitech", "asus", "kde"].contains(&n.as_str())), "{}", entry.name);
            assert_eq!(entry.parent.is_some(), catalog.parent(id).is_some(), "{}", entry.name);
            assert!(!catalog.groups[id.0].cleanup || entry.presets == ["never"], "{} would be removed by a preset", entry.name);
        }
    }

    #[test]
    fn picks_survive_a_round_trip() {
        let catalog = Catalog::load();
        let wanted: BTreeSet<Id> = catalog.ids().filter(|id| (id.0 + id.1) % 3 == 0).collect();
        let picks = catalog.picks(&wanted, &[]);
        assert_eq!(catalog.picked_in(&picks), wanted);
        let none = catalog.picks(&BTreeSet::new(), &[]);
        assert!(LISTS.iter().all(|l| none[*l] == json!([])));
    }
}

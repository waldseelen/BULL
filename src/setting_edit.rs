use super::*;
use crate::{fields::pref, native::title, settings::Settings};
use toml::Value;

impl Settings {
    pub fn edit(&self, c: &Config, op: usize) -> Result<Config, String> {
        let f = self.field.as_ref().ok_or("Select a setting")?;
        let mut n = c.clone();
        let d = Config::default();
        let a: Vec<_> = self
            .edits
            .iter()
            .take(f.values.len())
            .map(|w| title(*w).trim().to_owned())
            .collect();
        if matches!(op, 73 | 74) {
            let id = f.key.strip_prefix("Engine:").ok_or("Select an engine")?;
            if self.dirty {
                n = self.edit(c, 60)?;
            }
            let mut ids: Vec<_> = n.dock().into_iter().map(|e| e.id).collect();
            let index = ids
                .iter()
                .position(|x| x == id)
                .ok_or("Save the new engine ID first")?;
            let to = if op == 73 {
                index.checked_sub(1)
            } else {
                Some(index + 1)
            };
            let other = to
                .filter(|i| *i < ids.len())
                .ok_or("Already at the edge of the dock")?;
            ids.swap(index, other);
            n.web.order = ids;
        } else if op == 72 {
            let mut v = Value::try_from(c).unwrap();
            let default = Value::try_from(&d).unwrap();
            for (page, key, _, _) in PREFS {
                if *page == f.group
                    && !matches!(*key, "sources.files.roots" | "pins" | "private")
                    && let (Some(slot), Some(def)) =
                        (pref(&mut v, key), crate::fields::pref_get(&default, key))
                {
                    *slot = def.clone();
                }
            }
            n = v.try_into().map_err(|e: toml::de::Error| e.to_string())?;
            if f.group == "Shortcuts" {
                for (k, v) in d.web.keywords {
                    n.web.keywords.entry(k).or_insert(v);
                }
            }
            if f.group == "Keybindings" {
                n.bindings.clear();
            }
        } else if let Some((kind, id)) = f.key.split_once(':') {
            match kind {
                "key" => {
                    n.bindings.remove(id);
                    if op == 60 {
                        n.bindings.insert(id.into(), a[0].clone());
                    }
                }
                "Engine" => {
                    n.web.engines.retain(|x| x.id != id);
                    if !engines().iter().any(|e| e.id == id) {
                        if op == 60 && !id.is_empty() {
                            for entry in &mut n.web.order {
                                if entry == id {
                                    *entry = a[0].clone();
                                }
                            }
                        } else {
                            n.web.order.retain(|x| x != id);
                        }
                    }
                    if op == 60 {
                        if id != a[0] && n.dock().iter().any(|e| e.id == a[0]) {
                            return Err("Engine ID already exists".into());
                        }
                        n.web.engines.push(Engine {
                            id: a[0].clone(),
                            label: a[1].clone(),
                            home: a[2].clone(),
                            search: a[3].clone(),
                            icon: a[4].clone(),
                        });
                    }
                }
                _ => {
                    let map = if kind == "Alias" {
                        &mut n.aliases
                    } else {
                        &mut n.web.keywords
                    };
                    map.remove(id);
                    if op == 60 {
                        if map.contains_key(&a[0]) {
                            return Err("Shortcut already exists".into());
                        }
                        map.insert(a[0].clone(), a[1].clone());
                    }
                    if op == 61
                        && kind == "Keyword"
                        && let Some(v) = d.web.keywords.get(id)
                    {
                        map.insert(id.into(), v.clone());
                    }
                }
            }
        } else {
            let mut v = Value::try_from(c).unwrap();
            let slot = pref(&mut v, &f.key).ok_or("Missing setting")?;
            *slot = if op == 61 {
                crate::fields::pref_get(&Value::try_from(&d).unwrap(), &f.key)
                    .unwrap()
                    .clone()
            } else {
                match slot {
                    Value::Array(_) => Value::Array(
                        a[0].split(';')
                            .map(str::trim)
                            .filter(|x| !x.is_empty())
                            .map(|x| Value::String(x.into()))
                            .collect(),
                    ),
                    Value::Boolean(_) => Value::Boolean(parse_bool(&a[0])?),
                    Value::Integer(_) => {
                        Value::Integer(a[0].parse().map_err(|_| "Use a whole number")?)
                    }
                    Value::Float(_) => Value::Float(
                        a[0].replace(',', ".")
                            .parse()
                            .map_err(|_| "Use a decimal number")?,
                    ),
                    _ => Value::String(a[0].clone()),
                }
            };
            n = v.try_into().map_err(|e: toml::de::Error| e.to_string())?;
        }
        n.validate()?;
        Ok(n)
    }

    pub fn toggle_bool(&self, c: &Config, key: &str) -> Result<Config, String> {
        let mut v = Value::try_from(c).unwrap();
        let slot = pref(&mut v, key).ok_or("Missing setting")?;
        let Value::Boolean(cur) = slot else {
            return Err("Setting is not a switch".into());
        };
        *cur = !*cur;
        let n: Config = v.try_into().map_err(|e: toml::de::Error| e.to_string())?;
        n.validate()?;
        Ok(n)
    }
}

fn parse_bool(s: &str) -> Result<bool, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "1" | "yes" => Ok(true),
        "false" | "off" | "0" | "no" => Ok(false),
        _ => Err("Use On or Off".into()),
    }
}

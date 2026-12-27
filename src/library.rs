//! Every class the program knows, with its numbers: those built in, and those in a folder of your own.
use crate::class::Class;
use crate::classes;
use crate::config::{in_file, read_text, GameData, Target};
use crate::party::{Classes, Party};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The class of files that do not name one: they are from when there was only this.
pub const DEFAULT: &str = "sorcerer";
const FILES: [&str; 3] = ["class.toml", "skills.toml", "timing.toml"];
const WHOLE: [&str; 3] = ["game.toml", "targets.toml", "party.toml"];

#[derive(Default)]
pub struct Library {
    /// Laid out as data/: game.toml, and <class>/skills.toml and timing.toml. Whatever is not there is taken from the program.
    /// With a class.toml it can be a class the program does not know.
    folder: Option<PathBuf>,
    read: Mutex<BTreeMap<String, Arc<GameData>>>,
}
impl Library {
    /// data/ as it was when the program was built.
    pub fn built_in() -> Library {
        Library::default()
    }
    pub fn with(folder: &Path) -> Result<Library, String> {
        let l = Library { folder: Some(folder.into()), ..Default::default() };
        if folder.join("sorcerer.toml").exists() {
            return Err(format!("{}: an old folder. sorcerer.toml is now sorcerer/skills.toml, without its [global], which is game.toml; timing.toml is sorcerer/timing.toml", folder.display()));
        }
        if !WHOLE.iter().any(|f| folder.join(f).exists()) && !l.names().iter().any(|x| FILES.iter().any(|f| folder.join(x).join(f).exists())) {
            return Err(format!("{}: no numbers in there; there should be a game.toml, targets.toml or party.toml, or files such as {DEFAULT}/skills.toml", folder.display()));
        }
        Ok(l)
    }
    /// Every class there is.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = classes::ALL.iter().map(|x| x.name.into()).collect();
        let own = self.folder.iter().filter_map(|x| std::fs::read_dir(x).ok()).flatten().flatten().filter(|x| x.path().join("class.toml").exists());
        let mut own: Vec<String> = own.map(|x| x.file_name().to_string_lossy().into_owned()).filter(|x| !names.contains(x)).collect();
        own.sort();
        names.append(&mut own);
        names
    }
    /// An enemy from targets.toml, that of the folder if it has one.
    pub fn target(&self, name: &str) -> Result<Target, String> {
        let own = self.folder.as_ref().map(|x| x.join("targets.toml")).filter(|x| x.exists());
        let text = own.as_ref().map_or(Ok(classes::TARGETS.to_string()), |p| read_text(p))?;
        let mut all: BTreeMap<String, Target> = toml::from_str(&text).map_err(|e| format!("targets.toml:\n{e}"))?;
        all.remove(name).ok_or_else(|| format!("unknown target {name}; use one of {}", all.into_keys().collect::<Vec<_>>().join(", ")))
    }
    /// The rest of the party, from party.toml, that of the folder if it has one.
    pub fn party(&self, members: &str) -> Result<Party, String> {
        let own = self.folder.as_ref().map(|x| x.join("party.toml")).filter(|x| x.exists());
        let text = own.as_ref().map_or(Ok(classes::PARTY.to_string()), |p| read_text(p))?;
        Classes::parse(&text)?.party(members)
    }
    pub fn class(&self, name: &str) -> Result<&'static Class, String> {
        Ok(self.data(name)?.class)
    }
    /// A class with its numbers. Every file is read once.
    pub fn data(&self, name: &str) -> Result<Arc<GameData>, String> {
        let mut read = self.read.lock().unwrap();
        if let Some(x) = read.get(name) {
            return Ok(x.clone());
        }
        if !self.names().iter().any(|x| x == name) {
            return Err(format!("unknown class {name}; use one of {}", self.names().join(", ")));
        }
        let built_in = classes::ALL.iter().find(|x| x.name == name);
        let own = |file: &str| self.folder.as_ref().map(|x| x.join(file)).filter(|x| x.exists());
        // The text of a file, and where it is from if not from the program.
        let find = |file: String, inside: Option<&'static str>| match (own(&file), inside) {
            (Some(p), _) => read_text(&p).map(|t| (t, true)),
            (None, Some(t)) => Ok((t.to_string(), false)),
            (None, None) => Err(format!("the class {name} has no {file} in that folder")),
        };
        let class = match own(&format!("{name}/class.toml")) {
            Some(p) => {
                let mut c = Class::parse(&read_text(&p)?).map_err(|e| in_file(&p, &e))?;
                if c.name != name {
                    return Err(format!("{}: its name is {}, but its folder is {name}", p.display(), c.name));
                }
                // What needs code stays with the program.
                c.derive = built_in.and_then(|x| (x.class)().derive);
                // It lives as long as the program: there are only a few, and everything points to them.
                &*Box::leak(Box::new(c))
            }
            None => (built_in.unwrap().class)(),
        };
        let (game, a) = find("game.toml".into(), Some(classes::GAME))?;
        let (skills, b) = find(format!("{name}/skills.toml"), built_in.map(|x| x.skills))?;
        let (timing, c) = find(format!("{name}/timing.toml"), built_in.map(|x| x.timing))?;
        let mut data = GameData::parse(class, &game, &skills, &timing).map_err(|e| self.folder.as_ref().map_or(e.clone(), |p| in_file(&p.join(name), &e)))?;
        if let Some(p) = &self.folder {
            let absent: Vec<_> = [("game.toml", a), ("skills.toml", b), ("timing.toml", c)].into_iter().filter(|x| !x.1).map(|x| x.0).collect();
            if !absent.is_empty() {
                data.notes.push(format!("{} has no {} for the {}, so the program's own numbers are used", p.display(), absent.join(" and no "), class.label));
            }
        }
        let data = Arc::new(data);
        read.insert(name.into(), data.clone());
        Ok(data)
    }
}

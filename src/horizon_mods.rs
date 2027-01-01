//! Horizon's mod library: what a finished Horizon build can load, checked the way its docs ask (docs/api/content.md).
use crate::{
    modrinth::{Item, Kind, Place, Version},
    net,
};
use serde::Deserialize;
use std::{borrow::Cow, fs};

const INDEX: &str = "https://horizon-rust.github.io/horizon-mods/index.json";

/// The library as it arrives: 7 MB, of which a sliver is kept. Its words stay in the download until then,
/// or thousands of freed scraps would hold on to memory for good.
#[derive(Deserialize)]
struct Index<'a> {
    #[serde(borrow)]
    projects: Vec<RawProject<'a>>,
    #[serde(default)]
    revoked: Vec<Revoked>,
}
#[derive(Deserialize)]
struct RawProject<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    #[serde(borrow)]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    name: Cow<'a, str>,
    #[serde(borrow, default)]
    summary: Cow<'a, str>,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(borrow, default)]
    icon: Option<Cow<'a, str>>,
    #[serde(default)]
    downloads: u64,
    #[serde(borrow, default)]
    versions: Vec<RawVersion<'a>>,
}
#[derive(Deserialize)]
struct RawVersion<'a> {
    #[serde(borrow)]
    version: Cow<'a, str>,
    #[serde(borrow, default)]
    published: Cow<'a, str>,
    #[serde(borrow, default)]
    api: Cow<'a, str>,
    #[serde(default)]
    dependencies: Vec<Need>,
    #[serde(borrow)]
    file: RawFile<'a>,
}
#[derive(Deserialize)]
struct RawFile<'a> {
    #[serde(borrow)]
    name: Cow<'a, str>,
    #[serde(borrow)]
    url: Cow<'a, str>,
    #[serde(default)]
    size: u64,
    #[serde(borrow, default)]
    sha256: Cow<'a, str>,
}
/// One file by its checksum, or every version of a project when there is none.
#[derive(Debug, Deserialize)]
struct Revoked {
    #[serde(default)]
    id: String,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    reason: String,
}
impl Revoked {
    fn means(&self, id: &str, sha256: &str) -> bool {
        if self.sha256.is_empty() { self.id == id } else { self.sha256.eq_ignore_ascii_case(sha256) }
    }
}
/// What this Horizon can use, and what the library has taken back.
pub struct Library {
    projects: Vec<HorizonProject>,
    revoked: Vec<Revoked>,
}
impl std::ops::Deref for Library {
    type Target = [HorizonProject];
    fn deref(&self) -> &[HorizonProject] {
        &self.projects
    }
}
#[derive(Debug)]
pub struct HorizonProject {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub summary: String,
    pub authors: Vec<String>,
    pub icon: Option<String>,
    pub downloads: u64,
    /// Only the newest one that works; see `usable`.
    pub versions: [HorizonVersion; 1],
}
#[derive(Debug)]
pub struct HorizonVersion {
    pub version: String,
    pub published: String,
    dependencies: Vec<Need>,
    file: HorizonFile,
}
#[derive(Debug, Deserialize)]
struct Need {
    id: String,
}
#[derive(Debug)]
struct HorizonFile {
    url: String,
    size: u64,
    sha256: String,
}

/// Native mods need Horizon itself built again, so they are not offered. Nor are data packs and modpacks.
fn kind_of(kind: &str) -> Option<Kind> {
    match kind {
        "mod" => Some(Kind::Mod),
        "resourcepack" => Some(Kind::ResourcePack),
        "shader" | "shaderpack" => Some(Kind::Shader),
        _ => None,
    }
}
fn place_of(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "mod" => ("horizon-mods", ".hmod"),
        "resourcepack" => ("resourcepacks", ".zip"),
        "shader" => ("shaderpacks", ".hshader"),
        _ => ("shaderpacks", ".zip"),
    }
}
impl HorizonProject {
    pub fn kind(&self) -> Option<Kind> {
        kind_of(&self.kind)
    }
    /// Where it goes in the game folder. The same for every version, so an update takes the old one's place.
    pub fn path(&self) -> String {
        let (folder, ending) = place_of(&self.kind);
        format!("{folder}/{}{ending}", self.id)
    }
}

/// The library, with only what this instance's Horizon can load.
pub fn fetch_index(place: &Place) -> Result<Library, String> {
    let data = net::bytes(INDEX, 24 << 20)?;
    let i: Option<overgrove_core::Instance> = fs::read(place.list.with_file_name("instance.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let apis = overgrove_core::horizon_apis(place.root(), i.as_ref());
    serde_json::from_slice(&data).map(|i| usable(i, &apis)).map_err(|_| "Horizon's library sent an answer Overgrove doesn't understand.".into())
}

fn usable(index: Index, [mods, shaders]: &[Vec<String>; 2]) -> Library {
    let Index { projects, revoked } = index;
    let keep = |p: RawProject| {
        if !plain(&p.id) || kind_of(&p.kind).is_none() {
            return None;
        }
        let api = match &*p.kind { "mod" => Some(mods), "shader" => Some(shaders), _ => None };
        let v = p.versions.into_iter().find(|v| {
            let f = &v.file;
            api.is_none_or(|a| a.iter().any(|a| *a == v.api))
                && f.name.ends_with(place_of(&p.kind).1)
                && f.url.starts_with("https://github.com/")
                && f.url.contains("/releases/download/")
                && (1..=64 << 20).contains(&f.size)
                && f.sha256.len() == 64
                && !revoked.iter().any(|r| r.means(&p.id, &f.sha256))
        })?;
        let file = HorizonFile { url: v.file.url.into(), size: v.file.size, sha256: v.file.sha256.into() };
        let versions = [HorizonVersion { version: v.version.into(), published: v.published.into(), dependencies: v.dependencies, file }];
        Some(HorizonProject { id: p.id.into(), kind: p.kind.into(), name: p.name.into(), summary: p.summary.into(), authors: p.authors, icon: p.icon.map(Into::into), downloads: p.downloads, versions })
    };
    Library { projects: projects.into_iter().filter_map(keep).collect(), revoked }
}

/// Older versions of Overgrove put mods in `mods`, where Horizon never looks. Moves them where they work.
pub fn settle(place: &Place) -> Result<(), String> {
    for f in fs::read_dir(place.game.join("mods")).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".hmod") else { continue };
        // Named after the mod and its version, such as fps_overlay-3.0.4.
        let (id, version) = stem.rsplit_once('-').filter(|(_, v)| v.starts_with(|c: char| c.is_ascii_digit())).unwrap_or((stem, ""));
        let file = format!("horizon-mods/{id}.hmod");
        let to = place.game.join(&file);
        if !plain(id) || to.exists() {
            continue;
        }
        let e = |e: std::io::Error| format!("Couldn't move {name} to Horizon's folder: {e}");
        fs::create_dir_all(place.game.join("horizon-mods")).map_err(e)?;
        fs::rename(f.path(), &to).map_err(e)?;
        place.change(|list| {
            list.retain(|x| x.file != file && x.file != format!("mods/{name}"));
            list.push(Item { kind: Kind::Mod, project: id.into(), version: version.into(), title: id.replace('_', " "), file, url: String::new(), sha1: String::new(), sha512: String::new(), size: 0, number: version.into(), icon: None, off: false, fits: false, newer: None, withdrawn: String::new() });
        })?;
        switch(place, id, true)?;
    }
    Ok(())
}
fn plain(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}
/// Switches off what the library has taken back, such as a mod with a security hole.
fn withdraw(place: &Place, items: &mut [Item], revoked: &[Revoked]) -> Result<(), String> {
    for i in items.iter_mut() {
        let Some(id) = i.file.strip_prefix("horizon-mods/").and_then(|f| f.strip_suffix(".hmod")).map(String::from) else { continue };
        if !revoked.iter().any(|r| r.id == id || !r.sha256.is_empty()) {
            continue;
        }
        let sum = fs::read(place.path(i)).ok().and_then(|d| overgrove_core::sha256(&d)).unwrap_or_default();
        if let Some(r) = revoked.iter().find(|r| r.means(&id, &sum)) {
            i.withdrawn = if r.reason.is_empty() { "Horizon's library took it back.".into() } else { r.reason.clone() };
            if !i.off {
                switch(place, &id, false)?;
                i.off = true;
            }
        }
    }
    Ok(())
}

/// Marks what has a newer version.
pub fn check_updates(place: &Place) -> Result<Vec<Item>, String> {
    let mut items = place.items();
    if items.is_empty() {
        return Ok(items);
    }
    let index = fetch_index(place)?;
    withdraw(place, &mut items, &index.revoked)?;
    for i in items.iter_mut().filter(|i| !i.version.is_empty()) {
        let Some(v) = index.iter().find(|p| p.id == i.project).map(|p| &p.versions[0]) else { continue };
        if v.version != i.version {
            i.newer = Some(Box::new(Version { id: v.version.clone(), project_id: i.project.clone(), version_number: v.version.clone(), version_type: "release".into(), date_published: v.published.clone(), game_versions: vec![], loaders: vec![], files: vec![], dependencies: vec![], changelog: None }));
        }
    }
    Ok(items)
}

/// The project and what it needs, in the order to install them.
fn plan<'a>(index: &'a [HorizonProject], id: &str, have: &[Item]) -> Result<Vec<&'a HorizonProject>, String> {
    let find = |id: &str| index.iter().find(|p| p.id == id);
    let mut out = vec![find(id).ok_or("Horizon's library doesn't have that any more.")?];
    let mut n = 0;
    while n < out.len() {
        // shortcut: takes the newest version of a needed mod, read the version ranges once one asks for an older one.
        for need in &out[n].versions[0].dependencies {
            let p = find(&need.id).ok_or_else(|| format!("{} needs {}, which this Horizon can't load.", out[n].name, need.id))?;
            if !out.iter().any(|o| o.id == p.id) && !have.iter().any(|i| i.file == p.path()) {
                out.push(p);
            }
        }
        n += 1;
    }
    Ok(out)
}

/// Installs a project and everything it needs, or puts the newest version in the old one's place.
pub fn install(place: &Place, index: &[HorizonProject], id: &str, tick: &dyn Fn(&str, f32) -> bool) -> Result<(), String> {
    for p in plan(index, id, &place.items())? {
        let (v, kind) = (&p.versions[0], p.kind().ok_or("This Horizon can't load that.")?);
        let item = Item { kind, project: p.id.clone(), version: v.version.clone(), title: p.name.clone(), file: p.path(), url: v.file.url.clone(), sha1: String::new(), sha512: String::new(), size: v.file.size, number: v.version.clone(), icon: p.icon.clone(), off: false, fits: false, newer: None, withdrawn: String::new() };
        // Checked outside the game folder, and only then moved in. One that is switched off stays off.
        let to = place.path(&item);
        let new = !to.exists();
        let got = place.list.with_file_name(format!("horizon-{}.tmp", p.id));
        net::download(&v.file.url, &got, "", &|b| tick(&format!("Downloading {}{}", p.name, overgrove_core::amount(b, v.file.size)), 0.9 * (b as f32 / v.file.size as f32).min(1.0)) && b <= v.file.size)?;
        let data = fs::read(&got).map_err(|e| format!("Couldn't read the download: {e}"))?;
        if data.len() as u64 != v.file.size || !overgrove_core::sha256(&data).is_some_and(|h| h.eq_ignore_ascii_case(&v.file.sha256)) {
            let _ = fs::remove_file(&got);
            return Err(format!("{} didn't match its checksum, so it was thrown away. Try again later.", p.name));
        }
        let moved = to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::rename(&got, &to));
        if let Err(e) = moved {
            let _ = fs::remove_file(&got);
            return Err(format!("Couldn't put {} in place: {e}. Close the game first.", p.name));
        }
        let mut on = Ok(());
        place.change(|list| {
            list.retain(|x| x.file != item.file);
            list.push(item);
            if new && kind == Kind::Mod {
                on = switch(place, &p.id, true);
            }
        })?;
        on?;
    }
    Ok(())
}

/// Horizon leaves a mod off until its list says otherwise.
pub fn is_on(place: &Place, id: &str) -> bool {
    fs::read_to_string(place.game.join("horizon-mods.txt")).is_ok_and(|t| t.lines().any(|l| l.trim_end().strip_prefix("mod.").and_then(|l| l.strip_suffix(":true")) == Some(id)))
}
pub fn switch(place: &Place, id: &str, on: bool) -> Result<(), String> {
    let file = place.game.join("horizon-mods.txt");
    let old = match fs::read_to_string(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Couldn't read Horizon's list of mods: {e}")),
        t => t.unwrap_or_default(),
    };
    let key = format!("mod.{id}:");
    let mut text: String = old.lines().filter(|l| !l.starts_with(&key)).map(|l| format!("{l}\n")).collect();
    text += &format!("{key}{on}\n");
    fs::write(&file, text).map_err(|e| format!("Couldn't change Horizon's list of mods: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modrinth::Lock;
    use overgrove_core::Loader;
    use serde_json::{Value, json};

    fn project(id: &str, kind: &str, ending: &str, api: &str, needs: &[&str]) -> Value {
        let needs: Vec<Value> = needs.iter().map(|n| json!({"id": n, "version": "^1", "sha256": ""})).collect();
        json!({"id": id, "kind": kind, "name": id, "versions": [{"version": "1.0.0", "api": api, "dependencies": needs, "file":
            {"name": format!("{id}-1.0.0.{ending}"), "url": format!("https://github.com/a/b/releases/download/x/{id}.{ending}"), "size": 9, "sha256": "a".repeat(64)}}]})
    }
    fn read(projects: Vec<Value>, revoked: Value) -> Vec<HorizonProject> {
        let apis = [vec!["0.1".into(), "0.2".into()], vec!["0.2".into()]];
        usable(serde_json::from_str(&json!({"schema": 1, "projects": projects, "revoked": revoked}).to_string()).unwrap(), &apis).projects
    }

    #[test]
    fn offers_only_what_it_can_trust_and_load() {
        let mut elsewhere = project("elsewhere", "mod", "hmod", "0.2", &[]);
        elsewhere["versions"][0]["file"]["url"] = json!("https://evil.example/releases/download/x.hmod");
        let mut unchecked = project("unchecked", "mod", "hmod", "0.2", &[]);
        unchecked["versions"][0]["file"]["sha256"] = json!("");
        let all = vec![project("good", "mod", "hmod", "0.2", &[]), project("pack", "resourcepack", "zip", "97", &[]), project("native", "native-mod", "hmod", "native-1", &[]), project("future", "mod", "hmod", "9.9", &[]), project("../up", "mod", "hmod", "0.2", &[]), project("gone", "mod", "hmod", "0.2", &[]), elsewhere, unchecked];
        let ids: Vec<String> = read(all, json!([{"id": "gone", "reason": "r"}])).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, ["good", "pack"]);
        assert!(read(vec![project("good", "mod", "hmod", "0.2", &[])], json!([{"id": "good", "sha256": "A".repeat(64)}])).is_empty());
    }

    #[test]
    fn brings_what_a_mod_needs() {
        let i = read(vec![project("a", "mod", "hmod", "0.2", &["b"]), project("b", "mod", "hmod", "0.2", &["a"]), project("c", "mod", "hmod", "0.2", &["native"])], json!([]));
        assert_eq!(plan(&i, "a", &[]).unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(plan(&i, "c", &[]).unwrap_err().contains("needs native"));
    }

    /// Asks the real library: cargo test real_library -- --ignored
    #[test]
    #[ignore]
    fn real_library() {
        let dir = std::env::temp_dir().join(format!("overgrove-real-{}", std::process::id()));
        let place = Place { game: dir.join("minecraft"), list: dir.join("content.json"), lock: Lock { mc: "26.4.1".into(), loader: Loader::Horizon } };
        fs::create_dir_all(&place.game).unwrap();
        let mut index = fetch_index(&place).unwrap().projects;
        let of = |k| index.iter().filter(|p| p.kind() == Some(k)).count();
        println!("{} mods, {} packs, {} shaders", of(Kind::Mod), of(Kind::ResourcePack), of(Kind::Shader));
        install(&place, &index, "fps_overlay", &|_, _| true).unwrap();
        let i = check_updates(&place).unwrap();
        assert!(i.len() == 1 && !i[0].off && i[0].newer.is_none() && i[0].title != "fps_overlay.hmod");
        fs::remove_file(place.path(&i[0])).unwrap();
        index.iter_mut().find(|p| p.id == "fps_overlay").unwrap().versions[0].file.sha256 = "0".repeat(64);
        assert!(install(&place, &index, "fps_overlay", &|_, _| true).unwrap_err().contains("checksum"));
        assert!(!place.path(&i[0]).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn misplaced_mods_move_and_withdrawn_ones_go_off() {
        let dir = std::env::temp_dir().join(format!("overgrove-settle-{}", std::process::id()));
        let place = Place { game: dir.join("minecraft"), list: dir.join("content.json"), lock: Lock { mc: "26.4.1".into(), loader: Loader::Horizon } };
        fs::create_dir_all(place.game.join("mods")).unwrap();
        for f in ["fps_overlay-3.0.4.hmod", "bad.hmod", "worse-1.hmod", "else.jar"] {
            fs::write(place.game.join("mods").join(f), f).unwrap();
        }
        settle(&place).unwrap();
        settle(&place).unwrap();
        let mut items = place.items();
        assert_eq!(items.iter().map(|i| (i.file.as_str(), i.number.as_str(), i.off)).collect::<Vec<_>>(), [("horizon-mods/bad.hmod", "", false), ("horizon-mods/fps_overlay.hmod", "3.0.4", false), ("horizon-mods/worse.hmod", "1", false)]);
        assert!(place.game.join("mods/else.jar").exists());
        let sum = overgrove_core::sha256(b"worse-1.hmod").unwrap();
        let revoked = serde_json::from_value::<Vec<Revoked>>(json!([{"id": "bad", "reason": "Unsafe."}, {"id": "worse", "sha256": sum}, {"id": "fps_overlay", "sha256": "0".repeat(64)}])).unwrap();
        withdraw(&place, &mut items, &revoked).unwrap();
        assert_eq!(items.iter().map(|i| i.withdrawn.as_str()).collect::<Vec<_>>(), ["Unsafe.", "", "Horizon's library took it back."]);
        assert_eq!(place.items().iter().map(|i| i.off).collect::<Vec<_>>(), [true, false, true]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mods_are_switched_on_and_listed() {
        let dir = std::env::temp_dir().join(format!("overgrove-hmods-{}", std::process::id()));
        let place = Place { game: dir.join("minecraft"), list: dir.join("content.json"), lock: Lock { mc: "26.4.1".into(), loader: Loader::Horizon } };
        fs::create_dir_all(place.game.join("horizon-mods")).unwrap();
        fs::write(place.game.join("horizon-mods/a.hmod"), "x").unwrap();
        fs::write(place.game.join("horizon-mods.txt"), "mod.a:false\nmod.ab:false\n").unwrap();
        assert!(place.items()[0].off);
        place.toggle(&place.items()[0]).unwrap();
        assert_eq!(fs::read_to_string(place.game.join("horizon-mods.txt")).unwrap(), "mod.ab:false\nmod.a:true\n");
        assert_eq!(place.items().iter().map(|i| i.file.as_str()).collect::<Vec<_>>(), ["horizon-mods/a.hmod"]);
        assert!(!place.items()[0].off);
        place.toggle(&place.items()[0]).unwrap();
        assert!(place.items()[0].off);
        fs::remove_dir_all(dir).unwrap();
    }
}

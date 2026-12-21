//! Steam layout fix: works out which Steam Desktop Layout files to change,
//! keeps a backup, writes the fixed layouts and puts the backup back on Undo.
//! Only files and folders here; closing and restarting Steam is in
//! `win::steamfix`. Steam must be closed while these run, or it writes its
//! own copy back over ours.
//!
//! How Steam keeps the Desktop Layout (app id 413080), per controller type:
//! `Steam Controller Configs\<account>\config\configset_controller_<type>.vdf`
//! has an entry `"413080" { ... }` naming the layout in use:
//! - `"autosave" "1"`: an edited layout at `config\413080\controller_<type>.vdf`
//! - `"template" "<file>"`: `controller_base\templates\<file>`
//! - `"workshop" "<id>"`: `steamapps\workshop\content\241100\<id>\*.vdf`
//! - no entry: Steam's default, `controller_base\desktop_<type>.vdf`.
//!
//! A Steam Controller 2 ("triton") has no Desktop Layout of its own: Steam
//! uses the Steam Deck's ("neptune") desktop_neptune.vdf and keeps the edited
//! copy and the configset entry under neptune (seen on George's PC, Dec 2026).
//!
//! The fix always ends as an autosave entry pointing at our fixed copy, which
//! is what Steam itself writes when the layout is edited in its editor.

use crate::steamfix_edit;
use crate::vdf::{self, Value};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DESKTOP_APP: &str = "413080";

/// Where Steam keeps things on this PC.
pub struct Paths {
    pub steam: PathBuf,
    pub config: PathBuf,
}

impl Paths {
    pub fn new(steam: &Path, account: &str) -> Paths {
        let config = steam.join("steamapps").join("common").join("Steam Controller Configs").join(account).join("config");
        Paths { steam: steam.to_path_buf(), config }
    }
    fn configset(&self, kind: &str) -> PathBuf {
        self.config.join(format!("configset_controller_{kind}.vdf"))
    }
    fn autosave(&self, kind: &str) -> PathBuf {
        self.config.join(DESKTOP_APP).join(format!("controller_{kind}.vdf"))
    }
}

/// One controller type's planned change.
pub struct Plan {
    pub kind: String,
    configset: Value,
    layout: Value,
}

/// What the toggle shows: are the fixes in, and is there a backup to undo.
#[derive(Serialize, Default, Debug)]
pub struct Status {
    pub found: bool,
    pub applied: bool,
    pub can_undo: bool,
    /// Controller types with a Desktop Layout we can read.
    pub kinds: Vec<String>,
    /// Types skipped, with why (a workshop layout in Steam's binary format).
    pub skipped: Vec<String>,
}

/// Controller types this account has a configset file for.
fn kinds(p: &Paths) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(&p.config) else { return vec![] };
    let mut out: Vec<String> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let kind = name.strip_prefix("configset_controller_")?.strip_suffix(".vdf")?;
            Some(kind.to_string())
        })
        .collect();
    // Steam Controller 2 layouts live under neptune; make sure neptune is
    // fixed even if only the triton settings file exists yet.
    if out.iter().any(|k| k == "triton") && !out.iter().any(|k| k == "neptune") {
        out.push("neptune".into());
    }
    out.retain(|k| k != "triton");
    out.sort();
    out
}

/// A type's configset, or an empty one when Steam hasn't made it yet.
fn read_configset(p: &Paths, kind: &str) -> Result<Value, String> {
    let path = p.configset(kind);
    if !path.exists() {
        return Ok(Value::Block(vec![("controller_config".into(), Value::Block(vec![]))]));
    }
    read_vdf(&path)
}

fn read_vdf(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    vdf::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reject absolute paths, drive prefixes, and `..` traversal components.
fn safe_rel_path(raw: &str) -> Result<PathBuf, String> {
    use std::path::Component;
    let path = Path::new(raw);
    if raw.is_empty() || path.is_absolute() {
        return Err(format!("invalid path: {raw}"));
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("invalid path: {raw}"));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(format!("invalid path: {raw}"));
    }
    Ok(out)
}

fn has_parent_dir(p: &Path) -> bool {
    p.components().any(|c| matches!(c, std::path::Component::ParentDir))
}

/// The Desktop Layout this type uses now. Err with a reason when it can't be read.
fn current_layout(p: &Paths, kind: &str, configset: &Value) -> Result<Value, String> {
    let entry = configset.get("controller_config").and_then(|c| c.get(DESKTOP_APP));
    if let Some(e) = entry {
        if e.get_str("autosave").is_some() {
            return read_vdf(&p.autosave(kind));
        }
        if let Some(t) = e.get_str("template") {
            let rel = safe_rel_path(t).map_err(|_| format!("{kind}: invalid template path"))?;
            return read_vdf(&p.steam.join("controller_base").join("templates").join(rel));
        }
        if let Some(id) = e.get_str("workshop") {
            let rel = safe_rel_path(id).map_err(|_| format!("{kind}: invalid workshop id"))?;
            let dir = p.steam.join("steamapps").join("workshop").join("content").join("241100").join(rel);
            let vdf_file = std::fs::read_dir(&dir).ok().and_then(|rd| {
                rd.flatten().map(|e| e.path()).find(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("vdf")))
            });
            return match vdf_file {
                Some(f) => read_vdf(&f),
                None => Err(format!("{kind}: a downloaded community layout in Steam's binary format")),
            };
        }
    }
    let default = p.steam.join("controller_base").join(format!("desktop_{kind}.vdf"));
    if default.exists() {
        return read_vdf(&default);
    }
    Err(format!("{kind}: no Desktop Layout found"))
}

/// Look at every controller type and plan the fix where it's still needed.
pub fn plan(p: &Paths) -> (Vec<Plan>, Status) {
    let mut st = Status { found: p.config.is_dir(), ..Default::default() };
    let mut plans = Vec::new();
    for kind in kinds(p) {
        let Ok(configset) = read_configset(p, &kind) else {
            st.skipped.push(format!("{kind}: its settings file couldn't be read"));
            continue;
        };
        match current_layout(p, &kind, &configset) {
            Ok(mut layout) => match steamfix_edit::apply(&mut layout) {
                Ok(c) => {
                    st.kinds.push(kind.clone());
                    if c.any() {
                        plans.push(Plan { kind, configset, layout });
                    }
                }
                Err(why) => st.skipped.push(format!("{kind}: {why}")),
            },
            Err(why) => st.skipped.push(why),
        }
    }
    st.applied = !st.kinds.is_empty() && plans.is_empty();
    st.can_undo = backup_dir().join(MANIFEST).exists();
    (plans, st)
}

// ---------- Backup ----------

const MANIFEST: &str = "manifest.json";

/// One file we changed: where it is, and the copy of how it was (None: it didn't exist).
#[derive(Serialize, Deserialize)]
struct Saved {
    path: PathBuf,
    copy: Option<String>,
}

pub fn backup_dir() -> PathBuf {
    crate::config::dir().join("steam-layout-backup")
}

/// Copy the files a plan will change. The first backup is kept: applying
/// again later never replaces the originals with already-fixed files.
fn back_up(paths: &[PathBuf]) -> Result<(), String> {
    let dir = backup_dir();
    let manifest = dir.join(MANIFEST);
    let mut saved: Vec<Saved> = std::fs::read_to_string(&manifest).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Backup folder: {e}"))?;
    for path in paths {
        if saved.iter().any(|s| &s.path == path) {
            continue;
        }
        let copy = if path.exists() {
            let name = format!("{}-{}", saved.len(), path.file_name().unwrap_or_default().to_string_lossy());
            std::fs::copy(path, dir.join(&name)).map_err(|e| format!("Backup of {}: {e}", path.display()))?;
            Some(name)
        } else {
            None
        };
        saved.push(Saved { path: path.clone(), copy });
    }
    let json = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    std::fs::write(&manifest, json).map_err(|e| format!("Backup list: {e}"))
}

/// Write the planned fixes (backing up first). Steam must be closed.
pub fn write(p: &Paths, plans: &[Plan]) -> Result<usize, String> {
    let files: Vec<PathBuf> = plans.iter().flat_map(|pl| [p.configset(&pl.kind), p.autosave(&pl.kind)]).collect();
    back_up(&files)?;
    for pl in plans {
        let layout_path = p.autosave(&pl.kind);
        std::fs::create_dir_all(layout_path.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut layout = pl.layout.clone();
        mark_autosave(&mut layout, &layout_path);
        std::fs::write(&layout_path, vdf::write(&layout)).map_err(|e| format!("{}: {e}", layout_path.display()))?;
        let mut cs = pl.configset.clone();
        point_at_autosave(&mut cs)?;
        let cs_path = p.configset(&pl.kind);
        std::fs::write(&cs_path, vdf::write(&cs)).map_err(|e| format!("{}: {e}", cs_path.display()))?;
    }
    Ok(plans.len())
}

/// Give a layout copied from a default or community file the `url` line
/// Steam puts in its own edited copies (`autosave://<path>`).
fn mark_autosave(layout: &mut Value, path: &Path) {
    let Some(root) = layout.get_mut("controller_mappings").and_then(Value::block_mut) else { return };
    let url = Value::Str(format!("autosave://{}", path.display()));
    match root.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("url")) {
        Some((_, v)) => *v = url,
        None => {
            let at = root.iter().position(|(k, _)| k.eq_ignore_ascii_case("creator")).map_or(0, |i| i + 1);
            root.insert(at, ("url".into(), url));
        }
    }
}

/// Make the configset's Desktop Layout entry `"413080" { "autosave" "1" }`.
fn point_at_autosave(configset: &mut Value) -> Result<(), String> {
    let root = configset.get_mut("controller_config").and_then(Value::block_mut).ok_or("Not a Steam controller settings file")?;
    let entry = Value::Block(vec![("autosave".into(), Value::Str("1".into()))]);
    match root.iter_mut().find(|(k, _)| k == DESKTOP_APP) {
        Some((_, v)) => *v = entry,
        None => root.push((DESKTOP_APP.into(), entry)),
    }
    Ok(())
}

/// Put every backed-up file back as it was, then drop the backup. Steam must be closed.
pub fn restore() -> Result<usize, String> {
    let dir = backup_dir();
    let text = std::fs::read_to_string(dir.join(MANIFEST)).map_err(|_| "There's no backup to undo".to_string())?;
    let saved: Vec<Saved> = serde_json::from_str(&text).map_err(|e| format!("Backup list: {e}"))?;
    for s in &saved {
        if has_parent_dir(&s.path) {
            return Err(format!("Backup list has invalid path: {}", s.path.display()));
        }
        match &s.copy {
            Some(name) => {
                let rel = safe_rel_path(name).map_err(|e| format!("Backup list: {e}"))?;
                std::fs::copy(dir.join(rel), &s.path).map_err(|e| format!("{}: {e}", s.path.display()))?;
            }
            None => {
                let _ = std::fs::remove_file(&s.path);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(saved.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_rel_path_rejects_traversal_and_absolute() {
        assert!(safe_rel_path("desktop_neptune.vdf").is_ok());
        assert!(safe_rel_path("sub/file.vdf").is_ok());
        assert!(safe_rel_path("").is_err());
        assert!(safe_rel_path(".").is_err());
        assert!(safe_rel_path("../secret.vdf").is_err());
        assert!(safe_rel_path("a/../b.vdf").is_err());
        assert!(safe_rel_path("/etc/passwd").is_err());
        assert!(has_parent_dir(Path::new("a/../b")));
        assert!(!has_parent_dir(Path::new("a/b/c.vdf")));
    }
}

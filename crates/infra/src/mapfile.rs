//! Map files on disk: native `.mindflow` (validated JSON) and Xmind `.xmind` archives.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use app_core::{CoreError, MAX_TITLE_LEN, MindMap, TopicId};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Files come from outside: cap what we read so a hostile or corrupt file cannot exhaust memory.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_CONTENT_BYTES: u64 = 64 * 1024 * 1024;
/// `serde_json` refuses to parse nesting beyond 128, so deeper maps would export but never reopen.
const MAX_EXPORT_DEPTH: usize = 100;

// Taken by value so it can be passed straight to `map_err`.
#[allow(clippy::needless_pass_by_value)]
fn storage(err: impl ToString) -> CoreError {
    CoreError::Storage(err.to_string())
}

fn invalid(msg: &str) -> CoreError {
    CoreError::Validation(msg.to_owned())
}

/// Saves in this process take turns, so they can share one temp name (a crash leaves at most one).
// shortcut: a second app instance saving the same file at once is not guarded; add a file lock then.
static SAVE_LOCK: Mutex<()> = Mutex::new(());

/// True when the extension says `.xmind` (the format is picked by extension).
#[must_use]
pub fn is_xmind(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xmind"))
}

/// Opens a map; the extension picks the format (`.xmind`, anything else is native JSON).
pub fn load_map(path: &Path) -> Result<MindMap, CoreError> {
    if fs::metadata(path).map_err(storage)?.len() > MAX_FILE_BYTES {
        return Err(invalid("file is too large to open"));
    }
    let bytes = fs::read(path).map_err(storage)?;
    if is_xmind(path) {
        import_xmind(&bytes)
    } else {
        MindMap::from_json(std::str::from_utf8(&bytes).map_err(storage)?)
    }
}

/// Saves a map without ever leaving a half-written file at `path`.
pub fn save_map(path: &Path, map: &MindMap) -> Result<(), CoreError> {
    let bytes = if is_xmind(path) {
        export_xmind(map)?
    } else {
        map.to_json()?.into_bytes()
    };
    let _turn = SAVE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, bytes).map_err(storage)?;
    fs::rename(&tmp, path).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        storage(err)
    })
}

fn title_of(node: &Value) -> String {
    let title = node
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if title.is_empty() {
        "(untitled)".to_owned()
    } else {
        title.chars().take(MAX_TITLE_LEN).collect()
    }
}

fn attached(node: &Value) -> &[Value] {
    node.get("children")
        .and_then(|c| c.get("attached"))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Imports the first sheet of an `.xmind` file.
// shortcut: only the first sheet and attached topics are read (no floating topics, notes,
// styles, images or the legacy `content.xml` format); extend as those features land.
pub fn import_xmind(bytes: &[u8]) -> Result<MindMap, CoreError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(storage)?;
    let entry = zip
        .by_name("content.json")
        .map_err(|_| invalid("unsupported .xmind: no content.json (legacy format)"))?;
    let mut buf = Vec::new();
    entry
        .take(MAX_CONTENT_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(storage)?;
    if buf.len() as u64 > MAX_CONTENT_BYTES {
        return Err(invalid("content.json is too large"));
    }
    let sheets: Value = serde_json::from_slice(&buf).map_err(storage)?;
    let root = sheets
        .get(0)
        .and_then(|s| s.get("rootTopic"))
        .ok_or_else(|| invalid("no sheet with a root topic"))?;

    let mut map = MindMap::new(&title_of(root))?;
    let mut stack = vec![(root, map.root())];
    while let Some((node, id)) = stack.pop() {
        let children = attached(node);
        for child in children {
            stack.push((child, map.add_child(id, &title_of(child))?));
        }
        if !children.is_empty() && node.get("branch").and_then(Value::as_str) == Some("folded") {
            map.toggle_collapsed(id)?;
        }
    }
    Ok(map)
}

fn topic_value(map: &MindMap, id: TopicId) -> Value {
    let Some(topic) = map.get(id) else {
        return Value::Null;
    };
    let mut node = json!({ "id": format!("t{id}"), "class": "topic", "title": topic.title });
    if !topic.children.is_empty() {
        let kids: Vec<Value> = topic
            .children
            .iter()
            .map(|&c| topic_value(map, c))
            .collect();
        node["children"] = json!({ "attached": kids });
        if topic.collapsed {
            node["branch"] = json!("folded");
        }
    }
    node
}

fn depth(map: &MindMap) -> usize {
    let mut deepest = 0;
    let mut stack = vec![(map.root(), 0)];
    while let Some((id, d)) = stack.pop() {
        deepest = deepest.max(d);
        stack.extend(
            map.get(id)
                .into_iter()
                .flat_map(|t| t.children.iter().map(move |&c| (c, d + 1))),
        );
    }
    deepest
}

/// Exports a single-sheet `.xmind` archive.
pub fn export_xmind(map: &MindMap) -> Result<Vec<u8>, CoreError> {
    if depth(map) > MAX_EXPORT_DEPTH {
        return Err(invalid("map is too deep to export as .xmind"));
    }
    let mut root = topic_value(map, map.root());
    root["structureClass"] = json!("org.xmind.ui.map.clockwise");
    let content =
        json!([{ "id": "sheet1", "class": "sheet", "title": "Sheet 1", "rootTopic": root }]);
    let files = [
        ("content.json", content),
        (
            "metadata.json",
            json!({ "creator": { "name": "MindFlow", "version": env!("CARGO_PKG_VERSION") } }),
        ),
        (
            "manifest.json",
            json!({ "file-entries": { "content.json": {}, "metadata.json": {} } }),
        ),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, value) in files {
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(storage)?;
        zip.write_all(value.to_string().as_bytes())
            .map_err(storage)?;
    }
    Ok(zip.finish().map_err(storage)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(depth, title, collapsed)` for every topic, collapsed or not, in document order.
    fn outline(map: &MindMap) -> Vec<(usize, String, bool)> {
        let mut out = Vec::new();
        let mut stack = vec![(map.root(), 0)];
        while let Some((id, d)) = stack.pop() {
            if let Some(t) = map.get(id) {
                out.push((d, t.title.clone(), t.collapsed));
                stack.extend(t.children.iter().rev().map(|&c| (c, d + 1)));
            }
        }
        out
    }

    fn archive(content: &str) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("content.json", SimpleFileOptions::default())
            .ok();
        zip.write_all(content.as_bytes()).ok();
        zip.finish().map_or_default(Cursor::into_inner)
    }

    #[test]
    fn test_import_reads_attached_topics_order_folded_and_blank_titles() {
        let content = r#"[{"rootTopic":{"title":"Root","children":{"attached":[
            {"title":"A","branch":"folded","children":{"attached":[{"title":"A1"}]}},
            {"title":"  "},
            {"title":"C","children":{"detached":[{"title":"floating"}]}}]}}}]"#;
        let map = import_xmind(&archive(content)).unwrap_or_else(|_| unreachable!());
        let titles: Vec<_> = outline(&map).into_iter().collect();
        assert_eq!(
            titles,
            vec![
                (0, "Root".into(), false),
                (1, "A".into(), true),
                (2, "A1".into(), false),
                (1, "(untitled)".into(), false),
                (1, "C".into(), false),
            ]
        );
    }

    #[test]
    fn test_export_then_import_keeps_structure() {
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let a = map.add_child(0, "A").unwrap_or_default();
        map.add_child(a, "A1").ok();
        map.add_child(0, "B").ok();
        map.toggle_collapsed(a).ok();
        let back = import_xmind(&export_xmind(&map).unwrap_or_default())
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(outline(&back), outline(&map));
    }

    #[test]
    fn test_import_rejects_legacy_garbage_and_missing_root() {
        assert!(import_xmind(b"not a zip").is_err());
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("content.xml", SimpleFileOptions::default())
            .ok();
        let legacy = zip.finish().map_or_default(Cursor::into_inner);
        assert!(matches!(
            import_xmind(&legacy),
            Err(CoreError::Validation(_))
        ));
        assert!(import_xmind(&archive("[]")).is_err());
    }

    #[test]
    fn test_export_refuses_maps_deeper_than_it_can_reimport() {
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        let mut cur = 0;
        for _ in 0..=MAX_EXPORT_DEPTH {
            cur = map.add_child(cur, "n").unwrap_or(cur);
        }
        assert!(matches!(export_xmind(&map), Err(CoreError::Validation(_))));
    }

    #[test]
    fn test_save_and_load_both_formats_via_disk() {
        let dir = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let mut map = MindMap::new("Root").unwrap_or_else(|_| unreachable!());
        map.add_child(0, "Child").ok();
        for name in ["m.mindflow", "m.xmind"] {
            let path = dir.path().join(name);
            assert!(save_map(&path, &map).is_ok());
            assert!(!dir.path().join(format!("{name}.tmp")).exists());
            let back = load_map(&path).unwrap_or_else(|_| unreachable!());
            assert_eq!(outline(&back), outline(&map), "{name}");
        }
        fs::write(dir.path().join("bad.mindflow"), "{").ok();
        assert!(load_map(&dir.path().join("bad.mindflow")).is_err());
    }
}

//! Platform-neutral RVI1: JSON header + little-endian normalized f32 rows + SHA-256.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::Path,
    sync::Mutex,
};
use tauri::{Manager, WebviewWindow};
type Rows = BTreeMap<String, Vec<f32>>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Spec {
    model: String,
    base: String,
    dim: usize,
    fields: Vec<String>,
    recipe: u32,
}
#[derive(Serialize, Deserialize)]
struct Header {
    spec: Spec,
    keys: Vec<String>,
}
#[derive(Deserialize, Default)]
pub(crate) struct Job {
    op: String,
    spec: Option<Spec>,
    session: Option<String>,
    keys: Option<Vec<String>>,
    vectors: Option<Vec<Vec<f32>>>,
    source: Option<String>,
    force: Option<bool>,
}
struct Writer {
    token: String,
    spec: Spec,
    _lock: File,
}
static WRITER: Mutex<Option<Writer>> = Mutex::new(None);
fn valid_key(k: &str) -> bool {
    k.split_once(':').is_some_and(|(id, h)| {
        id.parse::<u64>().is_ok_and(|v| v > 0)
            && h.len() == 64
            && h.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
fn unit(v: &mut [f32], dim: usize) -> Result<(), String> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if v.len() != dim || !norm.is_finite() || norm < 1e-12 {
        return Err("format".into());
    }
    for x in v {
        *x /= norm
    }
    Ok(())
}
fn encode(spec: &Spec, rows: &Rows) -> Result<Vec<u8>, String> {
    let header = serde_json::to_vec(&Header {
        spec: spec.clone(),
        keys: rows.keys().cloned().collect(),
    })
    .map_err(|_| "index")?;
    let mut bytes = b"RVI1".to_vec();
    bytes.extend((header.len() as u32).to_le_bytes());
    bytes.extend(header);
    for row in rows.values() {
        for x in row {
            bytes.extend(x.to_le_bytes())
        }
    }
    bytes.extend(Sha256::digest(&bytes));
    Ok(bytes)
}
fn decode(bytes: &[u8]) -> Result<(Spec, Rows), String> {
    if bytes.len() < 40 || &bytes[..4] != b"RVI1" {
        return Err("index".into());
    }
    let (body, check) = bytes.split_at(bytes.len() - 32);
    if Sha256::digest(body)[..] != *check {
        return Err("index".into());
    }
    let end = 8 + u32::from_le_bytes(body[4..8].try_into().map_err(|_| "index")?) as usize;
    let h: Header =
        serde_json::from_slice(body.get(8..end).ok_or("index")?).map_err(|_| "index")?;
    let d = h.spec.dim;
    if !(64..=4096).contains(&d) || h.spec.recipe != 1 || body.len() - end != h.keys.len() * d * 4 {
        return Err("index".into());
    }
    let mut rows = Rows::new();
    for (k, data) in h.keys.into_iter().zip(body[end..].chunks_exact(d * 4)) {
        let mut v: Vec<f32> = data
            .chunks_exact(4)
            .map(|a| f32::from_le_bytes([a[0], a[1], a[2], a[3]]))
            .collect();
        unit(&mut v, d)?;
        if !valid_key(&k) || rows.insert(k, v).is_some() {
            return Err("index".into());
        }
    }
    Ok((h.spec, rows))
}
fn read(path: &Path) -> Result<(Spec, Rows), String> {
    if fs::metadata(path).map_err(|_| "index")?.len() > 512 * 1024 * 1024 {
        return Err("index".into());
    }
    decode(&fs::read(path).map_err(|_| "index")?)
}
fn write(path: &Path, spec: &Spec, rows: &Rows) -> Result<(), String> {
    let data = encode(spec, rows)?;
    if data.len() > 512 * 1024 * 1024 {
        return Err("large".into());
    }
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("index")?).map_err(|_| "index")?;
    tmp.write_all(&data).map_err(|_| "index")?;
    tmp.as_file().sync_all().map_err(|_| "index")?;
    tmp.persist(path).map_err(|_| "index")?;
    Ok(())
}
fn lock(root: &Path) -> Result<File, String> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("writer.lock"))
        .map_err(|_| "index")?;
    file.try_lock().map_err(|_| "busy")?;
    Ok(file)
}
fn parts(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    Ok(fs::read_dir(root)
        .map_err(|_| "index")?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("batch-") && s.ends_with(".rvi"))
        })
        .collect())
}
fn clear_parts(root: &Path) -> Result<(), String> {
    let marker = root.join("rebuild.json");
    if marker.exists() {
        fs::remove_file(marker).map_err(|_| "index")?;
    }
    for p in parts(root)? {
        fs::remove_file(p).map_err(|_| "index")?
    }
    Ok(())
}
fn collect(root: &Path, spec: &Spec, include_active: bool) -> Result<Rows, String> {
    let mut rows = Rows::new();
    if include_active {
        if let Ok((s, r)) = read(&root.join("active.rvi")) {
            if s == *spec {
                rows = r
            }
        }
    }
    for p in parts(root)? {
        if let Ok((s, r)) = read(&p) {
            if s == *spec {
                rows.extend(r)
            }
        }
    }
    Ok(rows)
}
fn run(root: &Path, j: Job) -> Result<Value, String> {
    fs::create_dir_all(root).map_err(|_| "index")?;
    let active = root.join("active.rvi");
    if j.op == "delete" {
        let _guard = lock(root)?;
        clear_parts(root)?;
        if active.exists() {
            fs::remove_file(active).map_err(|_| "index")?
        }
        return Ok(Value::Null);
    }
    let spec = j.spec.ok_or("params")?;
    if spec.recipe != 1
        || !(64..=4096).contains(&spec.dim)
        || spec.model.is_empty()
        || spec.model.len() > 200
        || spec.fields.is_empty()
        || spec.fields.len() > 6
        || spec.fields.iter().any(|f| {
            !matches!(
                f.as_str(),
                "title" | "author" | "tags" | "custom" | "alias" | "notes"
            )
        })
        || super::normalize(&spec.base)? != spec.base
    {
        return Err("params".into());
    }
    let marker = root.join("rebuild.json");
    let rebuilding = fs::read(&marker)
        .ok()
        .and_then(|b| serde_json::from_slice::<Spec>(&b).ok())
        .as_ref()
        == Some(&spec);
    let keys = j.keys.unwrap_or_default();
    if keys.iter().any(|s| !valid_key(s)) {
        return Err("params".into());
    }
    if j.op == "status" {
        let old = if active.exists() {
            Some(read(&active))
        } else {
            None
        };
        let bad = matches!(old, Some(Err(_)));
        let (compatible, count, live) = match old {
            Some(Ok((s, r))) => (
                s == spec,
                r.len(),
                if s == spec {
                    r.into_keys().collect::<Vec<_>>()
                } else {
                    vec![]
                },
            ),
            _ => (false, 0, vec![]),
        };
        return Ok(
            json!({"active":live,"rebuilding":rebuilding,"count":count,"bad":bad,"compatible":compatible,
            "staged":collect(root,&spec,false)?.into_keys().collect::<Vec<_>>()}),
        );
    }
    if j.op == "query" || j.op == "similar" {
        let (s, rows) = read(&active)?;
        if s != spec {
            return Err("mismatch".into());
        }
        let source = j.source.unwrap_or_default();
        let mut q = if j.op == "similar" {
            rows.get(&source).cloned().ok_or("missing")?
        } else {
            j.vectors.and_then(|mut v| v.pop()).ok_or("format")?
        };
        unit(&mut q, spec.dim)?;
        let mut result: Vec<_> = keys
            .into_iter()
            .filter(|k| k != &source)
            .filter_map(|k| {
                let v = rows.get(&k)?;
                let dot = v.iter().zip(&q).map(|(a, b)| a * b).sum::<f32>();
                Some((k, dot.clamp(-1., 1.)))
            })
            .collect();
        result.sort_by(|a, b| b.1.total_cmp(&a.1));
        return Ok(json!(result));
    }
    let mut guard = WRITER.lock().map_err(|_| "busy")?;
    if j.op == "begin" {
        if guard.is_some() {
            return Err("busy".into());
        }
        let file = lock(root)?;
        if j.force == Some(true) {
            clear_parts(root)?;
            fs::write(marker, serde_json::to_vec(&spec).map_err(|_| "index")?)
                .map_err(|_| "index")?;
        }
        let token = uuid::Uuid::new_v4().to_string();
        *guard = Some(Writer {
            token: token.clone(),
            spec,
            _lock: file,
        });
        return Ok(json!(token));
    }
    let writer = guard.as_ref().ok_or("stale")?;
    if Some(&writer.token) != j.session.as_ref() || writer.spec != spec {
        return Err("stale".into());
    }
    match j.op.as_str() {
        "release" => {
            *guard = None;
        }
        "put" => {
            let values = j.vectors.ok_or("format")?;
            if keys.len() != values.len() || !(1..=10).contains(&keys.len()) {
                return Err("format".into());
            }
            let mut rows = Rows::new();
            for (k, mut v) in keys.into_iter().zip(values) {
                unit(&mut v, spec.dim)?;
                rows.insert(k, v);
            }
            write(
                &root.join(format!("batch-{}.rvi", uuid::Uuid::new_v4())),
                &spec,
                &rows,
            )?;
        }
        "commit" => {
            let mut available = collect(root, &spec, !rebuilding && j.force != Some(true))?;
            let mut rows = Rows::new();
            for k in keys {
                let v = available.remove(&k).ok_or("stale")?;
                rows.insert(k, v);
            }
            if rows.is_empty() && active.exists() {
                fs::remove_file(active).map_err(|_| "index")?
            } else if !rows.is_empty() {
                write(&active, &spec, &rows)?
            }
            clear_parts(root)?;
        }
        _ => return Err("params".into()),
    }
    Ok(Value::Null)
}

#[cfg(any(target_os="android",test))]
mod mobile;
#[cfg(target_os="android")]
pub(crate) use mobile::*;
#[cfg(desktop)]
#[tauri::command(async)]
pub(crate) fn vector_index(window: WebviewWindow, job: Job) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("window".into());
    }
    let app = window.app_handle();
    let root = app
        .state::<crate::account_profiles::AccountProfile>()
        .shared_data_dir()
        .join("semantic-v1");
    run(&root, job)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publish_pause_resume_and_similar() {
        let tmp = tempfile::tempdir().unwrap();
        let spec = json!({"recipe":1,"model":"demo","base":"https://example.org/v1","fields":["title"],"dim":64});
        let job = |op: &str, mut value: Value| {
            value["spec"] = spec.clone();
            value["op"] = json!(op);
            run(tmp.path(), serde_json::from_value(value).unwrap())
        };
        let keys = vec![
            format!("10:{}", "a".repeat(64)),
            format!("11:{}", "b".repeat(64)),
        ];
        let token = job("begin", json!({"force":true})).unwrap();
        job(
            "put",
            json!({"session":token,"keys":keys,"vectors":[vec![1.;64],vec![2.;64]]}),
        )
        .unwrap();
        assert!(job("delete", json!({})).is_err());
        job("release", json!({"session":token})).unwrap();
        let status = job("status", json!({})).unwrap();
        assert_eq!(status["staged"], json!(keys));
        assert_eq!(status["rebuilding"], true);
        let token = job("begin", json!({})).unwrap();
        job("commit", json!({"session":token,"keys":keys})).unwrap();
        let res = job("similar", json!({"source":keys[0],"keys":keys})).unwrap();
        assert_eq!(res, json!([[keys[1], 1.0]]));
        assert!(job(
            "commit",
            json!({"session":token,"keys":[format!("13:{}","c".repeat(64))]})
        )
        .is_err());
        assert_eq!(job("status", json!({})).unwrap()["count"], 2);
        job("commit", json!({"session":token,"keys":[keys[0]]})).unwrap();
        job("release", json!({"session":token})).unwrap();
        assert_eq!(job("status", json!({})).unwrap()["count"], 1);
        job("delete", json!({})).unwrap();
        assert_eq!(job("status", json!({})).unwrap()["count"], 0);
    }

    #[test]
    fn portable_roundtrip_and_damage() {
        let spec = Spec {
            base: "https://example.org/v1".into(),
            model: "demo".into(),
            dim: 64,
            fields: vec!["title".into()],
            recipe: 1,
        };
        let rows = Rows::from([(format!("12:{}", "f".repeat(64)), vec![0.125; 64])]);
        let mut b = encode(&spec, &rows).unwrap();
        assert_eq!(decode(&b).unwrap(), (spec, rows));
        b[20] ^= 1;
        assert!(decode(&b).is_err());
        assert!(unit(&mut [0.; 64], 64).is_err());
    }
}

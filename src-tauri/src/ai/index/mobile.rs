use super::*;
#[cfg(target_os = "android")]
use std::io::Read;
#[cfg(target_os = "android")]
use tauri_plugin_dialog::DialogExt;
#[cfg(target_os = "android")]
use tauri_plugin_fs::{FsExt, OpenOptions};

const CAP: u64 = 64 * 1024 * 1024;
#[cfg(target_os = "android")]
static GATE: Mutex<()> = Mutex::new(());

#[cfg(target_os = "android")]
#[tauri::command]
pub(crate) async fn mobile_index(window: WebviewWindow, job: Job) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("window".into());
    }
    tokio::task::spawn_blocking(move || blocking_index(window, job))
        .await
        .map_err(|_| "index")?
}

#[cfg(target_os = "android")]
fn blocking_index(window: WebviewWindow, job: Job) -> Result<Value, String> {
    let app = window.app_handle();
    let root = app
        .path()
        .app_data_dir()
        .map_err(|_| "index")?
        .join("semantic-v1");
    let _guard = GATE.try_lock().map_err(|_| "busy")?;
    fs::create_dir_all(&root).map_err(|_| "index")?;
    let bytes = if job.op == "pick" {
        let Some(path) = app.dialog().file().blocking_pick_file() else {
            return Ok(Value::Null);
        };
        if !matches!(&path,tauri_plugin_fs::FilePath::Url(u) if u.scheme()=="content") {
            return Err("index".into());
        }
        let mut options = OpenOptions::new();
        options.read(true);
        let mut buf = Vec::new();
        app.fs()
            .open(path, options)
            .map_err(|_| "index")?
            .take(CAP + 1)
            .read_to_end(&mut buf)
            .map_err(|_| "index")?;
        Some(buf)
    } else {
        None
    };
    process(&root, job, bytes)
}

// Cache one validated active index. Preview and confirmation always verify fresh bytes.
struct Index {
    spec: Spec,
    rows: Rows,
    token: String,
}
type Stamp = (std::path::PathBuf, std::time::SystemTime, u64);
static CACHE: Mutex<Option<(Stamp, Index)>> = Mutex::new(None);

fn validated(bytes: &[u8]) -> Result<Index, String> {
    if bytes.len() as u64 > CAP {
        return Err("large".into());
    }
    if bytes.len() < 8 || u32::from_le_bytes(bytes[4..8].try_into().unwrap()) > 8 * 1024 * 1024 {
        return Err("index".into());
    }
    let token = digest(bytes);
    let (spec, rows) = decode(bytes)?;
    let allowed = ["title", "author", "tags", "custom", "alias", "notes"];
    if rows.is_empty()
        || spec.fields.is_empty()
        || spec.fields.len() > 6
        || spec.fields.iter().any(|f| !allowed.contains(&f.as_str()))
        || spec
            .fields
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != spec.fields.len()
    {
        return Err("index".into());
    }
    Ok(Index { spec, rows, token })
}

impl Index {
    fn check(&self, want: &Spec) -> Result<(), String> {
        if self.spec.base != want.base || self.spec.model != want.model || self.spec.dim != want.dim
        {
            return Err("mismatch".into());
        }
        Ok(())
    }

    fn header(&self) -> Result<Value, String> {
        Ok(json!({"spec":self.spec,"keys":self.rows.keys().collect::<Vec<_>>(),"token":self.token}))
    }

    fn query(&self, job: Job) -> Result<Value, String> {
        let spec = job.spec.ok_or("params")?;
        if spec != self.spec {
            return Err("mismatch".into());
        }
        let keys = job.keys.unwrap_or_default();
        if keys.iter().any(|k| !valid_key(k))
            || spec.model.is_empty()
            || spec.model.len() > 200
            || super::super::normalize(&spec.base)? != spec.base
        {
            return Err("params".into());
        }
        let source = job.source.unwrap_or_default();
        let mut q = if job.op == "similar" {
            self.rows.get(&source).cloned().ok_or("missing")?
        } else {
            job.vectors.and_then(|mut v| v.pop()).ok_or("format")?
        };
        unit(&mut q, spec.dim)?;
        let mut result: Vec<_> = keys
            .into_iter()
            .filter(|k| k != &source)
            .filter_map(|k| {
                let row = self.rows.get(&k)?;
                let dot = row.iter().zip(&q).map(|(a, b)| a * b).sum::<f32>();
                Some((k, dot.clamp(-1., 1.)))
            })
            .collect();
        result.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(json!(result))
    }
}

fn process(root: &Path, job: Job, incoming: Option<Vec<u8>>) -> Result<Value, String> {
    let pending = root.join("preview.rvi");
    let active = root.join("active.rvi");
    let mut cache = CACHE.lock().map_err(|_| "index")?;
    match job.op.as_str() {
        "inspect" | "query" | "similar" => {
            let meta = fs::metadata(&active).map_err(|_| "missing")?;
            let stamp = (
                active.clone(),
                meta.modified().map_err(|_| "index")?,
                meta.len(),
            );
            if cache.as_ref().map(|(key, _)| key) != Some(&stamp) {
                *cache = None;
                if meta.len() > CAP {
                    return Err("large".into());
                }
                let index = validated(&fs::read(&active).map_err(|_| "index")?)?;
                *cache = Some((stamp, index));
            }
            let index = &cache.as_ref().ok_or("index")?.1;
            if job.op == "inspect" {
                index.check(job.spec.as_ref().ok_or("params")?)?;
                return index.header();
            }
            return index.query(job);
        }
        "cancel" => {
            *cache = None;
            if pending.exists()
                && job.session.as_deref()
                    == Some(&digest(&fs::read(&pending).map_err(|_| "index")?))
            {
                fs::remove_file(pending).map_err(|_| "index")?;
            }
            return Ok(Value::Null);
        }
        "pick" | "confirm" => (),
        _ => return Err("params".into()),
    }
    *cache = None;
    let bytes = if job.op == "pick" {
        incoming.ok_or("index")?
    } else {
        if fs::metadata(&pending).map_err(|_| "missing")?.len() > CAP {
            return Err("large".into());
        }
        fs::read(&pending).map_err(|_| "index")?
    };
    let index = validated(&bytes)?;
    let want = job.spec.ok_or("params")?;
    index.check(&want)?;
    if job.op == "pick" {
        let mut tmp = tempfile::NamedTempFile::new_in(&root).map_err(|_| "space")?;
        tmp.write_all(&bytes).map_err(|_| "space")?;
        tmp.as_file().sync_all().map_err(|_| "space")?;
        tmp.persist(&pending).map_err(|_| "space")?;
    } else if job.op == "confirm" {
        if job.session.as_ref() != Some(&index.token)
            || !job
                .keys
                .unwrap_or_default()
                .iter()
                .any(|k| index.rows.contains_key(k))
        {
            return Err("stale".into());
        }
        fs::rename(pending, active).map_err(|_| "space")?;
        return Ok(Value::Null);
    }
    index.header()
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
#[test]
fn mobile_preview_is_transactional() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut spec = Spec {
        model: "demo".into(),
        base: "https://example.org/v1".into(),
        fields: vec!["title".into()],
        dim: 64,
        recipe: 1,
    };
    let key = format!("10:{}", "a".repeat(64));
    let rows = Rows::from([(key.clone(), vec![0.125; 64])]);
    let bytes = encode(&spec, &rows).unwrap();
    let job = |op: &str| Job {
        op: op.into(),
        spec: Some(spec.clone()),
        ..Default::default()
    };
    let active = root.join("active.rvi");
    fs::write(&active, b"old").unwrap();
    let preview = process(root, job("pick"), Some(bytes.clone())).unwrap();
    let session = Some(preview["token"].as_str().unwrap().to_string());
    assert!(process(
        root,
        Job {
            session: session.clone(),
            ..job("confirm")
        },
        None
    )
    .is_err());
    process(
        root,
        Job {
            session: session.clone(),
            ..job("cancel")
        },
        None,
    )
    .unwrap();
    assert!(!root.join("preview.rvi").exists());
    assert_eq!(fs::read(&active).unwrap(), b"old");
    for changed in [
        Spec {
            model: "other".into(),
            ..spec.clone()
        },
        Spec {
            dim: 128,
            ..spec.clone()
        },
        Spec {
            base: "https://example.net".into(),
            ..spec.clone()
        },
    ] {
        assert_eq!(
            process(
                root,
                Job {
                    spec: Some(changed),
                    ..job("pick")
                },
                Some(bytes.clone())
            )
            .unwrap_err(),
            "mismatch"
        );
    }
    process(root, job("pick"), Some(bytes.clone())).unwrap();
    assert!(process(root, job("pick"), Some(bytes[..30].to_vec())).is_err());
    assert!(process(
        root,
        Job {
            session: Some("obsolete".into()),
            keys: Some(vec![key.clone()]),
            ..job("confirm")
        },
        None
    )
    .is_err());
    assert_eq!(fs::read(&active).unwrap(), b"old");
    process(
        root,
        Job {
            session,
            keys: Some(vec![key.clone()]),
            ..job("confirm")
        },
        None,
    )
    .unwrap();
    assert_eq!(fs::read(&active).unwrap(), bytes);
    let query = || Job {
        keys: Some(vec![key.clone()]),
        vectors: Some(vec![vec![1.; 64]]),
        ..job("query")
    };
    let cached = || CACHE.lock().unwrap().as_ref().unwrap().1.rows[&key].as_ptr();
    process(root, job("inspect"), None).unwrap();
    let first = cached();
    assert_eq!(
        process(root, query(), None).unwrap(),
        run(root, query()).unwrap()
    );
    let similar = || Job {
        source: Some(key.clone()),
        keys: Some(vec![key.clone()]),
        ..job("similar")
    };
    assert_eq!(
        process(root, similar(), None).unwrap(),
        run(root, similar()).unwrap()
    );
    assert_eq!(first, cached());
    process(root, job("cancel"), None).unwrap();
    assert!(CACHE.lock().unwrap().is_none());
    process(root, query(), None).unwrap();
    let updated = encode(&spec, &Rows::from([(key.clone(), vec![-0.125; 64])])).unwrap();
    let preview = process(root, job("pick"), Some(updated)).unwrap();
    process(root, query(), None).unwrap();
    process(
        root,
        Job {
            session: Some(preview["token"].as_str().unwrap().into()),
            keys: Some(vec![key.clone()]),
            ..job("confirm")
        },
        None,
    )
    .unwrap();
    assert!(CACHE.lock().unwrap().is_none());
    assert_eq!(process(root, query(), None).unwrap()[0][1], -1.0);
    fs::write(&active, b"corrupt").unwrap();
    assert!(process(root, query(), None).is_err());
    spec.recipe = 2;
    assert!(decode(&encode(&spec, &rows).unwrap()).is_err());
}

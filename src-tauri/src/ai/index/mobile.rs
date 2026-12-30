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
#[tauri::command(async)]
pub(crate) fn mobile_index(window: WebviewWindow, job: Job) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("window".into());
    }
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

fn process(root: &Path, job: Job, incoming: Option<Vec<u8>>) -> Result<Value, String> {
    let pending = root.join("preview.rvi");
    let active = root.join("active.rvi");
    match job.op.as_str() {
        "query" | "similar" => return run(&root, job),
        "cancel" => {
            if pending.exists()
                && job.session.as_deref()
                    == Some(&digest(&fs::read(&pending).map_err(|_| "index")?))
            {
                fs::remove_file(pending).map_err(|_| "index")?;
            }
            return Ok(Value::Null);
        }
        "pick" | "confirm" | "inspect" => (),
        _ => return Err("params".into()),
    }
    let bytes = if job.op == "pick" {
        incoming.ok_or("index")?
    } else {
        let path = if job.op == "confirm" {
            &pending
        } else {
            &active
        };
        if !path.exists() {
            return Err("missing".into());
        }
        fs::read(path).map_err(|_| "index")?
    };
    if bytes.len() as u64 > CAP {
        return Err("large".into());
    }
    if bytes.len() < 8 || u32::from_le_bytes(bytes[4..8].try_into().unwrap()) > 8 * 1024 * 1024 {
        return Err("index".into());
    }
    let token = digest(&bytes);
    let (spec, rows) = decode(&bytes)?;
    let want = job.spec.ok_or("params")?;
    if spec.base != want.base || spec.model != want.model || spec.dim != want.dim {
        return Err("mismatch".into());
    }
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
    if job.op == "pick" {
        let mut tmp = tempfile::NamedTempFile::new_in(&root).map_err(|_| "space")?;
        tmp.write_all(&bytes).map_err(|_| "space")?;
        tmp.as_file().sync_all().map_err(|_| "space")?;
        tmp.persist(&pending).map_err(|_| "space")?;
    } else if job.op == "confirm" {
        if job.session.as_ref() != Some(&token)
            || !job
                .keys
                .unwrap_or_default()
                .iter()
                .any(|k| rows.contains_key(k))
        {
            return Err("stale".into());
        }
        fs::rename(pending, active).map_err(|_| "space")?;
        return Ok(Value::Null);
    }
    Ok(json!({"spec":spec,"keys":rows.into_keys().collect::<Vec<_>>(),"token":token}))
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
            keys: Some(vec![key]),
            ..job("confirm")
        },
        None,
    )
    .unwrap();
    assert_eq!(fs::read(&active).unwrap(), bytes);
    spec.recipe = 2;
    assert!(decode(&encode(&spec, &rows).unwrap()).is_err());
}

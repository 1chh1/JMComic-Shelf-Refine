use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use eyre::{eyre, WrapErr};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tokio::sync::Semaphore;
use tracing::instrument;

use crate::{
    config::Config,
    downloader::{download_task::DownloadTask, download_task_state::DownloadTaskState},
    events::DownloadEvent,
    extensions::EyreReportToMessage,
    types::Comic,
};

/// 任务记录文件名（放在应用数据目录下）
const TASKS_FILE_NAME: &str = "下载任务.json";

/// 持久化的下载任务记录
/// - 只记录没下完的任务，重启后恢复成暂停状态，由用户手动开始
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTaskRecord {
    pub chapter_id: i64,
    pub comic_id: i64,
    pub comic_title: String,
    pub chapter_title: String,
    pub state: DownloadTaskState,
    pub downloaded_img_count: u32,
    pub total_img_count: u32,
    /// 漫画下载目录：恢复时从这里读 元数据.json 重建 Comic
    pub comic_download_dir: PathBuf,
    pub updated_at: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<crate::types::DownloadFormat>,
}

fn recovery_state(state: DownloadTaskState, mobile: bool) -> DownloadTaskState {
    if mobile && state == DownloadTaskState::Failed {
        DownloadTaskState::Failed
    } else {
        DownloadTaskState::Paused
    }
}

// Compare and change under the same watch lock. Delayed UI taps cannot revive completed jobs.
pub(super) fn transition(
    sender: &tokio::sync::watch::Sender<DownloadTaskState>,
    next: DownloadTaskState,
) -> bool {
    use DownloadTaskState::*;
    sender.send_if_modified(|current| {
        if !matches!(
            (*current, next),
            (Pending | Downloading, Paused) | (Paused | Failed, Pending) | (Pending, Downloading)
        ) {
            return false;
        }
        *current = next;
        true
    })
}

/// 没下完的任务才需要恢复
fn is_unfinished(state: DownloadTaskState) -> bool {
    !matches!(state, DownloadTaskState::Completed)
}

pub struct DownloadManager {
    pub app: AppHandle,
    // Public download requests must not inherit a switched account's session.
    #[cfg(mobile)]
    pub guest: crate::jm_client::JmClient,
    pub chapter_sem: Arc<Semaphore>,
    pub img_sem: Arc<Semaphore>,
    pub byte_per_sec: Arc<AtomicU64>,
    pub download_tasks: RwLock<HashMap<i64, Arc<DownloadTask>>>,
}

impl DownloadManager {
    pub fn new(app: &AppHandle) -> Self {
        let (chapter_concurrency, img_concurrency) = {
            let config = app.state::<RwLock<Config>>();
            let config = config.read();
            (config.chapter_concurrency, config.img_concurrency)
        };

        let manager = DownloadManager {
            app: app.clone(),
            #[cfg(mobile)]
            guest: crate::jm_client::JmClient::new(app.clone()),
            chapter_sem: Arc::new(Semaphore::new(chapter_concurrency)),
            img_sem: Arc::new(Semaphore::new(img_concurrency)),
            byte_per_sec: Arc::new(AtomicU64::new(0)),
            download_tasks: RwLock::new(HashMap::new()),
        };

        tauri::async_runtime::spawn(Self::emit_download_speed_loop(
            manager.app.clone(),
            manager.byte_per_sec.clone(),
        ));

        manager
    }

    /// 批量创建下载任务：逐话走单个创建那一套逻辑，失败只记日志（批量版不向上返回 Result）
    /// - 写盘放在循环外，避免一话写一次
    #[instrument(
        level = "error",
        skip_all,
        fields(comic_id = comic.id, comic_title = comic.name)
    )]
    pub fn create_download_tasks(&self, mut comic: Comic, chapter_ids: &[i64]) {
        if let Err(err) = comic.ensure_download_dir_fields(&self.app) {
            let err_title = "批量创建下载任务失败";
            let message = err.to_message();
            tracing::error!(err_title, message);
            return;
        }

        for chapter_id in chapter_ids {
            let span = tracing::error_span!("create_download_task", chapter_id = chapter_id);
            let _enter = span.enter();

            if let Err(err) = self.create_download_task_inner(comic.clone(), *chapter_id) {
                let err_title = "章节ID对应的下载任务创建失败";
                let message = err.to_message();
                tracing::error!(err_title, message);
            }
        }

        self.save_tasks();
    }

    #[cfg(any(target_os = "android", test))]
    pub fn enqueue_mobile(&self, comic: Comic, ids: &[i64]) -> eyre::Result<()> {
        for &id in ids {
            self.create_download_task_inner(comic.clone(), id)?;
        }
        self.save_tasks_inner()
            .wrap_err("任务已创建，但无法保存队列，请检查剩余空间")
    }

    async fn emit_download_speed_loop(app: AppHandle, byte_per_sec: Arc<AtomicU64>) {
        let mut interval = tokio::time::interval(Duration::from_secs(1));

        loop {
            interval.tick().await;
            let byte_per_sec = byte_per_sec.swap(0, Ordering::Relaxed);
            #[allow(clippy::cast_precision_loss)]
            let mega_byte_per_sec = byte_per_sec as f64 / 1024.0 / 1024.0;
            let speed = format!("{mega_byte_per_sec:.2}MB/s");
            let _ = DownloadEvent::Speed { speed }.emit(&app);
        }
    }

    /// 建单个下载任务但不写盘：单个创建建完就写，批量创建攒到循环外写一次
    fn create_download_task_inner(&self, comic: Comic, chapter_id: i64) -> eyre::Result<()> {
        use DownloadTaskState::{Downloading, Paused, Pending};

        let comic_title = comic.name.clone();
        let mut tasks = self.download_tasks.write();

        if let Some(task) = tasks.get(&chapter_id) {
            let state = *task.state_sender.borrow();
            if matches!(state, Pending | Downloading | Paused) {
                return Err(eyre!("章节ID为`{chapter_id}`的下载任务已存在"));
            }
        }

        if let Some(task) = tasks.remove(&chapter_id) {
            if let Err(err) = task
                .delete_sender
                .send(false)
                .wrap_err(format!("章节ID为`{chapter_id}`的旧下载任务删除失败"))
            {
                let err_title =
                    format!("`{comic_title}`的章节ID为`{chapter_id}`的下载任务替换失败");
                let message = err.to_message();
                tracing::error!(err_title, message);
            }
        }

        let task = DownloadTask::new(self.app.clone(), comic, chapter_id)
            .wrap_err("DownloadTask创建失败")?;

        tasks.insert(chapter_id, task);

        Ok(())
    }

    #[instrument(
        level = "error",
        skip_all,
        fields(
            comic_id = comic.id,
            comic_title = comic.name,
            chapter_id = chapter_id
        )
    )]
    pub fn create_download_task(&self, comic: Comic, chapter_id: i64) -> eyre::Result<()> {
        self.create_download_task_inner(comic, chapter_id)?;

        self.save_tasks();

        Ok(())
    }

    #[instrument(level = "error", skip_all, fields(chapter_id = chapter_id))]
    pub fn pause_download_task(&self, chapter_id: i64) -> eyre::Result<()> {
        let Some(task) = self.download_tasks.read().get(&chapter_id).cloned() else {
            return Err(eyre!("未找到章节ID为`{chapter_id}`的下载任务"));
        };
        if !transition(&task.state_sender, DownloadTaskState::Paused) {
            return Err(eyre!("任务状态已变化，请刷新"));
        }
        self.save_tasks_inner()
            .wrap_err("无法保存任务状态，请检查剩余空间")?;
        Ok(())
    }

    #[instrument(level = "error", skip_all, fields(chapter_id = chapter_id))]
    pub fn resume_download_task(&self, chapter_id: i64) -> eyre::Result<()> {
        let Some(task) = self.download_tasks.read().get(&chapter_id).cloned() else {
            return Err(eyre!("未找到章节ID为`{chapter_id}`的下载任务"));
        };
        if !transition(&task.state_sender, DownloadTaskState::Pending) {
            return Err(eyre!("任务状态已变化，请刷新"));
        }
        self.save_tasks_inner()
            .wrap_err("无法保存任务状态，请检查剩余空间")?;
        Ok(())
    }

    /// 删除下载任务
    /// - delete_files 为 true 时，连这一话已下载的文件夹（临时目录 + 正式目录）一起删掉
    #[instrument(level = "error", skip_all, fields(chapter_id = chapter_id))]
    pub fn delete_download_task(&self, chapter_id: i64, delete_files: bool) -> eyre::Result<()> {
        if cfg!(mobile) && delete_files {
            return Err(eyre!("请从本地漫画管理文件"));
        }
        let task = {
            let mut tasks = self.download_tasks.write();
            let Some(task) = tasks.remove(&chapter_id) else {
                return Err(eyre!("未找到章节ID为 `{chapter_id}` 的下载任务"));
            };
            task
        };

        #[cfg(mobile)]
        {
            task.cancelled.store(true, Ordering::Release);
            task.delete_sender.send_replace(false);
            let _ = DownloadEvent::TaskDelete { chapter_id }.emit(&self.app);
        }
        #[cfg(desktop)]
        task.delete_sender
            .send(delete_files)
            .wrap_err(format!("通知章节ID为 `{chapter_id}` 的下载任务删除失败"))?;

        self.save_tasks_inner()
            .wrap_err("清除记录未能写入，请检查剩余空间")?;

        Ok(())
    }

    /// 退出软件前调用：把所有没结束的任务标记为暂停，并写进任务记录
    pub fn pause_all_tasks(&self) {
        let tasks: Vec<Arc<DownloadTask>> = self.download_tasks.read().values().cloned().collect();

        for task in tasks {
            let state = *task.state_sender.borrow();
            if matches!(
                state,
                DownloadTaskState::Pending | DownloadTaskState::Downloading
            ) {
                task.set_state(DownloadTaskState::Paused);
            }
        }

        self.save_tasks();
    }

    fn tasks_file_path(&self) -> eyre::Result<PathBuf> {
        Ok(self.app.path().app_data_dir()?.join(TASKS_FILE_NAME))
    }

    /// 把没下完的任务写到磁盘
    pub fn save_tasks(&self) {
        if let Err(err) = self.save_tasks_inner() {
            tracing::error!(message = %err, "保存下载任务记录失败");
        }
    }

    fn save_tasks_inner(&self) -> eyre::Result<()> {
        static SAVING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        let _guard = SAVING.lock();
        let records: Vec<DownloadTaskRecord> = {
            let tasks = self.download_tasks.read();
            tasks
                .values()
                .filter(|task| is_unfinished(*task.state_sender.borrow()))
                .map(|task| DownloadTaskRecord {
                    chapter_id: task.chapter_info.chapter_id,
                    comic_id: task.comic.id,
                    comic_title: task.comic.name.clone(),
                    chapter_title: task.chapter_info.chapter_title.clone(),
                    state: *task.state_sender.borrow(),
                    downloaded_img_count: task.downloaded_img_count.load(Ordering::Relaxed),
                    total_img_count: task.total_img_count.load(Ordering::Relaxed),
                    comic_download_dir: task.comic.comic_download_dir.clone().unwrap_or_default(),
                    format: cfg!(mobile).then_some(task.format),
                    reason: task.reason.lock().clone(),
                    updated_at: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_secs())
                        .unwrap_or_default(),
                })
                .collect()
        };

        let tasks_file = self.tasks_file_path()?;
        let json = serde_json::to_string_pretty(&records)?;
        #[cfg(mobile)]
        crate::mobile_resources::atomic(&tasks_file, json.as_bytes())?;
        #[cfg(desktop)]
        std::fs::write(&tasks_file, json)
            .wrap_err(format!("写入 {} 失败", tasks_file.display()))?;

        Ok(())
    }

    /// 启动时恢复上次没下完的任务：一律恢复成暂停状态，由用户手动继续
    pub fn restore_tasks(&self) {
        if let Err(err) = self.restore_tasks_inner() {
            tracing::error!(message = %err, "恢复下载任务失败");
        }
    }

    fn restore_tasks_inner(&self) -> eyre::Result<()> {
        let tasks_file = self.tasks_file_path()?;
        if !tasks_file.exists() {
            return Ok(());
        }

        let json = std::fs::read_to_string(&tasks_file)
            .wrap_err(format!("读取 {} 失败", tasks_file.display()))?;
        let records: Vec<DownloadTaskRecord> = match serde_json::from_str(&json) {
            Ok(records) => records,
            Err(err) => {
                tracing::error!(message = %err, "解析下载任务记录失败，已忽略");
                return Ok(());
            }
        };

        let mut restored: Vec<(i64, Arc<DownloadTask>)> = Vec::new();
        for record in records {
            let metadata_path = record.comic_download_dir.join("元数据.json");
            if !metadata_path.exists() {
                // 漫画目录已经被删掉了，这条记录没用了
                continue;
            }

            let comic = match Comic::from_metadata(&metadata_path) {
                Ok(comic) => comic,
                Err(err) => {
                    tracing::error!(
                        message = %err,
                        path = %metadata_path.display(),
                        "恢复下载任务时读取元数据失败，已跳过"
                    );
                    continue;
                }
            };

            let chapter_id = record.chapter_id;
            #[cfg(mobile)]
            let comic = {
                let mut comic = comic;
                if crate::mobile_resources::restore(
                    &self.app,
                    &mut comic,
                    &record.comic_download_dir,
                    record.comic_id,
                    chapter_id,
                )
                .is_err()
                {
                    continue;
                }
                comic
            };
            match DownloadTask::new_with_state(
                self.app.clone(),
                comic,
                chapter_id,
                recovery_state(record.state, cfg!(mobile)),
                record.downloaded_img_count,
                record.total_img_count,
                record.format,
            ) {
                Ok(task) => {
                    *task.reason.lock() = record.reason;
                    restored.push((chapter_id, task));
                }
                Err(err) => {
                    tracing::error!(message = %err, chapter_id, "恢复下载任务失败，已跳过");
                }
            }
        }

        let count = restored.len();
        {
            let mut tasks = self.download_tasks.write();
            for (chapter_id, task) in restored {
                tasks.insert(chapter_id, task);
            }
        }

        if count > 0 {
            tracing::info!(count, "已恢复未完成的下载任务（全部为暂停状态）");
            self.save_tasks();
        }

        Ok(())
    }

    /// 前端挂载后主动同步一次，把恢复出来的任务补进进度列表
    pub fn sync_tasks(&self) {
        let tasks: Vec<Arc<DownloadTask>> = {
            let tasks = self.download_tasks.read();
            tasks.values().cloned().collect()
        };

        tracing::debug!(count = tasks.len(), "同步下载任务到进度列表");

        for task in tasks {
            task.emit_download_task_create_event();
            task.emit_download_task_update_event();
        }
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use DownloadTaskState::*;
    #[test]
    fn pause_resume_retry_and_stale_events() {
        let (tx, _rx) = tokio::sync::watch::channel(Pending);
        assert!(transition(&tx, Paused));
        assert!(!transition(&tx, Downloading));
        assert!(transition(&tx, Pending));
        assert!(transition(&tx, Downloading));
        assert!(!transition(&tx, Pending));
        tx.send_replace(Failed);
        assert!(transition(&tx, Pending));
        tx.send_replace(Completed);
        assert!(!transition(&tx, Paused));
        assert!(!transition(&tx, Pending));
        assert!(!is_unfinished(Completed));
    }
    #[test]
    fn legacy_queue_has_no_credentials_and_recovers_suspended() {
        let old = serde_json::json!({"comicId":42,"chapterId":11,"comicTitle":"A","chapterTitle":"B","state":"Downloading","downloadedImgCount":1,"totalImgCount":3,"comicDownloadDir":"JM-42","updatedAt":123});
        let parsed: DownloadTaskRecord = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(recovery_state(parsed.state, true), Paused);
        assert_eq!(recovery_state(Failed, true), Failed);
        assert_eq!(serde_json::to_value(parsed).unwrap(), old);
    }
}

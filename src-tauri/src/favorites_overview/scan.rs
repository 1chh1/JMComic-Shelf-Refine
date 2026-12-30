//! Read-only overview scan. Network pages are staged in memory until the account and
//! first-page anchors pass. No other folder, profile or application data is committed here.
use super::*;
use tauri::Emitter;

const SEGMENT: usize = 10;
const ATTEMPTS: usize = 3;

trait Source {
    async fn page(&self, folder: i64, page: usize) -> eyre::Result<GetFavoriteRespData>;
    async fn verify(&self) -> bool;
    fn progress(&self, _progress: Progress) {}
}

struct Remote<'a> {
    app: &'a AppHandle,
    client: &'a JmClient,
    domain: &'a str,
    uid: &'a str,
}
impl Source for Remote<'_> {
    async fn page(&self, folder: i64, page: usize) -> eyre::Result<GetFavoriteRespData> {
        self.client
            .get_verified_favorite_page(self.domain, folder, page as i64)
            .await
    }
    async fn verify(&self) -> bool {
        self.client
            .favorite_line_matches(self.domain, self.uid)
            .await
    }
    fn progress(&self, p: Progress) {
        let _ = self.app.emit_to("main", "overview-sync-progress", p);
    }
}

#[derive(Clone, Serialize)]
struct Progress {
    folder: usize,
    folders: usize,
    page: usize,
    pages: usize,
    segment: usize,
    segments: usize,
    attempt: usize,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub(super) read: usize,
    pub(super) limited: bool,
    retries: usize,
    duplicates: usize,
    missing: usize,
    count_changes: usize,
    total_changes: usize,
    first_issue: Option<Issue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Issue {
    folder: usize,
    page: usize,
    first_count: i64,
    count: i64,
    first_total: usize,
    total: Option<usize>,
    received: usize,
}

#[derive(Default)]
pub(super) struct Scan {
    pub(super) folders: BTreeMap<i64, String>,
    pub(super) comics: BTreeMap<i64, Membership>,
    pub(super) report: Report,
}

struct Folder {
    id: i64,
    number: usize,
    folders: usize,
    total: usize,
    count: i64,
    width: usize,
    pages: usize,
    head: Vec<i64>,
    seen: BTreeSet<i64>,
    unstable: bool,
}
fn page_ids(data: &GetFavoriteRespData) -> eyre::Result<Vec<i64>> {
    data.list
        .iter()
        .map(|book| {
            book.id
                .parse::<i64>()
                .ok()
                .filter(|&id| id > 0)
                .ok_or_else(|| eyre::eyre!("收藏列表包含无效的漫画编号，未更新档案"))
        })
        .collect()
}

fn validate_owner(data: &GetFavoriteRespData, uid: &str) -> eyre::Result<()> {
    ensure!(
        data.folder_list.iter().all(|folder| folder.uid == uid),
        "收藏夹所属账号发生变化，已停止同步，原档案未变"
    );
    Ok(())
}

fn folder_map(data: &GetFavoriteRespData) -> eyre::Result<BTreeMap<i64, String>> {
    let mut folders = BTreeMap::new();
    for f in &data.folder_list {
        let id = f
            .fid
            .parse::<i64>()
            .wrap_err("收藏夹编号无效，未更新档案")?;
        if id > 0 {
            folders.insert(id, f.name.clone());
        }
    }
    Ok(folders)
}

async fn pause(attempt: usize) {
    #[cfg(not(test))]
    tokio::time::sleep(std::time::Duration::from_millis(300 * attempt as u64)).await;
    #[cfg(test)]
    let _ = attempt;
}

impl Folder {
    fn new(
        id: i64,
        number: usize,
        folders: usize,
        first: &GetFavoriteRespData,
    ) -> eyre::Result<Self> {
        let total = first
            .total
            .trim()
            .parse::<usize>()
            .wrap_err("无法读取首页收藏数量，原档案未变")?;
        let head = page_ids(first)?;
        ensure!(
            !head.is_empty() || total == 0,
            "列表 {number} 首页为空，但报告有 {total} 本，未更新档案"
        );
        let width = usize::try_from(first.count)
            .ok()
            .filter(|&n| n > 0 && n <= VISIBILITY_LIMIT)
            .unwrap_or(head.len().max(1));
        let pages = total.min(VISIBILITY_LIMIT).div_ceil(width).max(1);
        let unstable = head.len() != width.min(total) || first.count <= 0 && total > 0;
        Ok(Self {
            id,
            number,
            folders,
            total,
            count: first.count,
            width,
            pages,
            head,
            seen: BTreeSet::new(),
            unstable,
        })
    }

    fn progress(&self, page: usize, attempt: usize) -> Progress {
        Progress {
            folder: self.number,
            folders: self.folders,
            page,
            pages: self.pages,
            segment: page.div_ceil(SEGMENT),
            segments: self.pages.div_ceil(SEGMENT),
            attempt,
        }
    }

    fn observe(&mut self, r: &GetFavoriteRespData, page: usize, report: &mut Report) {
        let total = r.total.trim().parse::<usize>().ok();
        let changed = total != Some(self.total);
        if changed || r.count != self.count {
            report.first_issue.get_or_insert(Issue {
                folder: self.number,
                page,
                first_count: self.count,
                count: r.count,
                first_total: self.total,
                total,
                received: r.list.len(),
            });
        }
        if changed {
            report.total_changes += 1;
            self.unstable = true;
        }
        if r.count != self.count {
            report.count_changes += 1;
        }
    }

    fn append(
        &mut self,
        data: GetFavoriteRespData,
        page: usize,
        scan: &mut Scan,
    ) -> eyre::Result<()> {
        self.observe(&data, page, &mut scan.report);
        let expected = self
            .total
            .saturating_sub((page - 1) * self.width)
            .min(self.width);
        if expected != data.list.len() {
            self.unstable = true;
        }
        let ids = page_ids(&data)?;
        for (id, book) in ids.into_iter().zip(data.list) {
            if !self.seen.insert(id) {
                scan.report.duplicates += 1;
                self.unstable = true;
                continue;
            }
            let item = scan.comics.entry(id).or_insert_with(|| Membership {
                title: book.name,
                author: book.author,
                folders: BTreeSet::new(),
                rank: None,
                confirmed: true,
            });
            if self.id == 0 {
                item.rank = Some(self.seen.len() - 1);
            } else {
                item.folders.insert(self.id);
            }
        }
        Ok(())
    }
}

// First pages are required for page boundaries. An error here can never mean an empty folder.
async fn first_page(
    api: &impl Source,
    uid: &str,
    id: i64,
    number: usize,
    report: &mut Report,
) -> eyre::Result<GetFavoriteRespData> {
    for attempt in 1..=ATTEMPTS {
        if attempt > 1 {
            report.retries += 1;
            pause(attempt - 1).await;
        }
        if let Ok(data) = api.page(id, 1).await {
            validate_owner(&data, uid)?;
            if data
                .total
                .trim()
                .parse::<usize>()
                .is_ok_and(|n| n == 0 || !data.list.is_empty())
            {
                return Ok(data);
            }
        }
    }
    eyre::bail!("列表 {number} 第 1 页连续读取失败，未覆盖原档案");
}

async fn scan_folder(
    api: &impl Source,
    uid: &str,
    mut f: Folder,
    first: GetFavoriteRespData,
    scan: &mut Scan,
) -> eyre::Result<()> {
    api.progress(f.progress(1, 1));
    f.append(first, 1, scan)?;
    let mut stalled = 0;
    let mut retried_total = false;
    'segments: for start in (1..=f.pages).step_by(SEGMENT) {
        if start > 1 {
            ensure!(
                api.verify().await,
                "列表 {} 第 {} 段未能核验登录账号，原档案未变",
                f.number,
                start.div_ceil(SEGMENT)
            );
        }
        let end = (start + SEGMENT - 1).min(f.pages);
        for page in start.max(2)..=end {
            let before = f.seen.len();
            let mut received = None;
            for attempt in 1..=ATTEMPTS {
                api.progress(f.progress(page, attempt));
                if attempt > 1 {
                    scan.report.retries += 1;
                    pause(attempt - 1).await;
                }
                let Ok(data) = api.page(f.id, page).await else {
                    continue;
                };
                validate_owner(&data, uid)?;
                let ids = page_ids(&data)?;
                let no_new = ids.iter().all(|id| f.seen.contains(id));
                // A constant discrepancy on every page must not multiply all subsequent requests.
                let drift = data.total.trim().parse::<usize>().ok() != Some(f.total);
                let retry_total = drift && !retried_total;
                if retry_total {
                    retried_total = true;
                }
                received = Some(data);
                if !no_new && !retry_total {
                    break;
                }
            }
            let returned_page = received.is_some();
            if let Some(data) = received {
                f.append(data, page, scan)?;
            }
            if before == f.seen.len() {
                f.unstable = true;
                stalled += 1;
                scan.report.missing += 1;
                if stalled >= 2 {
                    if returned_page {
                        break 'segments;
                    }
                    eyre::bail!(
                        "列表 {} 第 {}、{} 页重试后仍无有效新数据，原档案未变",
                        f.number,
                        page - 1,
                        page
                    );
                }
            } else {
                stalled = 0;
            }
        }
    }
    // Real insertions, account changes, and a moving first page invalidate the snapshot.
    let latest = first_page(api, uid, f.id, f.number, &mut scan.report).await?;
    ensure!(
        page_ids(&latest)? == f.head,
        "列表 {} 首页漫画已变化，已停止同步，原档案未变",
        f.number
    );
    if f.id == 0 {
        ensure!(
            folder_map(&latest)? == scan.folders,
            "收藏夹目录已变化，原档案未变"
        );
    }
    f.observe(&latest, 1, &mut scan.report);
    scan.report.limited |= f.unstable || f.total >= VISIBILITY_LIMIT || f.seen.len() != f.total;
    Ok(())
}

async fn collect(api: &impl Source, uid: &str) -> eyre::Result<Scan> {
    let mut scan = Scan::default();
    let first = first_page(api, uid, 0, 1, &mut scan.report).await?;
    scan.folders = folder_map(&first)?;
    let ids: Vec<_> = scan.folders.keys().copied().collect();
    let lists = ids.len() + 1;
    let root = Folder::new(0, 1, lists, &first)?;
    let head_ids = root.head.clone();
    let original_total = root.total;
    scan_folder(api, uid, root, first, &mut scan).await?;
    for (index, id) in ids.into_iter().enumerate() {
        let number = index + 2;
        let first = first_page(api, uid, id, number, &mut scan.report).await?;
        let folder = Folder::new(id, number, lists, &first)?;
        scan_folder(api, uid, folder, first, &mut scan).await?;
    }
    if lists > 1 {
        let first = first_page(api, uid, 0, 1, &mut scan.report).await?;
        let head = page_ids(&first)?;
        scan.report.limited |= first.total.trim().parse::<usize>().ok() != Some(original_total);
        ensure!(
            folder_map(&first)? == scan.folders && head == head_ids,
            "同步期间全部收藏或收藏夹目录已变化，未覆盖原档案"
        );
    }
    ensure!(api.verify().await, "同步结束时未能核实登录账号，原档案未变");
    scan.report.limited |= scan.comics.values().any(|m| m.rank.is_none());
    scan.report.read = scan.comics.len();
    Ok(scan)
}

pub(super) async fn download(
    app: &AppHandle,
    client: &JmClient,
    domain: &str,
    uid: &str,
) -> eyre::Result<Scan> {
    collect(
        &Remote {
            app,
            client,
            domain,
            uid,
        },
        uid,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::responses::{ComicInFavoriteRespData, FavoriteFolderRespData};
    use std::cell::{Cell, RefCell};

    fn page(total: usize, count: i64, items: &[i64]) -> GetFavoriteRespData {
        GetFavoriteRespData {
            total: total.to_string(),
            count,
            list: items
                .iter()
                .map(|id| ComicInFavoriteRespData {
                    id: id.to_string(),
                    name: format!("Book {id}"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
    struct Fake<F> {
        fetch: F,
        calls: RefCell<BTreeMap<(i64, usize), usize>>,
        verifies: Cell<usize>,
        valid: bool,
        events: RefCell<Vec<Progress>>,
    }
    fn fake<F: Fn(i64, usize, usize) -> Option<GetFavoriteRespData>>(fetch: F) -> Fake<F> {
        Fake {
            fetch,
            calls: RefCell::new(BTreeMap::new()),
            verifies: Cell::new(0),
            valid: true,
            events: RefCell::new(vec![]),
        }
    }
    impl<F: Fn(i64, usize, usize) -> Option<GetFavoriteRespData>> Source for Fake<F> {
        async fn page(&self, id: i64, p: usize) -> eyre::Result<GetFavoriteRespData> {
            let mut calls = self.calls.borrow_mut();
            let n = calls.entry((id, p)).or_default();
            *n += 1;
            (self.fetch)(id, p, *n).ok_or_else(|| eyre::eyre!("timeout"))
        }
        async fn verify(&self) -> bool {
            self.verifies.set(self.verifies.get() + 1);
            self.valid
        }
        fn progress(&self, p: Progress) {
            self.events.borrow_mut().push(p);
        }
    }
    #[tokio::test]
    async fn short_last_page_may_change_count_without_changing_total() {
        let api = fake(|_, p, _| {
            Some(if p == 1 {
                page(23, 20, &(1..=20).collect::<Vec<_>>())
            } else {
                page(23, 3, &[21, 22, 23])
            })
        });
        let data = collect(&api, "1").await.unwrap();
        assert_eq!(data.report.read, 23);
        assert_eq!(data.report.count_changes, 1);
        assert_eq!(data.report.total_changes, 0);
        assert!(!data.report.limited);
        assert_eq!(data.comics[&23].rank, Some(22));
        assert_eq!(api.calls.borrow()[&(0, 2)], 1);
    }
    #[tokio::test]
    async fn persistent_total_drift_is_limited_and_preserves_old_records() {
        let api = fake(|_, p, _| {
            Some(if p == 1 {
                page(4, 2, &[1, 2])
            } else {
                page(5, 2, &[3, 4])
            })
        });
        let data = collect(&api, "1").await.unwrap();
        assert!(data.report.limited);
        assert_eq!(data.report.total_changes, 1);
        let mut old = AccountSnapshot::default();
        old.comics.insert(99, data.comics[&1].clone());
        let merged = merge_account(
            old,
            AccountSnapshot {
                limited: data.report.limited,
                comics: data.comics,
                ..Default::default()
            },
        );
        assert!(!merged.comics[&99].confirmed);
        assert!(merged.comics[&4].confirmed);
        assert_eq!(merged.comics.len(), 5);
    }
    #[tokio::test]
    async fn timeout_in_second_segment_only_retries_the_affected_page() {
        let api = fake(|_, p, n| {
            if p == 13 && n < 3 {
                None
            } else {
                Some(page(21, 1, &[p as i64]))
            }
        });
        let data = collect(&api, "1").await.unwrap();
        assert!(!data.report.limited);
        assert_eq!(data.report.read, 21);
        assert_eq!(data.report.retries, 2);
        assert_eq!(api.calls.borrow()[&(0, 13)], 3);
        assert_eq!(api.calls.borrow()[&(0, 9)], 1);
        assert_eq!(api.verifies.get(), 3);
        assert_eq!(api.events.borrow().last().unwrap().segment, 3);
    }
    #[tokio::test]
    async fn overlap_keeps_original_rank_and_detects_missing_books() {
        let api = fake(|_, p, _| {
            Some(if p == 1 {
                page(4, 2, &[1, 2])
            } else {
                page(4, 2, &[2, 3])
            })
        });
        let data = collect(&api, "1").await.unwrap();
        assert!(data.report.limited);
        assert_eq!(data.report.duplicates, 1);
        assert_eq!(data.comics[&2].rank, Some(1));
        assert_eq!(data.comics[&3].rank, Some(2));
    }
    #[tokio::test]
    async fn missing_middle_page_is_not_mistaken_for_the_end() {
        for empty in [false, true] {
            let api = fake(|_, p, _| {
                if p == 2 {
                    empty.then(|| page(3, 0, &[]))
                } else {
                    Some(page(3, 1, &[p as i64]))
                }
            });
            let data = collect(&api, "1").await.unwrap();
            assert!(data.report.limited && data.comics.contains_key(&3));
            assert_eq!(data.report.missing, 1);
            assert_eq!(api.calls.borrow()[&(0, 2)], 3);
        }
    }
    #[tokio::test]
    async fn first_page_changes_or_wrong_account_abort_the_whole_scan() {
        let changed =
            fake(|_, p, n| Some(page(2, 1, &[if p == 1 && n > 1 { 99 } else { p as i64 }])));
        assert!(collect(&changed, "1").await.is_err());
        let other = fake(|_, p, _| {
            let mut data = page(2, 1, &[p as i64]);
            if p == 2 {
                data.folder_list.push(FavoriteFolderRespData {
                    uid: "2".into(),
                    fid: "1".into(),
                    ..Default::default()
                })
            }
            Some(data)
        });
        assert!(collect(&other, "1").await.is_err());
        assert_eq!(other.calls.borrow()[&(0, 2)], 1);
        let mut expired = fake(|_, _, _| Some(page(0, 0, &[])));
        expired.valid = false;
        assert!(collect(&expired, "1").await.is_err());
    }
    #[tokio::test]
    async fn independent_folders_keep_associations_and_do_not_inflate_book_count() {
        let api = fake(|folder, p, _| {
            let mut data = if folder == 0 {
                page(3, 3, &[1, 2, 3])
            } else if p == 1 {
                page(3, 2, &[1, 2])
            } else {
                page(3, 1, &[3])
            };
            data.folder_list.push(FavoriteFolderRespData {
                uid: "1".into(),
                fid: "5".into(),
                name: "x".into(),
            });
            Some(data)
        });
        let data = collect(&api, "1").await.unwrap();
        assert_eq!(data.report.read, 3);
        assert_eq!(data.report.duplicates, 0);
        assert!(!data.report.limited);
        assert_eq!(data.report.first_issue.unwrap().folder, 2);
        assert!(data.comics[&3].folders.contains(&5));
    }
    #[tokio::test]
    async fn visibility_limit_stops_at_100_pages_without_retrying_a_consistent_page() {
        let api = fake(|_, p, _| {
            let start = (p as i64 - 1) * 20;
            Some(page(
                2400,
                20,
                &(start + 1..=start + 20).collect::<Vec<_>>(),
            ))
        });
        let data = collect(&api, "1").await.unwrap();
        assert!(data.report.limited);
        assert_eq!(data.report.read, 2000);
        assert_eq!(api.calls.borrow().len(), 100);
        assert_eq!(data.report.retries, 0);
    }
    #[tokio::test]
    async fn persistent_outage_must_not_replace_snapshot() {
        let api = fake(|_, p, _| (p == 1).then(|| page(4, 1, &[1])));
        assert!(collect(&api, "1").await.is_err());
        let api = fake(|_, _, _| Some(page(9, 0, &[])));
        assert!(collect(&api, "1").await.is_err());
    }
}

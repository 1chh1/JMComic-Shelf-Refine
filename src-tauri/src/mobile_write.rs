//! Android's only toggle path. The caller serializes changes and journals before sending.
use crate::responses::GetComicRespData as Book;
use eyre::{ensure, Result};

pub(crate) trait Endpoint {
    async fn identity(&self) -> Result<String>;
    async fn detail(&self, id: i64) -> Result<Book>;
    async fn toggle(&self, id: i64) -> Result<bool>;
}

pub(crate) fn valid_uid(uid: &str) -> bool {
    uid.parse::<u64>()
        .is_ok_and(|v| v > 0 && v.to_string() == uid)
}

pub(crate) fn authorized(
    active: Option<&str>,
    current: Option<&str>,
    target: &str,
    cross: bool,
    want: bool,
) -> bool {
    valid_uid(target) && active == current && if cross { want } else { current == Some(target) }
}

pub(crate) async fn check(api: &impl Endpoint, uid: &str, id: i64) -> Result<Book> {
    ensure!(
        valid_uid(uid) && id > 0 && api.identity().await? == uid,
        "账号或编号不符"
    );
    let book = api.detail(id).await?;
    ensure!(
        book.id == id && api.identity().await? == uid,
        "身份或作品发生变化"
    );
    Ok(book)
}

pub(crate) async fn apply(
    api: &impl Endpoint,
    uid: &str,
    id: i64,
    want: bool,
    journal: impl FnOnce() -> Result<()>,
) -> Result<(Book, bool)> {
    let before = check(api, uid, id).await?;
    if before.is_favorite == want {
        return Ok((before, false));
    }
    journal()?;
    // A transport error can mean success. Only the fresh, verified read decides.
    let result = api.toggle(id).await;
    let after = check(api, uid, id).await?;
    ensure!(
        after.is_favorite == want && result.map_or(true, |v| v == want),
        "收藏结果异常"
    );
    Ok((after, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[derive(Default)]
    struct Server {
        reads: Cell<u8>,
        writes: Cell<u8>,
        saved: Cell<bool>,
        mismatch: u8,
        wrong_book: bool,
        timeout: bool,
        lost: bool,
        missing: bool,
    }
    impl Endpoint for Server {
        async fn identity(&self) -> Result<String> {
            self.reads.set(self.reads.get() + 1);
            Ok(if self.reads.get() == self.mismatch {
                "456"
            } else {
                "123"
            }
            .into())
        }
        async fn detail(&self, id: i64) -> Result<Book> {
            ensure!(!self.missing, "no status");
            Ok(Book {
                id: if self.wrong_book { 1 } else { id },
                is_favorite: self.saved.get(),
                ..Default::default()
            })
        }
        async fn toggle(&self, _: i64) -> Result<bool> {
            self.writes.set(self.writes.get() + 1);
            if !self.lost {
                self.saved.set(!self.saved.get())
            }
            ensure!(!self.timeout, "timeout");
            Ok(self.saved.get())
        }
    }
    #[test]
    fn stale_and_cross_removal_are_denied() {
        let a = Some("123");
        let b = Some("456");
        assert!(!authorized(a, b, "456", true, true));
        assert!(!authorized(a, a, "456", false, true));
        assert!(!authorized(a, a, "456", true, false));
        assert!(!authorized(None, None, "123", false, false));
        assert!(authorized(a, a, "456", true, true));
        assert!(authorized(a, a, "123", false, false));
    }

    #[tokio::test]
    async fn no_toggle_for_wrong_identity_book_or_unknown_state() {
        for api in [
            Server {
                mismatch: 1,
                ..Default::default()
            },
            Server {
                mismatch: 2,
                ..Default::default()
            },
            Server {
                wrong_book: true,
                ..Default::default()
            },
            Server {
                missing: true,
                ..Default::default()
            },
        ] {
            assert!(apply(&api, "123", 88, true, || panic!()).await.is_err());
            assert_eq!(api.writes.get(), 0);
        }
        let api = Server::default();
        for (uid, id) in [("", 88), ("0", 88), ("123", 0), ("456", 88)] {
            assert!(apply(&api, uid, id, true, || panic!()).await.is_err());
        }
        assert_eq!(api.writes.get(), 0);
    }
    #[tokio::test]
    async fn timeout_readback_never_replays() {
        for lost in [true, false] {
            let api = Server {
                timeout: true,
                lost,
                ..Default::default()
            };
            assert_eq!(apply(&api, "123", 88, true, || Ok(())).await.is_ok(), !lost);
            assert_eq!(api.writes.get(), 1);
            assert_eq!(api.reads.get(), 4);
        }
    }
    #[tokio::test]
    async fn journal_failure_stops_before_write_and_repetition_is_safe() {
        let api = Server::default();
        assert!(apply(&api, "123", 88, true, || eyre::bail!("disk full"))
            .await
            .is_err());
        assert_eq!(api.writes.get(), 0);
        for (want, n) in [(true, 1), (true, 1), (false, 2), (false, 2)] {
            let (book, _) = apply(&api, "123", 88, want, || Ok(())).await.unwrap();
            assert_eq!(book.is_favorite, want);
            assert_eq!(api.writes.get(), n);
        }
    }
    #[tokio::test]
    async fn postflight_uid_change_never_confirms() {
        let api = Server {
            mismatch: 4,
            ..Default::default()
        };
        assert!(apply(&api, "123", 88, true, || Ok(())).await.is_err());
        assert_eq!(api.writes.get(), 1);
    }
}

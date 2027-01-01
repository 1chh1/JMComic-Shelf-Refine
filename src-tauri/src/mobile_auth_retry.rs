use eyre::{eyre, Report, Result};
use reqwest::StatusCode;
use std::{future::Future, time::Duration};

fn transient(error: &Report) -> bool {
    if let Some(status) = error.downcast_ref::<StatusCode>() {
        return matches!(status.as_u16(), 408 | 500 | 502 | 503 | 504);
    }
    error.chain().any(|cause| {
        let request = match cause.downcast_ref::<reqwest_middleware::Error>() {
            Some(reqwest_middleware::Error::Reqwest(e)) => Some(e),
            _ => cause.downcast_ref::<reqwest::Error>(),
        };
        request.is_some_and(|e| e.is_connect() || e.is_timeout() || e.is_body())
    })
}

#[derive(Default)]
pub(crate) struct Budget(usize);

impl Budget {
    pub(crate) async fn run<T, F: Future<Output = Result<T>>>(
        &mut self,
        mut request: impl FnMut() -> F,
        progress: impl Fn(usize),
        failure: &'static str,
    ) -> Result<T> {
        loop {
            match request().await {
                Ok(value) => return Ok(value),
                Err(e) if e.downcast_ref::<StatusCode>() == Some(&StatusCode::UNAUTHORIZED) => {
                    return Err(eyre!("服务器未接受登录凭据，请核对账号密码或重新登录"));
                }
                Err(e) if !transient(&e) => return Err(eyre!(failure)),
                Err(_) => {
                    let Some(&delay) = [2, 3].get(self.0) else {
                        return Err(eyre!(
                            "网络或线路暂时不可用，已重试两次，请稍后刷新登录状态"
                        ));
                    };
                    self.0 += 1;
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    progress(self.0 + 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, future::ready};

    #[tokio::test]
    async fn retry_only_temporary_failures_and_share_budget() {
        let mut budget = Budget::default();
        let attempt = Cell::new(1);
        let progress = |n| attempt.set(n);
        for status in [401, 403, 429] {
            let e = Report::msg(StatusCode::from_u16(status).unwrap());
            assert!(!transient(&e));
        }
        assert!(!transient(&eyre!("UID mismatch")));
        let mut login = [Err(Report::msg(StatusCode::BAD_GATEWAY)), Ok(42)].into_iter();
        assert_eq!(
            budget
                .run(|| ready(login.next().unwrap()), progress, "login")
                .await
                .unwrap(),
            42
        );
        assert_eq!(attempt.get(), 2);
        let mut reads = 0;
        let result: Result<()> = budget
            .run(
                || {
                    reads += 1;
                    ready(Err(Report::msg(StatusCode::SERVICE_UNAVAILABLE)))
                },
                progress,
                "profile",
            )
            .await;
        assert!(result.is_err());
        assert_eq!((attempt.get(), reads), (3, 2));
    }
}

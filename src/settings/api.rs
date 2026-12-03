use axum::http::HeaderMap;
use std::sync::{
    atomic::{AtomicIsize, Ordering},
    Arc,
};
pub fn protect(headers: &HeaderMap, token: &str) -> Result<(), &'static str> {
    if headers
        .get("x-researchops-csrf")
        .and_then(|v| v.to_str().ok())
        != Some(token)
    {
        return Err("csrf_token_required");
    }
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !(host.starts_with("127.0.0.1:")
        || host.starts_with("localhost:")
        || host.starts_with("[::1]:"))
    {
        return Err("invalid_local_host");
    }
    if let Some(origin) = headers.get("origin") {
        if origin.to_str().ok() != Some(format!("http://{host}").as_str()) {
            return Err("origin_mismatch");
        }
    }
    Ok(())
}
#[derive(Clone, Default)]
pub struct Activity(Arc<AtomicIsize>);
pub struct ActivityLease {
    state: Arc<AtomicIsize>,
    change: bool,
}
impl Activity {
    pub fn change(&self) -> anyhow::Result<ActivityLease> {
        self.0
            .compare_exchange(0, -1, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| anyhow::anyhow!("wait for active execution or settings change"))?;
        Ok(ActivityLease {
            state: self.0.clone(),
            change: true,
        })
    }
    pub fn run(&self) -> anyhow::Result<ActivityLease> {
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                if n >= 0 {
                    n.checked_add(1)
                } else {
                    None
                }
            })
            .map_err(|_| anyhow::anyhow!("settings change in progress"))?;
        Ok(ActivityLease {
            state: self.0.clone(),
            change: false,
        })
    }
}
impl Drop for ActivityLease {
    fn drop(&mut self) {
        if self.change {
            self.state.store(0, Ordering::SeqCst)
        } else {
            self.state.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

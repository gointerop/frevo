// Written for Frevo (server.params.010); no upstream Java is translated. The behaviour
// reproduced is Tomcat 10.1's swallowing of an unread request body after the answer
// (`Http11InputBuffer.endRequest`, `IdentityInputFilter.end`, `maxSwallowSize`), observed
// through record `server.params.005-f`.

//! Swallowing a request body the container did not read (server.params.010).

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use axum::body::{Body, HttpBody};

/// Tomcat's `maxSwallowSize` default: the most that is discarded from an unread body.
pub const MAX_SWALLOW_SIZE: usize = 2 * 1024 * 1024;

/// How long the swallow waits for the client's next bytes before it gives up. Frevo's own;
/// Tomcat's connection timeout is not recorded (`DEBT-0044`).
pub const SWALLOW_IDLE: Duration = Duration::from_secs(10);

/// Reads and discards a body: until it ends or errors, until more than [`MAX_SWALLOW_SIZE`]
/// bytes were discarded (counted from zero), or until [`SWALLOW_IDLE`] passes without a frame.
pub async fn swallow(body: Body) {
    let body = std::sync::Mutex::new(body);
    swallow_with(
        || {
            std::future::poll_fn(|cx| {
                let mut body = body
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match Pin::new(&mut *body).poll_frame(cx) {
                    Poll::Pending => Poll::Pending,
                    Poll::Ready(Some(Ok(frame))) => {
                        Poll::Ready(Some(frame.data_ref().map_or(0, |d| d.len())))
                    }
                    Poll::Ready(_) => Poll::Ready(None),
                }
            })
        },
        MAX_SWALLOW_SIZE,
        SWALLOW_IDLE,
    )
    .await;
}

/// The loop of [`swallow`] over `next`, which yields the size of the next frame, or `None` at
/// the end or an error.
pub async fn swallow_with<F, Fut>(mut next: F, bound: usize, idle: Duration)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<usize>>,
{
    let mut discarded = 0usize;
    while discarded <= bound {
        match tokio::time::timeout(idle, next()).await {
            Ok(Some(n)) => discarded += n,
            _ => return,
        }
    }
}

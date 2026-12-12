//! The HTTP client gpui's `img()` loads Station images through. It reuses the `reqwest`
//! (rustls) stack the core already ships, so the app has one TLS stack.

use std::sync::Arc;

use futures::future::BoxFuture;
use http_client::http::{HeaderValue, Request, Response};
use http_client::{AsyncBody, HttpClient, RequestTimeout, Url};
use tokio::runtime::Handle;

pub struct ReqwestClient {
    client: reqwest::Client,
    rt: Handle,
}

impl ReqwestClient {
    pub fn new(rt: Handle) -> Arc<Self> {
        Arc::new(Self {
            client: reqwest::Client::new(),
            rt,
        })
    }
}

impl HttpClient for ReqwestClient {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        req: Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let (client, rt) = (self.client.clone(), self.rt.clone());
        // reqwest needs tokio's reactor, gpui's executor has none: run it on the core's
        // runtime and await the join handle, which wakes any executor.
        let task = rt.spawn(async move {
            // Images are plain GETs: a request body is not forwarded.
            let (parts, _body) = req.into_parts();
            let mut request = client.request(parts.method, parts.uri.to_string());
            request = request.headers(parts.headers);
            if let Some(RequestTimeout(timeout)) = parts.extensions.get::<RequestTimeout>() {
                request = request.timeout(*timeout);
            }
            let response = request.send().await?;
            let mut out = Response::builder().status(response.status());
            for (name, value) in response.headers() {
                out = out.header(name, value);
            }
            let bytes = response.bytes().await?;
            Ok::<_, anyhow::Error>(out.body(AsyncBody::from_bytes(bytes))?)
        });
        Box::pin(async move { task.await? })
    }
}

#[cfg(test)]
mod tests {
    use futures::AsyncReadExt;
    use http_client::{AsyncBody, HttpClient};
    use somafm_core::test_support::{Stub, routes};

    use super::ReqwestClient;

    #[test]
    fn fetches_image_bytes_and_reports_a_bad_status() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let stub = rt.block_on(Stub::start(|_| routes(&[("/a.png", 200, b"pixels")])));
        let client = ReqwestClient::new(rt.handle().clone());

        // The caller's executor has no tokio reactor, as with gpui's.
        let mut ok = futures::executor::block_on(client.get(
            &stub.url("/a.png"),
            AsyncBody::default(),
            true,
        ))
        .unwrap();
        let mut body = Vec::new();
        futures::executor::block_on(ok.body_mut().read_to_end(&mut body)).unwrap();
        assert_eq!(body, b"pixels");

        let missing = futures::executor::block_on(client.get(
            &stub.url("/nope.png"),
            AsyncBody::default(),
            true,
        ))
        .unwrap();
        assert_eq!(missing.status(), 404);
    }
}

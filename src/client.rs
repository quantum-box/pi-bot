use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::contract::{InboxItem, InboxSummary, Monitor, MonitorOptions, Page, Registration};

const MONITORS: &[&str] = &["v1", "agent", "linear-monitors"];
const INBOX: &[&str] = &["v1", "agent", "inbox"];

pub struct TachyonClient {
    http: Client,
    base_url: Url,
}

impl TachyonClient {
    pub fn new(base_url: &str, tenant: &str, token: &str) -> Result<Self> {
        let base_url =
            Url::parse(base_url).map_err(|_| anyhow::anyhow!("invalid Tachyon API URL"))?;
        let loopback = matches!(base_url.host_str(), Some("127.0.0.1" | "[::1]"));
        ensure!(
            base_url.has_host()
                && (base_url.scheme() == "https" || (base_url.scheme() == "http" && loopback))
                && base_url.username().is_empty()
                && base_url.password().is_none()
                && base_url.query().is_none()
                && base_url.fragment().is_none(),
            "use an HTTPS Tachyon API URL without credentials, query, or fragment"
        );
        ensure!(!tenant.trim().is_empty(), "Tachyon tenant ID is empty");
        ensure!(
            !token.is_empty() && !token.chars().any(char::is_whitespace),
            "invalid TACHYON_AUTH_TOKEN"
        );
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-operator-id",
            HeaderValue::from_str(tenant).context("invalid tenant ID")?,
        );
        let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))
            .context("invalid TACHYON_AUTH_TOKEN")?;
        auth.set_sensitive(true);
        headers.insert(AUTHORIZATION, auth);
        let mut builder = Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(30));
        if loopback {
            builder = builder.no_proxy();
        }
        Ok(Self {
            http: builder.build()?,
            base_url,
        })
    }

    pub async fn options(&self) -> Result<MonitorOptions> {
        self.fetch(
            self.http.get(self.url(MONITORS, &["options"])),
            "Load monitor options",
        )
        .await
    }

    pub async fn monitors(&self, cursor: Option<&str>) -> Result<Page<Monitor>> {
        self.page(MONITORS, cursor, "List monitors").await
    }

    pub async fn register(&self, registration: &Registration) -> Result<Monitor> {
        let monitor: Monitor = self
            .fetch(
                self.http.post(self.url(MONITORS, &[])).json(registration),
                "Register monitor",
            )
            .await?;
        ensure!(
            !monitor.id.trim().is_empty(),
            "Tachyon returned a monitor without an ID"
        );
        Ok(monitor)
    }

    pub async fn stop(&self, id: &str) -> Result<Monitor> {
        let monitor: Monitor = self
            .fetch(
                self.http.post(self.url(MONITORS, &[id, "stop"])),
                "Stop monitor",
            )
            .await?;
        ensure!(
            monitor.id == id && !monitor.active,
            "Tachyon did not confirm this monitor stopped"
        );
        Ok(monitor)
    }

    pub async fn inbox(&self, cursor: Option<&str>) -> Result<Page<InboxSummary>> {
        self.page(INBOX, cursor, "List inbox").await
    }

    pub async fn inbox_item(&self, id: &str) -> Result<InboxItem> {
        let entry: InboxItem = self
            .fetch(self.http.get(self.url(INBOX, &[id])), "Read inbox item")
            .await?;
        ensure!(
            entry.item.id == id,
            "Tachyon returned a different inbox item"
        );
        Ok(entry)
    }

    async fn page<T: DeserializeOwned>(
        &self,
        route: &[&str],
        cursor: Option<&str>,
        action: &str,
    ) -> Result<Page<T>> {
        let mut url = self.url(route, &[]);
        if let Some(cursor) = cursor {
            url.query_pairs_mut().append_pair("cursor", cursor);
        }
        self.fetch(self.http.get(url), action).await
    }

    fn url(&self, route: &[&str], suffix: &[&str]) -> Url {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .expect("validated API URL has path segments")
            .pop_if_empty()
            .extend(route.iter().chain(suffix).copied());
        url
    }

    async fn fetch<T: DeserializeOwned>(&self, request: RequestBuilder, action: &str) -> Result<T> {
        let response = request
            .send()
            .await
            .map_err(|_| anyhow::anyhow!("{action}: could not get a response from Tachyon"))?;
        let status = response.status();
        if !status.is_success() {
            let explanation = match status {
                StatusCode::UNAUTHORIZED => "sign in to Tachyon again",
                StatusCode::FORBIDDEN => "access denied or preview unavailable for this tenant",
                StatusCode::NOT_FOUND => "resource or preview API unavailable",
                StatusCode::CONFLICT => "the selection conflicts with current Tachyon state",
                _ => "request rejected by Tachyon",
            };
            bail!("{action}: {explanation} (HTTP {})", status.as_u16());
        }
        response
            .json()
            .await
            .map_err(|_| anyhow::anyhow!("{action}: invalid response from Tachyon"))
    }
}

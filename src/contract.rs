use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, ValueEnum)]
pub enum PreviewEngine {
    #[serde(rename = "pi_rs_preview")]
    PiRsPreview,
}

#[derive(Serialize)]
pub struct Registration {
    pub bot_id: String,
    pub bot_version: String,
    pub connection_id: String,
    pub team_id: String,
    pub engine: PreviewEngine,
}

#[derive(Deserialize)]
pub struct MonitorOptions {
    pub preview_available: bool,
    pub bots: Vec<PublishedBot>,
    pub connections: Vec<LinearConnection>,
}

#[derive(Deserialize)]
pub struct PublishedBot {
    pub id: String,
    pub name: String,
    pub version: String,
}

#[derive(Deserialize)]
pub struct LinearConnection {
    pub id: String,
    pub name: String,
    pub teams: Vec<LinearTeam>,
}

#[derive(Deserialize)]
pub struct LinearTeam {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
pub struct Monitor {
    pub id: String,
    pub active: bool,
    pub engine: Option<String>,
    pub stop_reason: Option<StopReason>,
}

#[derive(Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Pending,
    Completed,
    Stopped,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize)]
pub struct IssueRef {
    pub identifier: String,
    pub url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    StoppedByUser,
    ConnectionRevoked,
    ReconnectRequired,
    IssueNotVisible,
    PermissionRevoked,
    BudgetExhausted,
    PreviewDisabled,
    GoalBlocked,
    ReviewFailed,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize)]
pub struct InboxSummary {
    pub id: String,
    pub status: ReviewStatus,
    pub source: Option<IssueRef>,
    pub stop_reason: Option<StopReason>,
}

#[derive(Deserialize)]
pub struct InboxItem {
    #[serde(flatten)]
    pub item: InboxSummary,
    pub review: Option<Review>,
}

#[derive(Deserialize)]
pub struct Review {
    pub summary: String,
    pub missing_information: Vec<String>,
    pub suggested_next_steps: Vec<String>,
}

use reqwest::Url;

use crate::contract::{
    InboxItem, InboxSummary, Monitor, MonitorOptions, Page, ReviewStatus, StopReason,
};

pub fn options(options: MonitorOptions) {
    if options.preview_available {
        println!("pi-rs Preview is available. Select it explicitly when registering a monitor.");
    } else {
        println!("Monitor registration is unavailable for this tenant.");
    }
    println!("Published Bot versions:");
    for bot in options.bots {
        println!(
            "  {} ({}, version {})",
            line(&bot.name),
            line(&bot.id),
            line(&bot.version)
        );
    }
    println!("Linear connections and teams:");
    for connection in options.connections {
        println!("  {} ({})", line(&connection.name), line(&connection.id));
        for team in connection.teams {
            println!("    {} ({})", line(&team.name), line(&team.id));
        }
    }
}

pub fn monitor(monitor: Monitor) {
    let state = if monitor.active { "Active" } else { "Stopped" };
    let engine = match monitor.engine.as_deref() {
        Some("pi_rs_preview") => " (pi-rs Preview)",
        Some("current") => " (Current)",
        _ => "",
    };
    println!("{}: {state}{engine}", line(&monitor.id));
    if !monitor.active
        && let Some(reason) = monitor.stop_reason
    {
        println!("Reason: {}", stop_reason(reason));
    }
}

pub fn page<T>(page: Page<T>, empty: &str, show: impl Fn(T)) {
    if page.items.is_empty() {
        println!("{empty}");
    }
    for item in page.items {
        show(item);
    }
    if let Some(cursor) = page.next_cursor {
        println!("Next cursor: {}", line(&cursor));
    }
}

pub fn inbox_summary(item: InboxSummary) {
    let status = match item.status {
        ReviewStatus::Pending => "Pending",
        ReviewStatus::Completed => "Completed",
        ReviewStatus::Stopped => "Stopped",
        ReviewStatus::Unknown => "Status unavailable",
    };
    println!("{}: {status}", line(&item.id));
    match item.status {
        ReviewStatus::Completed => {
            if let Some(source) = item.source {
                println!("  Source issue: {}", line(&source.identifier));
                if let Some(url) = source.url.as_deref().and_then(linear_issue_url) {
                    println!("  {url}");
                }
            }
        }
        ReviewStatus::Stopped => {
            let reason = item.stop_reason.unwrap_or(StopReason::Unknown);
            println!("  Reason: {}", stop_reason(reason));
        }
        _ => {}
    }
}

pub fn inbox_item(detail: InboxItem) {
    let completed = matches!(detail.item.status, ReviewStatus::Completed);
    inbox_summary(detail.item);
    if completed {
        if let Some(review) = detail.review {
            println!("Summary: {}", terminal_text(&review.summary, true));
            print_items("Missing information", &review.missing_information);
            print_items("Suggested next steps", &review.suggested_next_steps);
        } else {
            println!("Review details are unavailable.");
        }
    }
}

fn print_items(label: &str, items: &[String]) {
    println!("{label}:");
    if items.is_empty() {
        println!("  (none)");
    }
    for item in items {
        println!("  - {}", line(item));
    }
}

fn stop_reason(reason: StopReason) -> &'static str {
    match reason {
        StopReason::StoppedByUser => "Stopped by request.",
        StopReason::ConnectionRevoked | StopReason::ReconnectRequired => {
            "Reconnect the Linear account in Tachyon."
        }
        StopReason::IssueNotVisible => "The Linear issue is no longer accessible.",
        StopReason::PermissionRevoked => "Access to this review was revoked.",
        StopReason::BudgetExhausted => "The run reached its budget limit.",
        StopReason::PreviewDisabled => "The pi-rs preview was disabled.",
        StopReason::GoalBlocked => {
            "The review stopped in Tachyon without finishing. It will not be retried."
        }
        StopReason::ReviewFailed => "The review failed in Tachyon. It will not be retried.",
        StopReason::Unknown => "Tachyon did not provide a recognized stop reason.",
    }
}

fn linear_issue_url(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    let mut path = url.path_segments()?;
    let workspace = path.next()?;
    let resource = path.next()?;
    let issue = path.next()?;
    (url.scheme() == "https"
        && url.host_str() == Some("linear.app")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && !workspace.is_empty()
        && resource == "issue"
        && !issue.is_empty())
    .then_some(url)
}

fn line(value: &str) -> String {
    terminal_text(value, false)
}

fn terminal_text(value: &str, multiline: bool) -> String {
    let mut text = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_control() && !(multiline && ch == '\n') {
            text.extend(ch.escape_default());
        } else {
            text.push(ch);
        }
    }
    text
}

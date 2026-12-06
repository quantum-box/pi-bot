use std::process::{Command, Output};

use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MONITORS: &str = "/v1/agent/linear-monitors";
const INBOX: &str = "/v1/agent/inbox";
const OPTIONS: &str = include_str!("fixtures/monitor-options.json");
const COMPLETED: &str = include_str!("fixtures/inbox-completed.json");
const REVOKED: &str = include_str!("fixtures/inbox-revoked.json");

async fn pi_bot(server: &MockServer, args: &[&str]) -> Output {
    let api_url = server.uri();
    let args: Vec<String> = args.iter().map(|argument| (*argument).to_owned()).collect();
    tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_pi-bot"))
            .env("TACHYON_API_URL", api_url)
            .env("TACHYON_TENANT_ID", "tenant-preview")
            .env("TACHYON_AUTH_TOKEN", "fixture-token")
            .args(args)
            .output()
            .expect("run Pi Bot")
    })
    .await
    .expect("join CLI process")
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn register_args() -> Vec<&'static str> {
    vec![
        "monitor",
        "register",
        "--bot",
        "bot-reviewer",
        "--bot-version",
        "revision-3",
        "--connection",
        "conn-linear",
        "--team",
        "team-platform",
    ]
}

#[tokio::test]
async fn select_register_and_stop_a_monitor() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{MONITORS}/options")))
        .and(header("authorization", "Bearer fixture-token"))
        .and(header("x-operator-id", "tenant-preview"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(OPTIONS, "application/json"))
        .expect(1)
        .mount(&server)
        .await;
    let choices = stdout(pi_bot(&server, &["monitor", "options"]).await);
    for choice in ["bot-reviewer", "revision-3", "conn-linear", "team-platform"] {
        assert!(choices.contains(choice), "{choices}");
    }

    let mut args = register_args();
    let missing_engine = pi_bot(&server, &args).await;
    assert_eq!(missing_engine.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_engine.stderr).contains("--engine"));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);

    Mock::given(method("POST"))
        .and(path(MONITORS))
        .and(header("authorization", "Bearer fixture-token"))
        .and(header("x-operator-id", "tenant-preview"))
        .and(body_json(json!({
            "bot_id": "bot-reviewer",
            "bot_version": "revision-3",
            "connection_id": "conn-linear",
            "team_id": "team-platform",
            "engine": "pi_rs_preview"
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "watch-01", "active": true, "engine": "pi_rs_preview"
        })))
        .expect(1)
        .mount(&server)
        .await;
    args.extend(["--engine", "pi-rs-preview"]);
    let registration = stdout(pi_bot(&server, &args).await);
    assert!(registration.contains("watch-01: Active (pi-rs Preview)"));

    Mock::given(method("POST"))
        .and(path(format!("{MONITORS}/watch-01/stop")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "watch-01", "active": false, "engine": "pi_rs_preview", "stop_reason": "stopped_by_user"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let stopped = stdout(pi_bot(&server, &["monitor", "stop", "watch-01"]).await);
    assert!(stopped.contains("watch-01: Stopped (pi-rs Preview)"));
    assert!(stopped.contains("Stopped by request."));
}

#[tokio::test]
async fn monitor_list_does_not_infer_preview_for_unset_or_current_engine() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MONITORS))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [
                {"id": "watch-default", "active": true},
                {"id": "watch-current", "active": true, "engine": "current"},
                {"id": "watch-preview", "active": true, "engine": "pi_rs_preview"}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let output = stdout(pi_bot(&server, &["monitor", "list"]).await);
    assert!(output.contains("watch-default: Active\n"));
    assert!(output.contains("watch-current: Active (Current)"));
    assert!(output.contains("watch-preview: Active (pi-rs Preview)"));
    assert_eq!(output.matches("pi-rs Preview").count(), 1);
}

#[tokio::test]
async fn reconnect_fetches_inbox_and_revocation_hides_the_old_result() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(INBOX))
        .and(header("x-operator-id", "tenant-preview"))
        .and(query_param("cursor", "next/+=opaque"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [{
                "id": "inbox-17", "status": "completed",
                "source": {"identifier": "PLT-9999", "url": "https://linear.app/example/issue/PLT-9999"}
            }],
            "next_cursor": "another-page"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = stdout(pi_bot(&server, &["inbox", "list", "--cursor", "next/+=opaque"]).await);
    assert_eq!(page.matches("inbox-17").count(), 1);
    assert!(page.contains("PLT-9999"));
    assert!(page.contains("Next cursor: another-page"));

    let readable = Mock::given(method("GET"))
        .and(path(format!("{INBOX}/inbox-17")))
        .respond_with(ResponseTemplate::new(200).set_body_raw(COMPLETED, "application/json"))
        .expect(1)
        .mount_as_scoped(&server)
        .await;
    let review = stdout(pi_bot(&server, &["inbox", "show", "inbox-17"]).await);
    for text in [
        "A webhook delivery arrived twice.",
        "Which deployment was affected?",
        "Review the delivery logs.",
        "https://linear.app/example/issue/PLT-9999/fixture-issue",
    ] {
        assert!(review.contains(text), "{review}");
    }
    drop(readable);

    Mock::given(method("GET"))
        .and(path(format!("{INBOX}/inbox-17")))
        .respond_with(ResponseTemplate::new(200).set_body_raw(REVOKED, "application/json"))
        .expect(1)
        .mount(&server)
        .await;
    let stopped = stdout(pi_bot(&server, &["inbox", "show", "inbox-17"]).await);
    assert!(stopped.contains("Reconnect the Linear account in Tachyon."));
    assert!(!stopped.contains("PLT-9999"));
    assert!(!stopped.contains("A webhook delivery arrived twice."));
    assert!(!stopped.contains("http"));
}

#[tokio::test]
async fn a_stopped_item_never_prints_source_or_review_fields() {
    let server = MockServer::start().await;
    let mut stopped: serde_json::Value = serde_json::from_str(COMPLETED).unwrap();
    stopped["status"] = json!("stopped");
    stopped["stop_reason"] = json!("permission_revoked");
    Mock::given(method("GET"))
        .and(path(format!("{INBOX}/inbox-17")))
        .respond_with(ResponseTemplate::new(200).set_body_json(stopped))
        .expect(1)
        .mount(&server)
        .await;
    let output = stdout(pi_bot(&server, &["inbox", "show", "inbox-17"]).await);
    assert!(output.contains("Access to this review was revoked."));
    assert!(!output.contains("PLT-9999"));
    assert!(!output.contains("webhook delivery"));
}

#[tokio::test]
async fn a_failed_review_reports_the_failure_instead_of_an_unknown_reason() {
    for (reason, expected) in [
        ("review_failed", "The review failed in Tachyon."),
        (
            "goal_blocked",
            "The review stopped in Tachyon without finishing.",
        ),
    ] {
        let server = MockServer::start().await;
        let mut failed: serde_json::Value = serde_json::from_str(COMPLETED).unwrap();
        failed["status"] = json!("stopped");
        failed["stop_reason"] = json!(reason);
        failed["review"] = serde_json::Value::Null;
        Mock::given(method("GET"))
            .and(path(format!("{INBOX}/inbox-17")))
            .respond_with(ResponseTemplate::new(200).set_body_json(failed))
            .expect(1)
            .mount(&server)
            .await;
        let output = stdout(pi_bot(&server, &["inbox", "show", "inbox-17"]).await);
        assert!(output.contains(expected), "{reason}: {output}");
        assert!(!output.contains("recognized stop reason"), "{reason}");
    }
}

#[tokio::test]
async fn rejected_requests_do_not_retry_or_echo_private_response_bodies() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(MONITORS))
        .respond_with(ResponseTemplate::new(403).set_body_string("private tenant data"))
        .expect(1)
        .mount(&server)
        .await;
    let mut args = register_args();
    args.extend(["--engine", "pi-rs-preview"]);
    let output = pi_bot(&server, &args).await;
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("HTTP 403"));
    assert!(!error.contains("fixture-token"));
    assert!(!error.contains("private tenant data"));
}

mod support;
use support::*;

#[tokio::test]
async fn healthz_reports_ok_and_the_commit_sha() {
    let res = get(app(), "/healthz").await;
    assert_eq!(res.status(), 200);
    let body = json_body(res).await;
    assert_eq!(body, serde_json::json!({"status": "ok", "sha": TEST_SHA}));
}

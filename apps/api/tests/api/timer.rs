//! The supervisor that keeps the timer running: it takes the job it runs, so
//! no database here.

use std::{
    future,
    sync::{Arc, Mutex},
    time::Duration,
};

use shelf_api::timer::supervise;
use tokio::time::Instant;

use crate::logs::capture;

#[tokio::test(start_paused = true)]
async fn a_job_that_panics_is_logged_and_runs_again_after_a_delay() {
    let logs = capture();
    let runs = Arc::new(Mutex::new(Vec::new()));
    let job = {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            async move {
                let run = {
                    let mut runs = runs.lock().unwrap();
                    runs.push(Instant::now());
                    runs.len()
                };
                assert!(run > 2, "boom {run}");
                future::pending::<()>().await;
            }
        }
    };

    let day = Duration::from_hours(24);
    assert!(tokio::time::timeout(day, supervise(job)).await.is_err());

    let runs = runs.lock().unwrap();
    let gaps: Vec<_> = runs.windows(2).map(|w| w[1] - w[0]).collect();
    // Long enough that a job which always panics stays within the month's
    // 5,000 error reports.
    assert_eq!(gaps, [Duration::from_mins(15); 2]);
    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    for panic in ["boom 1", "boom 2"] {
        assert!(
            logs.lines()
                .any(|l| l.contains("ERROR") && l.contains(panic)),
            "{logs}"
        );
    }
}

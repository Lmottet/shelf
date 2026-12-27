//! The gateway connection: one shard, in a task of its own, until Discord
//! refuses it for good or the API shuts down.

use std::{pin::Pin, time::Duration};

use futures_util::Stream;

use secrecy::ExposeSecret;
use tokio::{sync::oneshot, task::JoinHandle};
use twilight_gateway::{
    CloseFrame, Intents, Message, Shard, ShardId,
    error::{ReceiveMessageError, ReceiveMessageErrorType},
};

use super::events::Intake;
use crate::{middleware::panic_message, state::AppState};

/// How long Discord is given to answer a close.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);
/// How long what was taken is given to be stored and answered, when stopping.
const FINISH_TIMEOUT: Duration = Duration::from_secs(3);

/// What Discord is asked to tell. Message content is privileged: without its
/// toggle in the developer portal, Discord refuses the whole connection
/// (`infra/SETUP.md`).
const INTENTS: Intents = Intents::GUILDS
    .union(Intents::GUILD_MESSAGES)
    .union(Intents::MESSAGE_CONTENT);

/// The running bot.
#[derive(Debug)]
pub struct Bot {
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl Bot {
    /// Close the gateway connection, and wait until it is closed.
    pub async fn stop(self) {
        // Refused when the bot has already ended.
        let _ = self.stop.send(());
        // The supervising task logs a failure and does not panic itself.
        let _ = self.task.await;
    }
}

/// Connect to Discord in the background; `None` when no token is set. The bot
/// failing, even by panicking, leaves the rest of the process running.
pub fn start(state: AppState) -> Option<Bot> {
    let token = state.config.discord_bot_token.as_ref()?;
    let token = token.expose_secret().to_owned();
    let (stop, stopped) = oneshot::channel();
    let discord = state.discord.clone();
    let shard = tokio::spawn(run(state, token, stopped));
    let task = tokio::spawn(async move {
        if let Err(error) = shard.await {
            match error.try_into_panic() {
                Ok(payload) => {
                    let panic = panic_message(payload.as_ref());
                    tracing::error!(panic, error_kind = "panic", "the Discord bot failed");
                }
                Err(error) => {
                    tracing::error!(%error, error_kind = "cancelled", "the Discord bot failed");
                }
            }
        }
        discord.set_connected(false);
    });
    Some(Bot { stop, task })
}

async fn run(state: AppState, token: String, mut stopped: oneshot::Receiver<()>) {
    // Panics if TLS cannot be set up, so it is built inside the task.
    let mut shard = Shard::new(ShardId::ONE, token, INTENTS);
    // Never waited on inside the loop: heartbeats and the stop signal are only
    // seen while the shard is polled.
    let mut intake = Intake::new(state.clone());
    loop {
        let item = tokio::select! {
            _ = &mut stopped => break,
            item = next(&mut shard) => item,
        };
        // Only READY and RESUMED mark the bot connected (`Intake::take`).
        if !shard.state().is_identified() {
            state.discord.set_connected(false);
        }
        match item {
            Some(Ok(Message::Text(json))) => {
                if let Err(error) = intake.take(json) {
                    tracing::warn!(%error, "Discord event not handled");
                }
            }
            Some(Ok(Message::Close(frame))) => {
                let code = frame.map(|frame| frame.code);
                tracing::warn!(?code, "Discord gateway closed");
            }
            // The error quotes the event, names included: only its kind is
            // told. The next poll reconnects, after backing off.
            Some(Err(error)) => {
                let kind = match error.kind() {
                    ReceiveMessageErrorType::Deserializing { .. } => "unreadable event",
                    ReceiveMessageErrorType::Reconnect => "reconnect failed",
                    _ => "other",
                };
                tracing::warn!(kind, "Discord gateway error");
            }
            // A fatal close code: polling again would panic.
            None => {
                tracing::error!("Discord refused the bot for good, it stays off");
                return;
            }
        }
    }
    let finish = tokio::time::timeout(FINISH_TIMEOUT, intake.finish());
    let ((), finished) = tokio::join!(close(shard), finish);
    if finished.is_err() {
        tracing::warn!("Discord events left unfinished");
    }
}

/// Say goodbye, so the bot shows offline at once. A shard that is not
/// connected is only dropped: it would not read the request.
async fn close(mut shard: Shard) {
    if !shard.state().is_identified() {
        return;
    }
    shard.close(CloseFrame::NORMAL);
    let drained = tokio::time::timeout(CLOSE_TIMEOUT, async {
        // Polling past the close would reconnect.
        while let Some(item) = next(&mut shard).await {
            if matches!(item, Ok(Message::Close(_))) {
                break;
            }
        }
    });
    if drained.await.is_err() {
        tracing::warn!("Discord did not answer the close");
    }
}

async fn next(shard: &mut Shard) -> Option<Result<Message, ReceiveMessageError>> {
    std::future::poll_fn(|cx| Pin::new(&mut *shard).poll_next(cx)).await
}

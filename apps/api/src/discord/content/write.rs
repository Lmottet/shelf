//! One Admin write of content: a transaction that brings the bot in line once
//! it is committed. Dropped instead, nothing changed and nothing is reloaded.

use std::ops::{Deref, DerefMut};

use sqlx::{PgConnection, Postgres, Transaction};

use super::cache::changed;
use crate::state::AppState;

pub(crate) struct ContentWrite<'a> {
    tx: Transaction<'static, Postgres>,
    state: &'a AppState,
}

impl<'a> ContentWrite<'a> {
    pub(crate) async fn begin(state: &'a AppState) -> Result<Self, sqlx::Error> {
        Ok(Self {
            tx: state.db.begin().await?,
            state,
        })
    }

    /// Commit, then have the bot read the content again.
    pub(crate) async fn commit(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await?;
        changed(self.state).await;
        Ok(())
    }
}

impl Deref for ContentWrite<'_> {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        &self.tx
    }
}

impl DerefMut for ContentWrite<'_> {
    fn deref_mut(&mut self) -> &mut PgConnection {
        &mut self.tx
    }
}

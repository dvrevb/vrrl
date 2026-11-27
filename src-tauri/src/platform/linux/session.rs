//! Hearing from logind when the session locks or the computer is about to
//! sleep, so the vault can lock too. Both Linux sessions share it.

use ashpd::zbus;
use futures_util::StreamExt;
use futures_util::stream::{self, BoxStream};

use crate::platform::{SessionEvent, SessionFn, SessionWatcher};

const LOGIND: &str = "org.freedesktop.login1";

pub struct LogindSessionWatcher;

impl SessionWatcher for LogindSessionWatcher {
    fn watch(&self, on_event: SessionFn) -> anyhow::Result<()> {
        tauri::async_runtime::spawn(async move {
            if let Err(e) = watch(on_event).await {
                log::warn!("Not watching the session, so the vault won't lock with it: {e:#}");
            }
        });
        Ok(())
    }
}

async fn watch(on_event: SessionFn) -> anyhow::Result<()> {
    let system = zbus::Connection::system().await?;
    let manager = zbus::Proxy::new(&system, LOGIND, "/org/freedesktop/login1", "org.freedesktop.login1.Manager").await?;
    // `auto`: the session vrrl runs in, else the user's graphical one.
    let session = zbus::Proxy::new(
        &system,
        LOGIND,
        "/org/freedesktop/login1/session/auto",
        "org.freedesktop.login1.Session",
    )
    .await?;

    // PrepareForSleep(true) comes before sleeping, (false) after waking.
    let sleeping = manager.receive_signal("PrepareForSleep").await?.filter_map(|message| async move {
        let starting: bool = message.body().deserialize().ok()?;
        starting.then_some(SessionEvent::Sleeping)
    });
    // `loginctl lock-session` sends Lock; screen lockers set LockedHint.
    let lock_requested = session.receive_signal("Lock").await?.map(|_| SessionEvent::Locked);
    let locked_hint = session
        .receive_property_changed::<bool>("LockedHint")
        .await
        .filter_map(|change| async move { change.get().await.ok().filter(|locked| *locked).map(|_| SessionEvent::Locked) });

    let streams: [BoxStream<'_, SessionEvent>; 3] = [sleeping.boxed(), lock_requested.boxed(), locked_hint.boxed()];
    let mut events = stream::select_all(streams);
    while let Some(event) = events.next().await {
        on_event(event);
    }
    Ok(())
}

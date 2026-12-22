//! The client for a caller that is not async (the UI thread): calls run on a tokio runtime the caller supplies, and
//! their results and the events are polled without blocking.

use std::future::Future;

use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::{ClientError, EventStream, LobbyClient};

/// A [`LobbyClient`] bound to a runtime.
#[derive(Debug, Clone)]
pub struct LobbyHandle {
    client: LobbyClient,
    runtime: Handle,
}

/// A call running on the runtime; [`Pending::poll`] takes its result once it is there.
#[derive(Debug)]
pub struct Pending<T> {
    result: Option<oneshot::Receiver<Result<T, ClientError>>>,
}

impl LobbyHandle {
    pub fn new(client: LobbyClient, runtime: Handle) -> Self {
        Self { client, runtime }
    }

    /// The client (for its synchronous accessors: [`LobbyClient::refresh_token`], [`LobbyClient::account`]).
    pub fn client(&self) -> &LobbyClient {
        &self.client
    }

    /// Runs `call` with the client on the runtime: `handle.run(|c| async move { c.rooms().await })`.
    pub fn run<T, F, Fut>(&self, call: F) -> Pending<T>
    where
        T: Send + 'static,
        F: FnOnce(LobbyClient) -> Fut,
        Fut: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        let future = call(self.client.clone());
        self.runtime.spawn(async move {
            // the caller may have dropped its Pending: nobody to tell
            let _ = sender.send(future.await);
        });
        Pending { result: Some(receiver) }
    }

    /// Opens the event stream on the runtime; poll it with [`EventStream::try_next`].
    pub fn events(&self) -> EventStream {
        let _runtime = self.runtime.enter();
        self.client.events()
    }
}

impl<T> Pending<T> {
    /// The call's result, once: `None` while it runs and after the result was taken.
    pub fn poll(&mut self) -> Option<Result<T, ClientError>> {
        let receiver = self.result.as_mut()?;
        let result = match receiver.try_recv() {
            Err(oneshot::error::TryRecvError::Empty) => return None,
            Err(oneshot::error::TryRecvError::Closed) => Err(ClientError::Cancelled),
            Ok(result) => result,
        };
        self.result = None;
        Some(result)
    }

    /// Whether the result was taken.
    pub fn is_done(&self) -> bool {
        self.result.is_none()
    }
}

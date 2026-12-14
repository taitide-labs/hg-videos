//! Fault injection and zero-dependency async delay utilities for `FakeGateway`.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use hg_contracts_core::{ContractError, ProblemDetails};
use hg_gateway_port::GatewayFuture;
use parking_lot::Mutex;

/// Thread-safe fault injection and artificial latency controller.
#[derive(Debug)]
pub struct FaultController {
    delay_ms: AtomicU64,
    network_error_mode: AtomicBool,
    fail_next: Mutex<VecDeque<ContractError>>,
}

impl FaultController {
    /// Creates a new fault controller.
    #[must_use]
    pub fn new(network_error_mode: bool) -> Self {
        Self {
            delay_ms: AtomicU64::new(0),
            network_error_mode: AtomicBool::new(network_error_mode),
            fail_next: Mutex::new(VecDeque::new()),
        }
    }

    /// Sets artificial latency in milliseconds applied to async gateway responses.
    pub fn set_delay_ms(&self, delay_ms: u64) {
        self.delay_ms.store(delay_ms, Ordering::SeqCst);
    }

    /// Returns the configured artificial delay in milliseconds.
    #[must_use]
    pub fn delay_ms(&self) -> u64 {
        self.delay_ms.load(Ordering::SeqCst)
    }

    /// Enables or disables persistent network error mode.
    pub fn set_network_error_mode(&self, enabled: bool) {
        self.network_error_mode.store(enabled, Ordering::SeqCst);
    }

    /// Queues `count` transient retryable network errors for upcoming calls.
    pub fn fail_next(&self, count: usize, operation: &str) {
        let err = ContractError::problem(ProblemDetails::network(
            operation,
            "模拟网络连接超时，请重试",
        ));
        self.fail_next_with(count, &err);
    }

    /// Queues `count` copies of `error` for upcoming calls.
    pub fn fail_next_with(&self, count: usize, error: &ContractError) {
        let mut queue = self.fail_next.lock();
        for _ in 0..count {
            queue.push_back(error.clone());
        }
    }

    /// Clears all queued transient faults and disables persistent network error mode.
    pub fn clear_faults(&self) {
        self.network_error_mode.store(false, Ordering::SeqCst);
        self.fail_next.lock().clear();
    }

    /// Checks whether the current operation should fail due to transient or persistent faults.
    pub fn check_fault(&self, operation: &str, is_network_op: bool) -> Result<(), ContractError> {
        if let Some(err) = self.fail_next.lock().pop_front() {
            return Err(err);
        }
        if is_network_op && self.network_error_mode.load(Ordering::SeqCst) {
            return Err(ContractError::problem(ProblemDetails::network(
                operation,
                "模拟网络不可用，请检查网络后重试",
            )));
        }
        Ok(())
    }

    /// Wraps a synchronous result into a `GatewayFuture`, honoring configured `delay_ms`.
    pub fn finish<T: Send + 'static>(&self, result: Result<T, ContractError>) -> GatewayFuture<T> {
        let delay_ms = self.delay_ms();
        if delay_ms == 0 {
            return Box::pin(std::future::ready(result));
        }
        Box::pin(DelayFuture::new(Duration::from_millis(delay_ms), result))
    }
}

struct DelayFuture<T> {
    deadline: Instant,
    result: Mutex<Option<Result<T, ContractError>>>,
    timer_started: Arc<AtomicBool>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl<T> DelayFuture<T> {
    fn new(delay: Duration, result: Result<T, ContractError>) -> Self {
        Self {
            deadline: Instant::now() + delay,
            result: Mutex::new(Some(result)),
            timer_started: Arc::new(AtomicBool::new(false)),
            waker: Arc::new(Mutex::new(None)),
        }
    }
}

impl<T: Send + 'static> Future for DelayFuture<T> {
    type Output = Result<T, ContractError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if Instant::now() >= self.deadline {
            let output = self.result.lock().take().unwrap_or_else(|| {
                Err(ContractError::problem(ProblemDetails::network(
                    "fake_delay",
                    "延迟状态异常",
                )))
            });
            return Poll::Ready(output);
        }

        *self.waker.lock() = Some(cx.waker().clone());

        if !self.timer_started.swap(true, Ordering::SeqCst) {
            let deadline = self.deadline;
            let waker_slot = Arc::clone(&self.waker);
            std::thread::spawn(move || {
                loop {
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    std::thread::park_timeout(deadline.saturating_duration_since(now));
                }
                if let Some(waker) = waker_slot.lock().take() {
                    waker.wake();
                }
            });
        }

        if Instant::now() >= self.deadline {
            let output = self.result.lock().take().unwrap_or_else(|| {
                Err(ContractError::problem(ProblemDetails::network(
                    "fake_delay",
                    "延迟状态异常",
                )))
            });
            return Poll::Ready(output);
        }

        Poll::Pending
    }
}

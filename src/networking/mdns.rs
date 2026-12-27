//! Local network service discovery using multicast DNS (mDNS).
//!
//! Discovery advertises already-bound TCP services; it does not replace their listeners. Failure
//! to advertise is nonfatal because clients can still connect directly by IP address.

use mdns_sd::{ServiceDaemon, ServiceInfo};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::{SILIMA_BUILD_VER, core::{
    error::ErrorCode,
    logging::{LogSender, LogEntry, Task, Severity},
}};

#[derive(Debug)]
pub enum InstanceType {
    Client,
    Admin,
}

/// Owns a registered mDNS daemon and its asynchronous event monitor.
pub struct MdnsService {
    /// Daemon managing the service advertisement.
    daemon: ServiceDaemon,
    /// Task that logs daemon errors until cancellation or monitor closure.
    monitor: JoinHandle<()>,
}

/// Requests daemon shutdown and awaits its monitor task, logging errors from either operation.
///
/// Cancel the associated token before calling this function so the monitor can exit even if its
/// receiver remains open.
pub async fn shutdownMdns(service: MdnsService, logTx: &LogSender) {
    if let Err(e) = service.daemon.shutdown() {
        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::MdnsError,
            "Failed to shut down mDNS daemon", Some(e.to_string())).emit(logTx);
    }
    // Awaiting the JoinHandle waits for the task itself to finish, not merely for the daemon
    // shutdown command; an Err here indicates task failure.
    if let Err(e) = service.monitor.await {
        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::MdnsError,
            "mDNS monitoring task failed", Some(e.to_string())).emit(logTx);
    }
}

/// Creates and registers a `_silima._tcp.local.` service with the supplied instance name and
/// port. The generated hostname uses the lowercased instance name; addresses are detected
/// automatically. TXT properties include the server version and the current `test` role.
///
/// Returns `None` if daemon creation, monitoring, service construction, or registration fails.
/// `Some` means the registration request was accepted, not that discovery has been verified on
/// the network.
///
/// The monitor task exits when the supplied cancellation token is cancelled or its event receiver
/// closes.
///
/// # Panics
///
/// Panics if invoked outside a Tokio runtime when spawning the monitor.
pub fn mdnsService(
    instance_type: InstanceType,
    host_name: &str,
    port: u16,
    token: CancellationToken,
    logTx: LogSender,
) -> Option<MdnsService> {
    // Discovery should not prevent direct IP connections when unavailable.
    let mdns = match ServiceDaemon::new() {
        Ok(daemon) => daemon,
        Err(e) => {
            LogEntry::new(Task::Networking, Severity::Error, ErrorCode::MdnsError,
                "Failed to create mDNS daemon", Some(e.to_string())).emit(&logTx);
            return None;
        }
    };

    let receiver = match mdns.monitor() {
        Ok(receiver) => receiver,
        Err(e) => {
            LogEntry::new(Task::Networking, Severity::Error, ErrorCode::MdnsError,
                "Failed to monitor mDNS daemon", Some(e.to_string())).emit(&logTx);
            let _ = mdns.shutdown();
            return None;
        }
    };

    let service_type = "_silima._tcp.local.";
    let properties = [
        ("version", SILIMA_BUILD_VER),
        ("role", &format!("{:?}", instance_type)),
    ];

    let my_service = match ServiceInfo::new(
        service_type,
        &format!("{}-{:?}", host_name, instance_type),
        &format!("silima-{}.local.", host_name.to_lowercase()),
        "",
        port,
        // Borrow a slice spanning all the TXT property tuples. A slice carries a pointer and length
        // without transferring ownership of the array.
        &properties[..],
    ) {
        Ok(service) => service.enable_addr_auto(),
        Err(e) => {
            LogEntry::new(Task::Networking, Severity::Error, ErrorCode::MdnsError,
                format!("Failed to construct mDNS service for port {port}"), Some(e.to_string())).emit(&logTx);
            let _ = mdns.shutdown();
            return None;
        }
    };

    if let Err(e) = mdns.register(my_service) {
        LogEntry::new(Task::Networking, Severity::Error, ErrorCode::MdnsError,
            format!("Failed to register mDNS service for port {port}"), Some(e.to_string())).emit(&logTx);
        let _ = mdns.shutdown();
        return None;
    }
    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::MdnsRegistration,
        format!("mDNS registration requested for {host_name} on port {port}"), None).emit(&logTx);

    // Move the event receiver, token and logger into a scheduled async task. The returned
    // JoinHandle allows the caller to await monitor completion later.
    let monitor = tokio::spawn(async move {
        loop {
            // Wait for daemon events and cancellation at the same time. The monitor returns when
            // either shutdown is requested or the receiver closes.
            tokio::select! {
                _ = token.cancelled() => break,
                result = receiver.recv_async() => match result {
                    Ok(mdns_sd::DaemonEvent::Error(error)) => {
                        LogEntry::new(Task::Networking, Severity::Error, ErrorCode::MdnsError,
                            format!("mDNS daemon error on port {port}"), Some(error.to_string())).emit(&logTx);
                    }
                    Ok(_) => {}
                    Err(e) => {
                        if !token.is_cancelled() {
                            LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::MdnsError,
                                format!("mDNS monitor closed on port {port}"), Some(e.to_string())).emit(&logTx);
                        }
                        break;
                    }
                }
            }
        }
    });

    Some(MdnsService { daemon: mdns, monitor })
}

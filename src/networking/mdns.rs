use mdns_sd::{ServiceDaemon, ServiceInfo};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::{SILIMA_BUILD_VER, core::{
    error::ErrorCode,
    logging::{LogSender, LogEntry, Task, Severity},
}};

pub struct MdnsService {
    daemon: ServiceDaemon,
    monitor: JoinHandle<()>,
}

pub async fn shutdownMdns(service: MdnsService, logTx: &LogSender) {
    if let Err(e) = service.daemon.shutdown() {
        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::MdnsError,
            "Failed to shut down mDNS daemon", Some(e.to_string())).emit(logTx);
    }
    if let Err(e) = service.monitor.await {
        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::MdnsError,
            "mDNS monitoring task failed", Some(e.to_string())).emit(logTx);
    }
}

pub fn mdnsService(
    instance_name: &str,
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
        ("role", "test"),
    ];

    let my_service = match ServiceInfo::new(
        service_type,
        instance_name,
        &format!("silima-{}.local.", instance_name.to_lowercase()),
        "",
        port,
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
        format!("mDNS registration requested for {instance_name} on port {port}"), None).emit(&logTx);

    let monitor = tokio::spawn(async move {
        loop {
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

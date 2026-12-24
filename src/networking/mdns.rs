use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};

use crate::SILIMA_BUILD_VER;

pub fn shutdownMdns(mdns: ServiceDaemon) {
    mdns.shutdown().unwrap();
}

pub fn mdnsService(instance_name: &str, port: u16) -> ServiceDaemon {
    // TODO
    //   - return Result<SericeDaemon, SilError>
    //   - validate hostname
    //   - handle DaemonEvent::NameChange
    //   - handle logging of errors

    let mdns = ServiceDaemon::new().expect("Failed to create daemon");

    // error monitoring
    let receiver = mdns.monitor().expect("Failed to monitor daemon");
    let tokio_monitor = tokio::spawn(async move {
        loop {
            tokio::select!{
                Ok(event) = receiver.recv_async() => {
                    match event {
                        mdns_sd::DaemonEvent::Error(error) => {
                            eprintln!("Daemon error: {error}");
                        }
                        _ => {}
                    }
                }
                // TODO sd.token
                else => { break; }
            }
        }
    });

    let service_type = "_silima._tcp.local.";
    let properties = [
        ("version", SILIMA_BUILD_VER),
        ("role", "test"),
    ];

    let my_service = ServiceInfo::new(
        service_type,
        instance_name,
        &format!("silima-{}.local.", instance_name.to_lowercase()),
        "",                 // auto handled
        port,
        &properties[..],
    ).unwrap().enable_addr_auto();

    // Register with the daemon, which publishes the service.
    mdns.register(my_service).expect("Failed to register our service");

    mdns
}

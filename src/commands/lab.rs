use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use crate::engine::error::Error;
use crate::web::{self, Guard, Lab};

/// Serves the palette lab on 127.0.0.1 at `port` until the process stops. `hosts` are the names
/// besides the loopback names at which a proxy on port 80 serves it. Each request loads the
/// configuration again, so the page shows the files as they are.
pub fn run(config: Option<&Path>, port: u16, hosts: &[String]) -> Result<(), Error> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let lab = Arc::new(Lab {
        config: config.map(Path::to_path_buf),
        guard: Guard::new(hosts, port),
    });
    let serve_error = |source| Error::Serve { address, source };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(serve_error)?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(address)
            .await
            .map_err(serve_error)?;
        axum::serve(listener, web::router(lab))
            .await
            .map_err(serve_error)
    })
}

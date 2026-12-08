//! Real units on the LAN with a dashboard for any browser.

use crate::{hub::Hub, smoke::run_broker, toolchain::Toolchain};
use std::{
    error::Error,
    fs,
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread::sleep,
    time::{Duration, Instant},
};

const PAGE: &str = include_str!("field.html");
/// Resolution of the host clock that marks nodes offline.
const TICK: Duration = Duration::from_millis(50);
const MAX_HEADER: u64 = 8192;

pub fn serve(t: &Toolchain, mqtt: u16, http: u16) -> Result<(), Box<dyn Error>> {
    let program = t.which("mosquitto").ok_or("mosquitto not found")?;
    // Mosquitto 2 stays on loopback unless a listener is configured.
    let conf = t.tools().join("field-mosquitto.conf");
    fs::write(
        &conf,
        format!("listener {mqtt} 0.0.0.0\nallow_anonymous true\n"),
    )?;
    let mut command = t.plain(program);
    command.arg("-c").arg(&conf);
    let _broker = run_broker(command, mqtt)?;
    let hub = Hub::start(mqtt, &crate::records(t))?;
    let web = TcpListener::bind((Ipv4Addr::UNSPECIFIED, http))
        .map_err(|e| format!("port {http}: {e}"))?;
    web.set_nonblocking(true)?;
    println!("Broker on port {mqtt}. Dashboard on http://<this host>:{http}/");
    let start = Instant::now();
    loop {
        hub.tick(start.elapsed().as_millis() as u64);
        match web.accept() {
            Ok((stream, _)) => {
                if let Err(e) = answer(stream, &hub) {
                    eprintln!("HTTP: {e}");
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => sleep(TICK),
            Err(e) => return Err(e.into()),
        }
    }
}

fn answer(mut stream: TcpStream, hub: &Hub) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    // A silent client must not stop the clock.
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut reader = BufReader::new((&stream).take(MAX_HEADER));
    let mut request = String::new();
    reader.read_line(&mut request)?;
    // Closing with unread headers resets the connection before the reply arrives.
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
    let (kind, body) = match request.split(' ').nth(1) {
        Some("/") => ("text/html; charset=utf-8", PAGE.to_string()),
        Some("/fleet") => ("application/json", serde_json::to_string(&hub.fleet())?),
        _ => ("text/plain", String::new()),
    };
    let status = if body.is_empty() {
        "404 Not Found"
    } else {
        "200 OK"
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

//! Background CSP Companion connection.
//!
//! A single worker thread owns the TCP connection and keeps it alive with
//! heartbeats. The UI sends color updates and pairing requests through a
//! channel and receives coarse connection status updates.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::protocol::{
    self, build_command, color_from_circle_state, decode_qr_url, make_new_password, obfuscate_auth,
    parse_messages, rgb_to_csp_hsv, Message, MessageKind, Session, RECONNECT_MARKER,
    STALE_COLOR_STATE,
};
use super::scan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CspStatus {
    Disconnected,
    Scanning,
    Connecting,
    Connected,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CspEvent {
    Status(CspStatus),
    Color([u8; 3]),
}

#[derive(Debug, Clone)]
pub enum CspCommand {
    Pair,
    CancelScan,
    Disconnect,
    SetColor([u8; 3]),
    Shutdown,
}

pub fn spawn(ctx: eframe::egui::Context) -> (Sender<CspCommand>, Receiver<CspEvent>) {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    thread::spawn(move || run_worker(command_rx, event_tx, ctx));
    (command_tx, event_rx)
}

const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(500);
const HEARTBEAT_TIMEOUT: Duration = Duration::from_millis(1800);
const COLOR_TIMEOUT: Duration = Duration::from_millis(1500);
const AUTH_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(900);
const SCAN_DURATION: Duration = Duration::from_secs(20);
const SCAN_INTERVAL: Duration = Duration::from_millis(350);
const ACTIVE_HEARTBEAT: &str = r#"{"IdleTimerResetRequested":true}"#;
const MODIFIER_PROBE: &str = r#"{"CtrlPushed":false,"AltPushed":false,"ShiftPushed":false}"#;

struct Conn {
    stream: TcpStream,
    recv_buf: Vec<u8>,
    serial: u32,
    /// CSP color slot: 0 = main/foreground, 1 = sub/background.
    slot: u8,
    /// Colors reported by CSP state sync responses, waiting to reach the UI.
    incoming_colors: Vec<[u8; 3]>,
}

impl Conn {
    fn new(stream: TcpStream) -> Result<Self, String> {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(80)));
        Ok(Self {
            stream,
            recv_buf: Vec::new(),
            serial: 0,
            slot: 0,
            incoming_colors: Vec::new(),
        })
    }

    fn absorb(&mut self, message: &Message) {
        if let Some(index) = message
            .detail
            .get("CurrentColorIndex")
            .and_then(Value::as_u64)
        {
            self.slot = index.min(1) as u8;
        }
        if let Some(rgb) = color_from_circle_state(&message.detail) {
            if self.incoming_colors.last().copied() != Some(rgb) {
                self.incoming_colors.push(rgb);
            }
        }
    }

    fn send_raw(&mut self, command: &str, detail: &str) -> Result<u32, String> {
        let serial = self.serial;
        self.serial = self.serial.wrapping_add(1);
        self.stream
            .write_all(&build_command(command, serial, detail))
            .map_err(|_| "Lost connection to CSP.".to_owned())?;
        let _ = self.stream.flush();
        Ok(serial)
    }

    fn read_until(&mut self, expected: u32, timeout: Duration) -> Result<Message, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let messages = parse_messages(&mut self.recv_buf);
            let mut expected_message = None;
            for message in messages {
                self.absorb(&message);
                if expected_message.is_none() && message.serial == expected {
                    expected_message = Some(message);
                }
            }
            if let Some(message) = expected_message {
                return Ok(message);
            }

            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("CSP did not respond.".to_owned());
            }

            let wait = remaining.min(Duration::from_millis(80));
            let _ = self.stream.set_read_timeout(Some(wait));
            let mut chunk = [0u8; 4096];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err("CSP closed the connection.".to_owned()),
                Ok(n) => self.recv_buf.extend_from_slice(&chunk[..n]),
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => return Err("Lost connection to CSP.".to_owned()),
            }
        }
    }

    fn command(
        &mut self,
        command: &str,
        detail: &str,
        timeout: Duration,
    ) -> Result<Message, String> {
        let serial = self.send_raw(command, detail)?;
        self.read_until(serial, timeout)
    }

    fn authenticate(&mut self, session: &mut Session, reconnect: bool) -> Result<(), String> {
        let (current_token, new_password) = if reconnect {
            (obfuscate_auth(RECONNECT_MARKER), session.password.clone())
        } else {
            (obfuscate_auth(&session.password), make_new_password())
        };
        let new_token = obfuscate_auth(&new_password);
        let detail = serde_json::to_string(&json!([session.generation, current_token, new_token]))
            .unwrap_or_else(|_| "[]".to_owned());

        let message = self.command("Authenticate", &detail, AUTH_TIMEOUT)?;
        if message.kind != MessageKind::Success {
            return Err(
                "CSP rejected the pairing. Open a fresh QR code in CSP and try again.".to_owned(),
            );
        }

        session.password = new_password;
        Ok(())
    }

    /// Best-effort activation mirroring the companion app. Some builds ignore
    /// individual setup commands, so failures here are not fatal.
    fn activate(&mut self) {
        let _ = self.command("TellHeartbeat", ACTIVE_HEARTBEAT, HEARTBEAT_TIMEOUT);
        let _ = self.command("GetModifyKeyString", MODIFIER_PROBE, HEARTBEAT_TIMEOUT);
        let _ = self.command("GetServerSelectedTabKind", "", HEARTBEAT_TIMEOUT);
        let _ = self.command("SetServerSelectedTabKind", "", HEARTBEAT_TIMEOUT);
        let _ = self.command("TellHeartbeat", ACTIVE_HEARTBEAT, HEARTBEAT_TIMEOUT);
        // Learn which color slot (main or sub) is currently active.
        let _ = self.command(
            "SyncColorCircleUIState",
            STALE_COLOR_STATE,
            HEARTBEAT_TIMEOUT,
        );
    }

    fn heartbeat(&mut self) -> Result<(), String> {
        let _ = self.command("TellHeartbeat", ACTIVE_HEARTBEAT, HEARTBEAT_TIMEOUT)?;
        // Refresh which color slot (main or sub) CSP currently has active.
        let _ = self.command(
            "SyncColorCircleUIState",
            STALE_COLOR_STATE,
            HEARTBEAT_TIMEOUT,
        )?;
        Ok(())
    }

    fn set_color(&mut self, rgb: [u8; 3]) -> Result<(), String> {
        let (h, s, v) = rgb_to_csp_hsv(rgb);
        let detail = json!({
            "ColorSpaceKind": "HSV",
            "IsColorTransparent": false,
            "HSVColorH": h,
            "HSVColorS": s,
            "HSVColorV": v,
            "ColorIndex": self.slot,
        })
        .to_string();
        // Any reply with the matching serial means the connection is healthy.
        // An explicit error reply (for example while CSP is busy) is not fatal.
        let _ = self.command("SetCurrentColor", &detail, COLOR_TIMEOUT)?;
        Ok(())
    }
}

fn parse_host_address(host: &str, port: u16) -> Option<SocketAddr> {
    format!("{host}:{port}").parse::<SocketAddr>().ok()
}

fn connect_session(
    session: &mut Session,
    reconnect: bool,
    candidates: &[String],
) -> Result<Conn, String> {
    let mut last_error =
        "Couldn't reach CSP. Open File → Connect to Smartphone and try again.".to_owned();

    for host in candidates {
        let Some(addr) = parse_host_address(host, session.port) else {
            continue;
        };
        let stream = match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => stream,
            Err(_) => continue,
        };

        let mut conn = Conn::new(stream)?;
        match conn.authenticate(session, reconnect) {
            Ok(()) => {
                session.host = host.clone();
                conn.activate();
                return Ok(conn);
            }
            Err(err) => {
                // Auth rejection is definitive; transport errors may succeed on
                // another advertised interface.
                if err.starts_with("CSP rejected") {
                    return Err(err);
                }
                last_error = err;
            }
        }
    }

    Err(last_error)
}

fn pair_with_url(url: &str) -> Result<(Conn, Session), String> {
    let payload = decode_qr_url(url)
        .map_err(|_| "That QR code is not a Clip Studio Paint pairing code.".to_owned())?;
    let candidates = payload.candidate_hosts();
    let mut session = Session {
        host: candidates
            .first()
            .cloned()
            .unwrap_or_else(|| "127.0.0.1".to_owned()),
        port: payload.port,
        password: payload.password,
        generation: payload.generation,
    };
    let conn = connect_session(&mut session, false, &candidates)?;
    Ok((conn, session))
}

fn reconnect_with_session(session: &mut Session) -> Result<Conn, String> {
    let mut candidates = vec!["127.0.0.1".to_owned()];
    if !session.host.is_empty() && session.host != "127.0.0.1" {
        candidates.push(session.host.clone());
    }
    connect_session(session, true, &candidates)
}

fn run_worker(
    commands: Receiver<CspCommand>,
    events: Sender<CspEvent>,
    ctx: eframe::egui::Context,
) {
    let mut status = CspStatus::Disconnected;
    let mut set_status = |next: CspStatus, status: &mut CspStatus| {
        if *status != next {
            *status = next.clone();
            let _ = events.send(CspEvent::Status(next));
            ctx.request_repaint();
        }
    };

    let mut conn: Option<Conn> = None;
    let mut scanning = false;
    let mut scan_deadline = Instant::now();
    let mut next_scan = Instant::now();
    let mut next_heartbeat = Instant::now();

    // Try the saved pairing once at startup.
    let mut initial_session = protocol::load_session();
    if let Some(session) = initial_session.as_mut() {
        set_status(CspStatus::Connecting, &mut status);
        match reconnect_with_session(session) {
            Ok(mut connected) => {
                connected.incoming_colors.clear();
                conn = Some(connected);
                next_heartbeat = Instant::now() + HEARTBEAT_INTERVAL;
                set_status(CspStatus::Connected, &mut status);
            }
            Err(err) => {
                if err.starts_with("CSP rejected") {
                    protocol::clear_session();
                }
                set_status(CspStatus::Disconnected, &mut status);
            }
        }
    } else {
        let _ = events.send(CspEvent::Status(CspStatus::Disconnected));
        ctx.request_repaint();
    }

    loop {
        // ---- Scanning for the CSP Companion QR code ----------------------
        if scanning {
            let now = Instant::now();
            if now >= scan_deadline {
                scanning = false;
                set_status(
                    CspStatus::Error(
                        "No CSP QR code found. Open File → Connect to Smartphone in CSP and try again."
                            .to_owned(),
                    ),
                    &mut status,
                );
            } else if now >= next_scan {
                match scan::scan_once() {
                    Ok(Some(url)) => {
                        scanning = false;
                        next_scan = now;
                        set_status(CspStatus::Connecting, &mut status);
                        match pair_with_url(&url) {
                            Ok((mut connected, session)) => {
                                protocol::save_session(&session);
                                connected.incoming_colors.clear();
                                conn = Some(connected);
                                next_heartbeat = Instant::now() + HEARTBEAT_INTERVAL;
                                set_status(CspStatus::Connected, &mut status);
                            }
                            Err(message) => {
                                set_status(CspStatus::Error(message), &mut status);
                            }
                        }
                    }
                    Ok(None) => {
                        next_scan = Instant::now() + SCAN_INTERVAL;
                    }
                    Err(message) => {
                        scanning = false;
                        set_status(CspStatus::Error(message), &mut status);
                    }
                }
            }
        }

        // ---- Wait for a command / timer --------------------------------
        let now = Instant::now();
        let wait = if scanning {
            next_scan
                .min(scan_deadline)
                .saturating_duration_since(now)
                .min(Duration::from_millis(60))
        } else if conn.is_some() {
            next_heartbeat
                .saturating_duration_since(now)
                .max(Duration::from_millis(10))
        } else {
            Duration::from_secs(60)
        };

        let mut pending_color: Option<[u8; 3]> = None;

        match commands.recv_timeout(wait) {
            Ok(command) => {
                if handle_command(
                    command,
                    &mut conn,
                    &mut scanning,
                    &mut scan_deadline,
                    &mut next_scan,
                    &mut pending_color,
                    &mut set_status,
                    &mut status,
                ) {
                    return;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }

        // Coalesce any queued color updates / commands.
        while let Ok(command) = commands.try_recv() {
            if handle_command(
                command,
                &mut conn,
                &mut scanning,
                &mut scan_deadline,
                &mut next_scan,
                &mut pending_color,
                &mut set_status,
                &mut status,
            ) {
                return;
            }
        }

        // ---- Push the latest color --------------------------------------
        if let Some(rgb) = pending_color {
            if let Some(active) = conn.as_mut() {
                if let Err(message) = active.set_color(rgb) {
                    conn = None;
                    set_status(CspStatus::Error(message), &mut status);
                }
            }
        }
        flush_incoming_colors(&mut conn, &events, &ctx);

        // ---- Keep-alive -------------------------------------------------
        if conn.is_some() && Instant::now() >= next_heartbeat {
            let failed = match conn.as_mut() {
                Some(active) => active.heartbeat().err(),
                None => None,
            };
            if let Some(message) = failed {
                conn = None;
                set_status(
                    CspStatus::Error(format!(
                        "{message} Open File → Connect to Smartphone in CSP and reconnect."
                    )),
                    &mut status,
                );
            } else {
                next_heartbeat = Instant::now() + HEARTBEAT_INTERVAL;
            }
            flush_incoming_colors(&mut conn, &events, &ctx);
        }
    }
}

fn flush_incoming_colors(
    conn: &mut Option<Conn>,
    events: &Sender<CspEvent>,
    ctx: &eframe::egui::Context,
) {
    if let Some(active) = conn.as_mut() {
        for rgb in active.incoming_colors.drain(..) {
            let _ = events.send(CspEvent::Color(rgb));
            ctx.request_repaint();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_command(
    command: CspCommand,
    conn: &mut Option<Conn>,
    scanning: &mut bool,
    scan_deadline: &mut Instant,
    next_scan: &mut Instant,
    pending_color: &mut Option<[u8; 3]>,
    set_status: &mut impl FnMut(CspStatus, &mut CspStatus),
    status: &mut CspStatus,
) -> bool {
    match command {
        CspCommand::Pair => {
            *conn = None;
            *scanning = true;
            *scan_deadline = Instant::now() + SCAN_DURATION;
            *next_scan = Instant::now();
            set_status(CspStatus::Scanning, status);
        }
        CspCommand::CancelScan => {
            if *scanning {
                *scanning = false;
                set_status(CspStatus::Disconnected, status);
            }
        }
        CspCommand::Disconnect => {
            *conn = None;
            *scanning = false;
            set_status(CspStatus::Disconnected, status);
        }
        CspCommand::SetColor(rgb) => {
            *pending_color = Some(rgb);
        }
        CspCommand::Shutdown => {
            *conn = None;
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use crate::csp::protocol::{TERM, TYPE_SUCCESS};

    fn server_reply(command: &str, serial: u32, detail: &str) -> Vec<u8> {
        let body = format!(
            "$tcp_remote_command_protocol_version=1.0\x1e$command={command}\x1e$serial={serial}\x1e$detail={detail}\x1e"
        );
        let mut out = Vec::new();
        out.push(TYPE_SUCCESS);
        out.extend_from_slice(body.as_bytes());
        out.push(TERM);
        out
    }

    /// Minimal CSP-side participant for testing the handshake and color push.
    fn spawn_mock_server() -> (
        u16,
        Arc<Mutex<Vec<(String, Value)>>>,
        thread::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_in_server = Arc::clone(&seen);

        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf: Vec<u8> = Vec::new();

            loop {
                let mut chunk = [0u8; 4096];
                let n = match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(_) => break,
                };
                buf.extend_from_slice(&chunk[..n]);

                for message in parse_messages(&mut buf) {
                    seen_in_server
                        .lock()
                        .unwrap()
                        .push((message.command.clone(), message.detail.clone()));

                    let detail = match message.command.as_str() {
                        "Authenticate" => {
                            r#"{"RemoteCommandSpecVersionOfServer":"G#1:2022.12","IsQuickAccessAvailable":true}"#
                        }
                        "SyncColorCircleUIState" => {
                            r#"{"CurrentColorIndex":1,"HSVColorMainH":0,"HSVColorMainS":0,"HSVColorMainV":0,"HSVColorSubH":2863311530,"HSVColorSubS":4294967295,"HSVColorSubV":4294967295}"#
                        }
                        _ => "{}",
                    };
                    let reply = server_reply(&message.command, message.serial, detail);
                    if stream.write_all(&reply).is_err() {
                        return;
                    }
                    let _ = stream.flush();
                }
            }
        });

        (port, seen, handle)
    }

    #[test]
    fn handshake_tracks_slot_and_pushes_color() {
        let (port, seen, server) = spawn_mock_server();

        let mut session = Session {
            host: "127.0.0.1".to_owned(),
            port,
            password: "pair-password".to_owned(),
            generation: "G#1:2022.12".to_owned(),
        };
        let candidates = vec!["127.0.0.1".to_owned()];

        let mut conn = connect_session(&mut session, false, &candidates).expect("connect");
        assert_ne!(session.password, "pair-password");
        assert_eq!(conn.slot, 1, "slot from SyncColorCircleUIState");
        assert_eq!(
            conn.incoming_colors.last().copied(),
            Some([0, 0, 255]),
            "active sub color from SyncColorCircleUIState"
        );

        let rgb = [0x56, 0x00, 0xD8];
        conn.set_color(rgb).expect("set color");
        conn.heartbeat().expect("heartbeat");
        assert_eq!(
            conn.incoming_colors.last().copied(),
            Some([0, 0, 255]),
            "heartbeat keeps reporting the CSP color"
        );
        drop(conn);

        server.join().expect("mock server exit");

        let seen = seen.lock().unwrap();
        let auth = seen
            .iter()
            .find(|(command, _)| command == "Authenticate")
            .expect("Authenticate sent");
        assert_eq!(auth.1[0], "G#1:2022.12");
        assert_eq!(auth.1[1], obfuscate_auth("pair-password"));
        assert_eq!(auth.1[2], obfuscate_auth(&session.password));

        let set = seen
            .iter()
            .find(|(command, _)| command == "SetCurrentColor")
            .expect("SetCurrentColor sent");
        let (h, s, v) = rgb_to_csp_hsv(rgb);
        assert_eq!(set.1["ColorSpaceKind"], "HSV");
        assert_eq!(set.1["IsColorTransparent"], false);
        assert_eq!(set.1["HSVColorH"], h);
        assert_eq!(set.1["HSVColorS"], s);
        assert_eq!(set.1["HSVColorV"], v);
        assert_eq!(set.1["ColorIndex"], 1);
    }

    #[test]
    fn reconnect_uses_marker_and_saved_password() {
        let (port, seen, server) = spawn_mock_server();
        let password = "rotated-password";
        let mut session = Session {
            host: "127.0.0.1".to_owned(),
            port,
            password: password.to_owned(),
            generation: "G#1:2022.12".to_owned(),
        };

        let conn = reconnect_with_session(&mut session).expect("reconnect");
        assert_eq!(session.password, password);
        drop(conn);
        server.join().expect("mock server exit");

        let seen = seen.lock().unwrap();
        let auth = seen
            .iter()
            .find(|(command, _)| command == "Authenticate")
            .expect("Authenticate sent");
        assert_eq!(auth.1[1], obfuscate_auth(RECONNECT_MARKER));
        assert_eq!(auth.1[2], obfuscate_auth(password));
    }
}

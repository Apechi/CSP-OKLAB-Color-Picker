//! Clip Studio Paint Companion Mode protocol helpers.
//!
//! CSP's desktop app exposes a local TCP server while "Connect to Smartphone"
//! is open. The QR code contains the port, a one-time password, and a protocol
//! generation tag. We speak the same protocol as the official companion app so
//! the picker can push the active color straight into CSP.
//!
//! This is an unofficial integration based on observed protocol behaviour and
//! may need updating if Celsys changes Companion Mode.

use std::path::PathBuf;

use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

pub const REMOTE_KEY: [u8; 7] = [0x74, 0xB2, 0x92, 0x5B, 0x4A, 0x21, 0xDA];
pub const AUTH_KEY: [u8; 7] = [0xB6, 0xD5, 0x92, 0xC4, 0xA7, 0x83, 0xE1];
pub const RECONNECT_MARKER: &str = "{{(([[reconnection request marker]]))}}\r\n";
pub const MAX_U32: f64 = 4_294_967_295.0;
pub const COMPANION_HOST: &str = "companion.clip-studio.com";

pub const TYPE_CLIENT: u8 = 0x01;
pub const TYPE_SUCCESS: u8 = 0x06;
pub const TYPE_ERROR: u8 = 0x15;
pub const RS: u8 = 0x1E;
pub const TERM: u8 = 0x00;

/// Stale state paragraph used to force CSP to return its full color state
/// instead of a partial diff.
pub const STALE_COLOR_STATE: &str = r#"{"IsManipulating":false,"HSVColorMainH":0,"HSVColorMainS":0,"HSVColorMainV":0,"CurrentColorIndex":0,"ColorSelectionModel":"HSV"}"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrPayload {
    pub ips: Vec<String>,
    pub port: u16,
    pub password: String,
    pub generation: String,
}

impl QrPayload {
    /// Hosts to try, localhost first because CSP is normally on this PC.
    pub fn candidate_hosts(&self) -> Vec<String> {
        let mut out = vec!["127.0.0.1".to_owned()];
        for ip in &self.ips {
            let ip = ip.trim();
            if !ip.is_empty() && !out.iter().any(|existing| existing == ip) {
                out.push(ip.to_owned());
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub host: String,
    pub port: u16,
    pub password: String,
    pub generation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    Command,
    Success,
    Error,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub kind: MessageKind,
    #[allow(dead_code)] // Present for diagnostics and protocol tests.
    pub command: String,
    pub serial: u32,
    pub detail: Value,
}

pub fn xor_cycle(data: &[u8], key: &[u8]) -> Vec<u8> {
    data.iter()
        .enumerate()
        .map(|(i, byte)| byte ^ key[i % key.len()])
        .collect()
}

pub fn decode_qr_url(url: &str) -> Result<QrPayload, String> {
    let parsed = Url::parse(url).map_err(|err| format!("invalid companion URL: {err}"))?;
    let host = parsed.host_str().unwrap_or_default();
    if !host.ends_with(COMPANION_HOST) {
        return Err("QR code is not a Clip Studio Paint companion code".to_owned());
    }
    let encoded = parsed
        .query_pairs()
        .find(|(key, _)| key == "s")
        .map(|(_, value)| value.into_owned())
        .ok_or_else(|| "QR code is missing pairing data".to_owned())?;

    let encrypted = hex::decode(encoded).map_err(|err| format!("bad pairing data: {err}"))?;
    let plain = xor_cycle(&encrypted, &REMOTE_KEY);
    let text = String::from_utf8(plain).map_err(|_| "bad pairing text".to_owned())?;

    let mut fields = text.split('\t');
    let ips = fields
        .next()
        .ok_or_else(|| "bad pairing fields".to_owned())?
        .split(',')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let port = fields
        .next()
        .ok_or_else(|| "bad pairing port".to_owned())?
        .parse::<u16>()
        .map_err(|_| "bad pairing port".to_owned())?;
    let password = fields
        .next()
        .ok_or_else(|| "bad pairing password".to_owned())?
        .to_owned();
    let generation = fields
        .next()
        .ok_or_else(|| "bad pairing generation".to_owned())?
        .to_owned();

    Ok(QrPayload {
        ips,
        port,
        password,
        generation,
    })
}

/// Companion auth tokens are the raw token XOR-cycled with `AUTH_KEY`, hex encoded.
pub fn obfuscate_auth(token: &str) -> String {
    hex::encode(xor_cycle(token.as_bytes(), &AUTH_KEY))
}

pub fn make_new_password() -> String {
    let mut bytes = [0u8; 6];
    rand::thread_rng().fill_bytes(&mut bytes);
    STANDARD_NO_PAD.encode(bytes)
}

pub fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let hue = (hue / 6.0).rem_euclid(1.0);

    let saturation = if max <= f32::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, saturation, max)
}

/// CSP transports color as HSV scaled from 0..1 to 0..=u32::MAX.
pub fn rgb_to_csp_hsv(rgb: [u8; 3]) -> (u64, u64, u64) {
    let (h, s, v) = rgb_to_hsv(rgb);
    let scale = |value: f32| (value as f64 * MAX_U32).round().clamp(0.0, MAX_U32) as u64;
    (scale(h), scale(s), scale(v))
}

pub fn csp_hsv_to_rgb(h: u64, s: u64, v: u64) -> [u8; 3] {
    let scale = |value: u64| (value.min(MAX_U32 as u64) as f64 / MAX_U32).clamp(0.0, 1.0);
    let hue = scale(h).rem_euclid(1.0) * 6.0;
    let sat = scale(s);
    let val = scale(v);
    let chroma = val * sat;
    let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let m = val - chroma;
    let (r, g, b) = match hue as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    [
        ((r + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((g + m).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((b + m).clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn csp_u32_field(detail: &Value, key: &str) -> Option<u64> {
    detail
        .get(key)
        .and_then(Value::as_u64)
        .map(|value| value.min(MAX_U32 as u64))
}

fn csp_rgb_field(value: u64) -> u8 {
    ((value.min(MAX_U32 as u64) as f64 / MAX_U32) * 255.0).round() as u8
}

/// Reads the active main/sub color from a `SyncColorCircleUIState` payload.
pub fn color_from_circle_state(detail: &Value) -> Option<[u8; 3]> {
    let index = detail
        .get("CurrentColorIndex")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(1);
    let prefix = if index == 1 {
        "HSVColorSub"
    } else {
        "HSVColorMain"
    };
    let read_hsv = |prefix: &str| {
        Some((
            csp_u32_field(detail, &format!("{prefix}H"))?,
            csp_u32_field(detail, &format!("{prefix}S"))?,
            csp_u32_field(detail, &format!("{prefix}V"))?,
        ))
    };
    if let Some((h, s, v)) = read_hsv(prefix).or_else(|| read_hsv("HSVColor")) {
        return Some(csp_hsv_to_rgb(h, s, v));
    }
    Some([
        csp_rgb_field(csp_u32_field(detail, "CurrentColorRed")?),
        csp_rgb_field(csp_u32_field(detail, "CurrentColorGreen")?),
        csp_rgb_field(csp_u32_field(detail, "CurrentColorBlue")?),
    ])
}

pub fn build_command(command: &str, serial: u32, detail: &str) -> Vec<u8> {
    let body = format!(
        "$tcp_remote_command_protocol_version=1.0\x1e$command={command}\x1e$serial={serial}\x1e$detail={detail}\x1e"
    );
    let mut out = Vec::with_capacity(body.len() + 2);
    out.push(TYPE_CLIENT);
    out.extend_from_slice(body.as_bytes());
    out.push(TERM);
    out
}

/// Extract every complete record from `buf`, leaving any partial tail intact.
pub fn parse_messages(buf: &mut Vec<u8>) -> Vec<Message> {
    let mut out = Vec::new();
    loop {
        let Some(term) = buf.iter().position(|&byte| byte == TERM) else {
            break;
        };

        // Records may be coalesced; the record start is the last type marker
        // before the terminator.
        let mut start = 0usize;
        for index in (0..term).rev() {
            if matches!(buf[index], TYPE_CLIENT | TYPE_SUCCESS | TYPE_ERROR) {
                start = index;
                break;
            }
        }

        let raw = buf[start..=term].to_vec();
        buf.drain(..=term);
        if let Some(message) = parse_record(&raw) {
            out.push(message);
        }
    }
    out
}

fn parse_record(raw: &[u8]) -> Option<Message> {
    if raw.len() < 3 {
        return None;
    }
    let kind = match raw[0] {
        TYPE_CLIENT => MessageKind::Command,
        TYPE_SUCCESS => MessageKind::Success,
        TYPE_ERROR => MessageKind::Error,
        _ => MessageKind::Unknown,
    };
    let body = &raw[1..raw.len() - 1];

    let mut command = String::new();
    let mut serial = 0u32;
    let mut detail_text = String::new();

    for field in body.split(|&byte| byte == RS) {
        let text = String::from_utf8_lossy(field);
        let text = text.trim_start_matches('$');
        if let Some((key, value)) = text.split_once('=') {
            match key {
                "command" => command = value.to_owned(),
                "serial" => serial = value.trim().parse::<u32>().unwrap_or(0),
                "detail" => detail_text = value.to_owned(),
                _ => {}
            }
        }
    }

    let detail_text = detail_text
        .trim_end_matches(|c| c == '\u{1e}' || c == '\0')
        .trim();
    let detail = if detail_text.is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(detail_text).unwrap_or(Value::Null)
    };

    Some(Message {
        kind,
        command,
        serial,
        detail,
    })
}

pub fn session_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("OKLab Picker")
            .join("csp-session.json"),
    )
}

pub fn load_session() -> Option<Session> {
    let path = session_path()?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn save_session(session: &Session) {
    let Some(path) = session_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(session) {
        let _ = std::fs::write(path, bytes);
    }
}

pub fn clear_session() {
    if let Some(path) = session_path() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_qr_url(plain: &str) -> String {
        let encrypted = xor_cycle(plain.as_bytes(), &REMOTE_KEY);
        format!(
            "https://companion.clip-studio.com/rc/en-us?s={}",
            hex::encode(encrypted)
        )
    }

    #[test]
    fn formats_one_command_record() {
        let msg = build_command("TellHeartbeat", 7, r#"{"IdleTimerResetRequested":true}"#);
        assert_eq!(msg[0], TYPE_CLIENT);
        assert_eq!(*msg.last().unwrap(), TERM);

        let mut buf = msg;
        let parsed = parse_messages(&mut buf);
        assert_eq!(parsed.len(), 1);
        assert!(buf.is_empty());
        let parsed = &parsed[0];
        assert_eq!(parsed.kind, MessageKind::Command);
        assert_eq!(parsed.command, "TellHeartbeat");
        assert_eq!(parsed.serial, 7);
        assert_eq!(parsed.detail, json!({"IdleTimerResetRequested": true}));
    }

    #[test]
    fn parses_coalesced_and_partial_records() {
        let first = build_command("A", 1, "{}");
        let second = build_command("B", 2, "{}");
        let mut buf = Vec::new();
        buf.extend_from_slice(&first);
        buf.extend_from_slice(&second);
        buf.extend_from_slice(&[TYPE_CLIENT, b'$', b'p']);

        let parsed = parse_messages(&mut buf);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].command, "A");
        assert_eq!(parsed[1].serial, 2);
        assert_eq!(buf, vec![TYPE_CLIENT, b'$', b'p']);
    }

    #[test]
    fn parses_error_response() {
        let body =
            format!("$command=SetCurrentColor\x1e$serial=9\x1e$detail={{\"Reason\":\"No\"}}\x1e");
        let mut raw = vec![TYPE_ERROR];
        raw.extend_from_slice(body.as_bytes());
        raw.push(TERM);

        let parsed = parse_messages(&mut raw);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].kind, MessageKind::Error);
        assert_eq!(parsed[0].serial, 9);
        assert_eq!(parsed[0].detail["Reason"], "No");
    }

    #[test]
    fn decodes_and_obfuscates_pairing_payload() {
        let url = make_qr_url("192.168.1.10,10.0.0.5\t5678\tp4ssw0rd\tG#1:2022.12");
        let payload = decode_qr_url(&url).unwrap();
        assert_eq!(payload.ips, vec!["192.168.1.10", "10.0.0.5"]);
        assert_eq!(payload.port, 5678);
        assert_eq!(payload.password, "p4ssw0rd");
        assert_eq!(payload.generation, "G#1:2022.12");
        assert_eq!(
            payload.candidate_hosts(),
            vec!["127.0.0.1", "192.168.1.10", "10.0.0.5"]
        );
    }

    #[test]
    fn rejects_unrelated_qr_codes() {
        assert!(decode_qr_url("https://example.com/?s=00").is_err());
        assert!(decode_qr_url("https://companion.clip-studio.com/rc/en-us").is_err());
    }

    #[test]
    fn auth_token_is_reversible() {
        let token = obfuscate_auth("hunter2");
        let raw = hex::decode(token).unwrap();
        let plain = xor_cycle(&raw, &AUTH_KEY);
        assert_eq!(&plain, b"hunter2");
    }

    #[test]
    fn rgb_to_hsv_matches_primaries() {
        let (h, s, v) = rgb_to_hsv([255, 0, 0]);
        assert!((h - 0.0).abs() < 1e-5);
        assert!((s - 1.0).abs() < 1e-5);
        assert!((v - 1.0).abs() < 1e-5);

        let (h, s, v) = rgb_to_hsv([0, 0, 255]);
        assert!((h - 2.0 / 3.0).abs() < 1e-5);
        assert!((s - 1.0).abs() < 1e-5);
        assert!((v - 1.0).abs() < 1e-5);

        let (h, s, v) = rgb_to_hsv([128, 128, 128]);
        assert_eq!(h, 0.0);
        assert_eq!(s, 0.0);
        assert!((v - (128.0 / 255.0)).abs() < 1e-5);
    }

    #[test]
    fn csp_hsv_scaling_hits_u32_bounds() {
        assert_eq!(
            rgb_to_csp_hsv([255, 0, 0]),
            (0, 4_294_967_295, 4_294_967_295)
        );
        let (_, s, v) = rgb_to_csp_hsv([0, 0, 0]);
        assert_eq!((s, v), (0, 0));
    }

    #[test]
    fn csp_hsv_roundtrip_is_exact_for_8bit_colors() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [0x4C, 0x8D, 0xF6],
            [0x7A, 0x31, 0xC4],
            [0x12, 0x9E, 0x77],
        ] {
            let (h, s, v) = rgb_to_csp_hsv(rgb);
            assert_eq!(csp_hsv_to_rgb(h, s, v), rgb);
        }
    }

    #[test]
    fn reads_active_slot_color_from_circle_state() {
        let (red_h, red_s, red_v) = rgb_to_csp_hsv([255, 0, 0]);
        let (blue_h, blue_s, blue_v) = rgb_to_csp_hsv([0, 0, 255]);
        let mut state = json!({
            "CurrentColorIndex": 1,
            "HSVColorMainH": red_h, "HSVColorMainS": red_s, "HSVColorMainV": red_v,
            "HSVColorSubH": blue_h, "HSVColorSubS": blue_s, "HSVColorSubV": blue_v,
        });
        assert_eq!(color_from_circle_state(&state), Some([0, 0, 255]));

        state["CurrentColorIndex"] = json!(0);
        assert_eq!(color_from_circle_state(&state), Some([255, 0, 0]));
        assert_eq!(color_from_circle_state(&json!({})), None);
    }
}

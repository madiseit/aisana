//! T53.2: the calendar widget against a fake ICS server on 127.0.0.1 (no network, no real account): the file is read,
//! its events come out for the phone, and the errors never carry the secret link.

use aisana_core::calendar::{fetch, parse, Fixed, MAX_BYTES};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// 2026-12-11 08:00 UTC.
const NOW: i64 = 1_796_976_000;

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//fake//EN\r\n\
BEGIN:VEVENT\r\nUID:standup@fake\r\nDTSTART:20261211T100000Z\r\nDTEND:20261211T103000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:old@fake\r\nDTSTART:20261201T100000Z\r\nDTEND:20261201T110000Z\r\nSUMMARY:Gone\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

/// A one-request-per-connection HTTP server: `/cal.ics`, `/missing` (404), `/big` (over the limit), `/to-http` (a redirect
/// to plain http).
async fn server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let mut got = Vec::new();
                while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    got.extend_from_slice(&buf[..n]);
                }
                let request = String::from_utf8_lossy(&got);
                let target = request.split_whitespace().nth(1).unwrap_or("/");
                let path = target.split('?').next().unwrap_or("/").to_string();
                let head = |status: &str, len: usize, extra: &str| format!("HTTP/1.1 {status}\r\nContent-Length: {len}\r\n{extra}Connection: close\r\n\r\n");
                match path.as_str() {
                    "/cal.ics" => {
                        let _ = socket.write_all(format!("{}{ICS}", head("200 OK", ICS.len(), "Content-Type: text/calendar\r\n")).as_bytes()).await;
                    }
                    "/big" => {
                        let len = MAX_BYTES + 1;
                        let _ = socket.write_all(head("200 OK", len, "").as_bytes()).await;
                        let chunk = vec![b'x'; 64 * 1024];
                        let mut left = len;
                        while left > 0 {
                            let n = left.min(chunk.len());
                            if socket.write_all(&chunk[..n]).await.is_err() {
                                return;
                            }
                            left -= n;
                        }
                    }
                    "/to-http" => {
                        let _ = socket.write_all(head("302 Found", 0, &format!("Location: http://127.0.0.1:{port}/cal.ics\r\n")).as_bytes()).await;
                    }
                    _ => {
                        let _ = socket.write_all(head("404 Not Found", 0, "").as_bytes()).await;
                    }
                }
            });
        }
    });
    port
}

#[tokio::test]
async fn the_file_of_the_calendar_is_read_and_its_coming_events_reach_the_phone() {
    let port = server().await;
    let text = fetch(&format!("http://127.0.0.1:{port}/cal.ics")).await.expect("the fake calendar answers");
    let calendar = parse(&text).expect("the file parses");
    let (events, _) = calendar.upcoming(NOW, &Fixed(0));
    let titles: Vec<(&str, &str)> = events.iter().map(|e| (e.title.as_str(), e.start_time.as_str())).collect();
    assert_eq!(titles, [("Standup", "10:00")], "the past event is not shown");
}

#[tokio::test]
async fn the_errors_of_the_calendar_never_hold_its_secret_link() {
    let port = server().await;
    let secret = "private-token-1234";
    for (path, want) in [("missing", "The calendar answered HTTP 404"), ("big", "The calendar is too large"), ("to-http", "The calendar did not answer")] {
        let link = format!("http://127.0.0.1:{port}/{path}?key={secret}");
        let err = fetch(&link).await.expect_err(path);
        assert_eq!(err, want, "{path}");
        assert!(!err.contains(secret) && !err.contains("127.0.0.1"), "{path}: {err}");
    }
    // Nothing listens: the same plain words.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert_eq!(fetch(&format!("http://127.0.0.1:{free}/cal.ics?key={secret}")).await.unwrap_err(), "The calendar did not answer");
}

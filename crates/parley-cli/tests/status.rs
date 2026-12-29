use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Command;

#[test]
fn status_displays_only_counts_even_when_the_server_returns_untrusted_text() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let responder = std::thread::spawn(move || {
        for (status, body) in [
            (
                "200 OK",
                r#"{"username":"private","joined":"2026-01-01T00:00:00Z","operator":false,"counts":{"inbox":3,"needs_approval":1,"needs_follow_up":2,"resolved":99}}"#,
            ),
            ("401 Unauthorized", "private"),
            ("500 Internal Server Error", r#"{"message":"private"}"#),
            ("200 OK", "private"),
        ] {
            let (mut stream, _) = server.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            assert_eq!(lines.next().unwrap(), "GET /api/me HTTP/1.1");
            assert!(
                lines
                    .by_ref()
                    .take_while(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .iter()
                    .any(|l| l.eq_ignore_ascii_case("authorization: Bearer test-only"))
            );
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let isolated_home = std::env::current_exe().unwrap().join("no-config");
    for code in [0, 3, 1, 1] {
        let result = Command::new(env!("CARGO_BIN_EXE_parley"))
            .arg("status")
            .env("HOME", &isolated_home)
            .env("XDG_CONFIG_HOME", &isolated_home)
            .env("PARLEY_URL", &url)
            .env("PARLEY_TOKEN", "test-only")
            .env("NO_PROXY", "127.0.0.1")
            .env_remove("RUST_LOG")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code));
        let expected = if code == 0 {
            "Inbox: 3\nNeeds approval: 1\nNeeds follow-up: 2\n"
        } else {
            ""
        };
        assert_eq!(result.stdout, expected.as_bytes());
        assert!(!String::from_utf8_lossy(&result.stderr).contains("private"));
    }
    responder.join().unwrap();
}

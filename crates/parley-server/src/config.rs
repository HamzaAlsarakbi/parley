use anyhow::{Context, Result, bail};
use base64::Engine;
use p256::ecdsa::SigningKey;
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use rand::RngCore;
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

pub const DEFAULT_WEBHOOK_ALLOWLIST: &[&str] = &[
    "discord.com",
    "discordapp.com",
    "api.telegram.org",
    "ntfy.sh",
];

#[derive(Debug, Clone)]
pub struct Config {
    pub public_url: Url,
    pub public_origin: String,
    pub rp_id: String,
    pub is_localhost: bool,
    pub data_dir: PathBuf,
    pub listen: String,
    pub client_ip_header: Option<String>,
    pub webhook_allowlist: Vec<String>,
    pub vapid_subject: String,
    pub vapid_public_key_b64: String,
    pub secret_key: [u8; 32],
    pub build_number: String,
    pub build_commit: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let public_url_raw = std::env::var("PARLEY_PUBLIC_URL")
            .unwrap_or_else(|_| "http://localhost:8080".to_string());
        let data_dir = PathBuf::from(
            std::env::var("PARLEY_DATA_DIR").unwrap_or_else(|_| "./.data".to_string()),
        );
        let listen = std::env::var("PARLEY_LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
        let client_ip_header = std::env::var("PARLEY_CLIENT_IP_HEADER")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let webhook_allowlist = match std::env::var("PARLEY_WEBHOOK_ALLOWLIST") {
            Ok(raw) if !raw.trim().is_empty() => raw
                .split(',')
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
            _ => DEFAULT_WEBHOOK_ALLOWLIST
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        let vapid_subject =
            std::env::var("PARLEY_VAPID_SUBJECT").unwrap_or_else(|_| public_url_raw.clone());

        Self::build(
            &public_url_raw,
            data_dir,
            listen,
            client_ip_header,
            webhook_allowlist,
            vapid_subject,
        )
    }

    pub fn build(
        public_url_raw: &str,
        data_dir: PathBuf,
        listen: String,
        client_ip_header: Option<String>,
        webhook_allowlist: Vec<String>,
        vapid_subject: String,
    ) -> Result<Self> {
        let public_url = Url::parse(public_url_raw.trim_end_matches('/'))
            .with_context(|| format!("invalid PARLEY_PUBLIC_URL: {public_url_raw}"))?;
        let host = public_url
            .host_str()
            .ok_or_else(|| anyhow::anyhow!("PARLEY_PUBLIC_URL missing host"))?
            .to_ascii_lowercase();
        let is_localhost = host == "localhost" || host == "127.0.0.1";
        if public_url.scheme() != "https" && !is_localhost {
            bail!(
                "refusing non-HTTPS PARLEY_PUBLIC_URL '{}' (only localhost/127.0.0.1 may use http)",
                public_url_raw
            );
        }
        let public_origin = public_url.origin().ascii_serialization();

        fs::create_dir_all(&data_dir)
            .with_context(|| format!("creating PARLEY_DATA_DIR {}", data_dir.display()))?;

        let secret_key = load_or_create_secret_key(&data_dir.join("secret.key"))?;
        let vapid_public_key_b64 = load_or_create_vapid_key(&data_dir.join("vapid.key"))?;

        Ok(Self {
            public_url,
            public_origin,
            rp_id: host,
            is_localhost,
            data_dir,
            listen,
            client_ip_header,
            webhook_allowlist,
            vapid_subject,
            vapid_public_key_b64,
            secret_key,
            build_number: option_env!("PARLEY_BUILD_NUMBER")
                .unwrap_or("dev")
                .to_string(),
            build_commit: option_env!("PARLEY_BUILD_COMMIT")
                .unwrap_or("local")
                .to_string(),
        })
    }

    pub fn session_cookie_name(&self) -> &'static str {
        if self.is_localhost {
            "parley_session"
        } else {
            "__Host-parley_session"
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("parley.db")
    }
}

fn load_or_create_secret_key(path: &Path) -> Result<[u8; 32]> {
    if path.exists() {
        let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
    }
    let mut key = [0u8; 32];
    rand::rng().fill_bytes(&mut key);
    write_private_file(path, &key)?;
    Ok(key)
}

fn load_or_create_vapid_key(path: &Path) -> Result<String> {
    let signing_key = if path.exists() {
        let pem =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        use p256::pkcs8::DecodePrivateKey;
        SigningKey::from_pkcs8_pem(&pem).context("parsing vapid.key PEM")?
    } else {
        let mut bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        let key = SigningKey::from_slice(&bytes).context("generating P-256 VAPID signing key")?;
        let pem = key
            .to_pkcs8_pem(LineEnding::LF)
            .context("encoding vapid.key PEM")?;
        write_private_file(path, pem.as_bytes())?;
        key
    };
    let pub_point = signing_key.verifying_key().to_sec1_point(false);
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(pub_point.as_bytes()))
}

fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_localhost_http() {
        let tmp = tempfile::tempdir().unwrap();
        let err = Config::build(
            "http://parley.example.com",
            tmp.path().to_path_buf(),
            "127.0.0.1:0".into(),
            None,
            vec![],
            "mailto:test@example.com".into(),
        );
        assert!(err.is_err());
    }

    #[test]
    fn localhost_uses_unprefixed_cookie_and_https_uses_host_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let local = Config::build(
            "http://localhost:8080",
            tmp.path().to_path_buf(),
            "127.0.0.1:0".into(),
            None,
            vec![],
            "http://localhost:8080".into(),
        )
        .unwrap();
        assert_eq!(local.session_cookie_name(), "parley_session");

        let prod = Config::build(
            "https://parley.hamzaalsarakbi.com",
            tmp.path().to_path_buf(),
            "0.0.0.0:8080".into(),
            None,
            vec![],
            "https://parley.hamzaalsarakbi.com".into(),
        )
        .unwrap();
        assert_eq!(prod.session_cookie_name(), "__Host-parley_session");
    }

    #[test]
    fn vapid_key_persists_and_encodes_uncompressed_sec1_point() {
        let tmp = tempfile::tempdir().unwrap();
        let first = Config::build(
            "http://localhost:8080",
            tmp.path().to_path_buf(),
            "127.0.0.1:0".into(),
            None,
            vec![],
            "http://localhost:8080".into(),
        )
        .unwrap();

        let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&first.vapid_public_key_b64)
            .unwrap();
        assert_eq!(decoded.len(), 65);
        assert_eq!(decoded[0], 0x04);

        let second = Config::build(
            "http://localhost:8080",
            tmp.path().to_path_buf(),
            "127.0.0.1:0".into(),
            None,
            vec![],
            "http://localhost:8080".into(),
        )
        .unwrap();
        assert_eq!(first.vapid_public_key_b64, second.vapid_public_key_b64);
    }

    #[test]
    fn vapid_key_loads_existing_pkcs8_pem_fixture() {
        // Deterministic non-secret P-256 key (scalar 0x11 * 32) encoded by p256 0.13.
        const FIXTURE_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgERERERERERERERER
ERERERERERERERERERERERERERGhRANCAAQCF+YX8LZEOSgnj5aZnmmiOk8sFSvf
bWzfZuW4AoLU7RlKfevLl3EtLdo8qFqodlpW9F/HWFmWUvKJfGUwbleU
-----END PRIVATE KEY-----
";
        const EXPECTED_PUB_B64: &str = "BAIX5hfwtkQ5KCePlpmeaaI6TywVK99tbN9m5bgCgtTtGUp968uXcS0t2jyoWqh2Wlb0X8dYWZZS8ol8ZTBuV5Q";

        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("vapid.key"), FIXTURE_PEM).unwrap();

        let cfg = Config::build(
            "http://localhost:8080",
            tmp.path().to_path_buf(),
            "127.0.0.1:0".into(),
            None,
            vec![],
            "http://localhost:8080".into(),
        )
        .unwrap();
        assert_eq!(cfg.vapid_public_key_b64, EXPECTED_PUB_B64);
    }
}

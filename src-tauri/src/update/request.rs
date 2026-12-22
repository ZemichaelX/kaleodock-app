//! The only two requests an update makes: the manifest and the installer.
//! Neither says anything about the user, the PC or the version that runs
//! (docs/decisions.md): the plugin's own `User-Agent` names a version, so
//! ours takes its place, and an address the plugin would write the version
//! or the PC into isn't used.

use std::time::Duration;

use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Updater, UpdaterExt};

const MANIFEST_WITHIN: Duration = Duration::from_secs(30);

/// `KALEO_UPDATE_URL`, if it can be used: https, and without the plugin's
/// placeholders (`{{current_version}}`, `{{target}}`, `{{arch}}`,
/// `{{bundle_type}}`).
pub fn address(url: &str) -> Option<Url> {
    let url = Url::parse(url).ok()?;
    let filled_in = ["{{", "%7B%7B"]
        .iter()
        .any(|open| url.as_str().contains(open));
    (url.scheme() == "https" && !filled_in).then_some(url)
}

/// What asks `url` for the manifest, and then downloads what it names.
pub fn updater<R: Runtime>(
    app: &AppHandle<R>,
    url: Url,
    key: &str,
) -> tauri_plugin_updater::Result<Updater> {
    app.updater_builder()
        .pubkey(key)
        .endpoints(vec![url])?
        .header("User-Agent", "KaleoDock")?
        .timeout(MANIFEST_WITHIN)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;

    #[test]
    fn only_a_plain_https_address_is_used() {
        assert!(address("https://example.com/kaleo/latest.json").is_some());
        for refused in [
            "",
            "latest.json",
            "http://example.com/latest.json",
            "https://example.com/{{current_version}}/latest.json",
            "https://example.com/latest.json?os={{target}}",
            "https://example.com/latest.json?os=%7B%7Barch%7D%7D",
        ] {
            assert!(address(refused).is_none(), "{refused}");
        }
    }

    /// Answers one request with `body` and returns it, line by line.
    fn answer(server: &TcpListener, body: &str) -> io::Result<Vec<String>> {
        let (mut stream, _) = server.accept()?;
        let mut lines = Vec::new();
        for line in BufReader::new(stream.try_clone()?).lines() {
            let line = line?;
            if line.is_empty() {
                break;
            }
            lines.push(line.to_lowercase());
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )?;
        lines[1..].sort();
        Ok(lines)
    }

    /// Word for word what goes out, so nothing can join it unseen.
    #[test]
    fn the_requests_name_no_version_and_no_pc() -> Result<(), Box<dyn std::error::Error>> {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let host = server.local_addr()?.to_string();
        let manifest =
            format!(r#"{{"version":"99.0.0","url":"http://{host}/setup.exe","signature":""}}"#);
        let answers = std::thread::spawn(move || -> io::Result<_> {
            Ok((answer(&server, &manifest)?, answer(&server, "installer")?))
        });

        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        // As in tauri.conf.json.
        context.config_mut().plugins.0.insert(
            "updater".into(),
            serde_json::json!({ "pubkey": "", "endpoints": [] }),
        );
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)?;
        let updater = updater(
            app.handle(),
            format!("http://{host}/latest.json").parse()?,
            "",
        )?;
        tauri::async_runtime::block_on(async {
            let update = updater.check().await?.ok_or("no update")?;
            // Unsigned, so it is refused once it is here.
            assert!(update.download(|_, _| {}, || {}).await.is_err());
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;

        let (manifest, installer) = answers.join().map_err(|_| "the server stopped")??;
        let host = format!("host: {host}");
        assert_eq!(
            manifest,
            [
                "get /latest.json http/1.1",
                "accept: application/json",
                &host,
                "user-agent: kaleodock",
            ]
        );
        assert_eq!(
            installer,
            [
                "get /setup.exe http/1.1",
                "accept: application/octet-stream",
                &host,
                "user-agent: kaleodock",
            ]
        );
        Ok(())
    }
}

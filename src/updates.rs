use eframe::egui::{Context, OpenUrl};
use semver::Version;
use std::{io::Read, sync::mpsc, thread};

const LATEST: &str = "https://api.github.com/repos/quarterpound/living-room/releases/latest";
const PACKAGE: &str = "LivingRoom-Windows-x64.zip";
const INVALID: &str = "Invalid release";
type Check = Result<Option<Version>, &'static str>;

#[derive(Default)]
pub enum Updates {
    #[default]
    Idle,
    Checking(mpsc::Receiver<Check>),
    Current,
    Available(Version),
    Failed(&'static str),
}

impl Updates {
    pub fn select(&mut self, ctx: &Context) {
        match self {
            Self::Checking(_) => return,
            Self::Available(version) => {
                // Only open this repository. Never follow a URL supplied by release metadata.
                ctx.open_url(OpenUrl::new_tab(format!(
                    "{}/releases/tag/v{version}",
                    env!("CARGO_PKG_REPOSITORY")
                )));
                return;
            }
            _ => {}
        }

        let (tx, rx) = mpsc::channel();
        *self = Self::Checking(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(check());
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Self::Checking(rx) = self {
            *self = match rx.try_recv() {
                Ok(Ok(Some(version))) => Self::Available(version),
                Ok(Ok(None)) => Self::Current,
                Ok(Err(error)) => Self::Failed(error),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Self::Failed("Check interrupted"),
            }
        }
    }

    pub fn row(&self) -> (&'static str, String) {
        match self {
            Self::Idle => ("Check for updates", "GitHub".into()),
            Self::Checking(_) => ("Checking for updates…", String::new()),
            Self::Current => ("Check for updates", "Up to date".into()),
            Self::Available(version) => ("View release on GitHub", format!("v{version}")),
            Self::Failed(error) => ("Check again", error.to_string()),
        }
    }
}

fn check() -> Check {
    let response = minreq::get(LATEST)
        .with_header(
            "User-Agent",
            concat!("Living-Room/", env!("CARGO_PKG_VERSION")),
        )
        .with_header("Accept", "application/vnd.github+json")
        .with_timeout(10)
        .with_follow_redirects(false)
        .with_max_headers_size(32 * 1024)
        .send_lazy()
        .map_err(|_| "Cannot reach GitHub")?;
    match response.status_code {
        200 => {
            let release =
                serde_json::from_reader(Read::take(response, 512 * 1024)).map_err(|_| INVALID)?;
            compare(&release, env!("CARGO_PKG_VERSION"))
        }
        403 | 429 => Err("Try again later"),
        404 => Err("No release found"),
        _ => Err("GitHub unavailable"),
    }
}

fn compare(release: &serde_json::Value, installed: &str) -> Check {
    let tag = release["tag_name"]
        .as_str()
        .and_then(|name| name.strip_prefix('v'))
        .ok_or(INVALID)?;
    let latest = Version::parse(tag).map_err(|_| INVALID)?;
    if release["draft"] != false
        || release["prerelease"] != false
        || !latest.pre.is_empty()
        || !latest.build.is_empty()
    {
        return Err(INVALID);
    }
    if latest
        .cmp_precedence(&Version::parse(installed).map_err(|_| INVALID)?)
        .is_le()
    {
        return Ok(None);
    }
    if !release["assets"].as_array().is_some_and(|assets| {
        assets
            .iter()
            .any(|a| a["name"] == PACKAGE && a["state"] == "uploaded")
    }) {
        return Err("Windows build pending");
    }
    Ok(Some(latest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release() -> serde_json::Value {
        json!({"tag_name":"v0.10.0", "draft":false, "prerelease":false,
            "assets":[{"name":PACKAGE,"state":"uploaded"}]})
    }

    #[test]
    fn compares_numeric_versions_without_offering_downgrades() {
        assert_eq!(
            compare(&release(), "0.9.9"),
            Ok(Some(Version::new(0, 10, 0)))
        );
        assert_eq!(compare(&release(), "0.10.0"), Ok(None));
        assert_eq!(compare(&release(), "1.0.0"), Ok(None));
    }

    #[test]
    fn requires_a_stable_release_with_a_finished_windows_build() {
        for tag in ["v1.0.0-rc.2", "not-a-version", "v2.0.0/other"] {
            let mut item = release();
            item["tag_name"] = json!(tag);
            assert!(compare(&item, "0.1.0").is_err());
        }
        for field in ["draft", "prerelease"] {
            let mut item = release();
            item[field] = json!(true);
            assert!(compare(&item, "0.1.0").is_err());
        }
        let mut item = release();
        item["assets"][0]["state"] = json!("new");
        assert!(compare(&item, "0.1.0").is_err());
    }

    #[test]
    fn only_explicit_selection_opens_the_release_page() {
        let ctx = Context::default();
        let (tx, rx) = mpsc::channel();
        let mut updates = Updates::Checking(rx);
        updates.select(&ctx);
        tx.send(compare(&release(), "0.1.0")).unwrap();
        let frame = ctx.run(Default::default(), |_| updates.poll());
        assert!(frame.platform_output.commands.is_empty());
        let frame = ctx.run(Default::default(), |ctx| updates.select(ctx));
        assert!(matches!(&frame.platform_output.commands[..],
            [eframe::egui::OutputCommand::OpenUrl(url)]
            if url.url == "https://github.com/quarterpound/living-room/releases/tag/v0.10.0"));
    }

    #[test]
    #[ignore = "contacts the public GitHub Releases API"]
    fn live_release_check() {
        println!(
            "Update result: {:?}",
            check().expect("GitHub stable release")
        );
    }
}

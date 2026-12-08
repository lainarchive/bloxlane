use anyhow::{ensure, Result};

pub fn is_roblox_uri(arg: &str) -> bool {
    arg.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("roblox-player") || scheme.eq_ignore_ascii_case("roblox")
    })
}

pub struct LaunchUri<'a> {
    pub argument: &'a str,
    pub channel: Option<&'a str>,
}

pub fn valid_channel(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

pub fn parse(uri: &str) -> Result<LaunchUri<'_>> {
    ensure!(
        is_roblox_uri(uri)
            && uri
                .split_once(':')
                .is_some_and(|(_, body)| !body.is_empty())
            && uri.len() < 16_384
            && !uri
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '"'),
        "Invalid Roblox launch link"
    );
    let channel = uri.split('+').skip(1).find_map(|field| {
        let (name, value) = field.split_once(':')?;
        name.eq_ignore_ascii_case("channel").then_some(value)
    });
    ensure!(
        channel.is_none_or(valid_channel),
        "Invalid Roblox update channel in launch link"
    );
    Ok(LaunchUri {
        argument: uri,
        channel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_opaque_launch_tokens_and_reads_channel() {
        let link = "roblox-player:1+launchmode:play+gameinfo:test%2Btoken+placelauncherurl:https%3A%2F%2Fwww.roblox.com+Channel:ZLive";
        let launch = parse(link).unwrap();
        assert_eq!(launch.argument, link);
        assert_eq!(launch.channel, Some("ZLive"));
        assert!(parse("Roblox://experiences/start?placeId=123")
            .unwrap()
            .channel
            .is_none());
    }

    #[test]
    fn rejects_other_schemes_and_malformed_channel() {
        for link in [
            "roblox-studio:1",
            "roblox-player:",
            "roblox-player:1 -task",
            "roblox-player:1+channel:../other",
        ] {
            assert!(parse(link).is_err());
        }
    }
}

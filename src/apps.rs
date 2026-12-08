const ICON_CDN: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/png";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Browser,
    Music,
    Video,
    Code,
    Design,
    Stream,
    Chat,
    Assistant,
    Work,
    Files,
    Other,
}

struct Known {
    pattern: &'static str,
    kind: Kind,
    icon: Option<&'static str>,
}

const fn known(pattern: &'static str, kind: Kind, icon: Option<&'static str>) -> Known {
    Known { pattern, kind, icon }
}

const CATALOGUE: &[Known] = &[
    known("zen.exe", Kind::Browser, Some("zen-browser")),
    known("chrome.exe", Kind::Browser, Some("google-chrome")),
    known("firefox.exe", Kind::Browser, Some("firefox")),
    known("msedge.exe", Kind::Browser, Some("microsoft-edge")),
    known("brave.exe", Kind::Browser, Some("brave")),
    known("opera.exe", Kind::Browser, Some("opera")),
    known("vivaldi.exe", Kind::Browser, Some("vivaldi")),
    known("librewolf.exe", Kind::Browser, Some("librewolf")),
    known("floorp.exe", Kind::Browser, Some("floorp")),
    known("browser.exe", Kind::Browser, None),
    known("arc.exe", Kind::Browser, None),
    known("thorium.exe", Kind::Browser, None),
    known("spotify.exe", Kind::Music, Some("spotify")),
    known("applemusic.exe", Kind::Music, Some("apple-music")),
    known("deezer.exe", Kind::Music, Some("deezer")),
    known("tidal.exe", Kind::Music, Some("tidal")),
    known("aimp.exe", Kind::Music, None),
    known("foobar2000.exe", Kind::Music, None),
    known("yandexmusic.exe", Kind::Music, None),
    known("vlc.exe", Kind::Video, None),
    known("mpv.exe", Kind::Video, None),
    known("potplayermini64.exe", Kind::Video, None),
    known("mpc-hc64.exe", Kind::Video, None),
    known("mpc-be64.exe", Kind::Video, None),
    known("code.exe", Kind::Code, Some("visual-studio-code")),
    known("cursor.exe", Kind::Code, None),
    known("windsurf.exe", Kind::Code, None),
    known("zed.exe", Kind::Code, None),
    known("devenv.exe", Kind::Code, None),
    known("sublime_text.exe", Kind::Code, None),
    known("notepad++.exe", Kind::Code, None),
    known("idea64.exe", Kind::Code, None),
    known("pycharm64.exe", Kind::Code, None),
    known("webstorm64.exe", Kind::Code, None),
    known("rider64.exe", Kind::Code, None),
    known("rustrover64.exe", Kind::Code, None),
    known("clion64.exe", Kind::Code, None),
    known("goland64.exe", Kind::Code, None),
    known("studio64.exe", Kind::Code, None),
    known("windowsterminal.exe", Kind::Code, Some("terminal")),
    known("powershell.exe", Kind::Code, Some("powershell")),
    known("pwsh.exe", Kind::Code, Some("powershell")),
    known("unity.exe", Kind::Code, Some("unity")),
    known("godot*", Kind::Code, Some("godot")),
    known("githubdesktop.exe", Kind::Code, Some("github")),
    known("figma.exe", Kind::Design, Some("figma")),
    known("blender.exe", Kind::Design, Some("blender")),
    known("photoshop.exe", Kind::Design, None),
    known("illustrator.exe", Kind::Design, None),
    known("afterfx.exe", Kind::Design, None),
    known("adobe premiere pro.exe", Kind::Design, None),
    known("resolve.exe", Kind::Design, None),
    known("krita.exe", Kind::Design, None),
    known("aseprite.exe", Kind::Design, None),
    known("gimp*", Kind::Design, Some("gimp")),
    known("obs64.exe", Kind::Stream, None),
    known("streamlabs obs.exe", Kind::Stream, None),
    known("discord.exe", Kind::Chat, Some("discord")),
    known("telegram.exe", Kind::Chat, Some("telegram")),
    known("whatsapp.exe", Kind::Chat, Some("whatsapp")),
    known("slack.exe", Kind::Chat, Some("slack")),
    known("ms-teams.exe", Kind::Chat, Some("microsoft-teams")),
    known("teams.exe", Kind::Chat, Some("microsoft-teams")),
    known("zoom.exe", Kind::Chat, Some("zoom")),
    known("skype.exe", Kind::Chat, Some("skype")),
    known("viber.exe", Kind::Chat, Some("viber")),
    known("claude.exe", Kind::Assistant, Some("claude-ai")),
    known("chatgpt.exe", Kind::Assistant, Some("chatgpt")),
    known("notion.exe", Kind::Work, Some("notion")),
    known("obsidian.exe", Kind::Work, Some("obsidian")),
    known("winword.exe", Kind::Work, Some("microsoft-word")),
    known("excel.exe", Kind::Work, Some("microsoft-excel")),
    known("powerpnt.exe", Kind::Work, None),
    known("onenote.exe", Kind::Work, None),
    known("explorer.exe", Kind::Files, None),
    known("steam.exe", Kind::Other, Some("steam")),
    known("epicgameslauncher.exe", Kind::Other, Some("epic-games")),
    known("robloxplayerbeta.exe", Kind::Other, Some("roblox")),
    known("minecraftlauncher.exe", Kind::Other, Some("minecraft")),
];

fn lookup(exe: &str) -> Option<&'static Known> {
    CATALOGUE.iter().find(|k| match k.pattern.strip_suffix('*') {
        Some(prefix) => exe.starts_with(prefix),
        None => k.pattern == exe,
    })
}

impl Kind {
    pub fn of(exe: &str) -> Self {
        lookup(exe).map_or(Kind::Other, |k| k.kind)
    }
}

pub fn icon_url(exe: &str) -> Option<String> {
    lookup(exe).and_then(|k| k.icon).map(|slug| format!("{ICON_CDN}/{slug}.png"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_apps_and_finds_icons() {
        assert_eq!(Kind::of("zen.exe"), Kind::Browser);
        assert_eq!(Kind::of("gimp-2.10.exe"), Kind::Design);
        assert_eq!(Kind::of("unknown.exe"), Kind::Other);
        assert_eq!(icon_url("claude.exe").unwrap(), format!("{ICON_CDN}/claude-ai.png"));
        assert!(icon_url("explorer.exe").is_none());
    }
}

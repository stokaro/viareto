use std::collections::HashSet;

use super::*;
use crate::ports::fake::slack;

fn link(text: &str) -> Link {
    Link::parse(text).unwrap()
}

fn service(text: &str) -> Option<&'static Service> {
    Service::of(&link(text)).next()
}

/// What the app of a service without workspaces gets.
fn own(service: &Service, text: &str) -> Result<String, Refused> {
    let own = service.own_link(&link(text), &Workspaces::None, None);
    own.map(|link| link.to_string())
}

/// A web link, the service and the link for the app.
const OPEN_IN_THE_APP: &[(&str, &str, &str)] = &[
    (
        "zoom",
        "https://zoom.us/j/81234567890",
        "zoommtg://zoom.us/join?action=join&confno=81234567890",
    ),
    (
        "zoom",
        "https://us02web.zoom.us/j/81234567890?pwd=aB3%2Bx.1#success",
        "zoommtg://us02web.zoom.us/join?action=join&confno=81234567890&pwd=aB3%2Bx.1",
    ),
    (
        "zoom",
        "https://example-company.zoom.us/w/81234567890?pwd=abc",
        "zoommtg://example-company.zoom.us/join?action=join&confno=81234567890&pwd=abc",
    ),
    (
        "zoom",
        "https://agency.zoomgov.com/j/1612345678",
        "zoommtg://agency.zoomgov.com/join?action=join&confno=1612345678",
    ),
    (
        "teams",
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=%7b%22Tid%22%3a%221%22%7d",
        "msteams:/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=%7b%22Tid%22%3a%221%22%7d",
    ),
    (
        "teams",
        "https://teams.cloud.microsoft/meet/2345678901234?p=abcd",
        "msteams:/meet/2345678901234?p=abcd",
    ),
    (
        "teams",
        "https://teams.live.com/meet/9345678901234?p=abcd",
        "msteams:/meet/9345678901234?fqdn=teams.live.com&p=abcd",
    ),
    (
        "facetime",
        "https://facetime.apple.com/join#v=1&p=A&k=B",
        "facetime-open-link://?link=https%3A%2F%2Ffacetime.apple.com%2Fjoin%23v%3D1%26p%3DA%26k%3DB",
    ),
    (
        "slack",
        "https://app.slack.com/client/T06AGC46Q/C07345NC8",
        "slack://channel?team=T06AGC46Q&id=C07345NC8",
    ),
    (
        "slack",
        "https://app.slack.com/client/T06AGC46Q",
        "slack://open?team=T06AGC46Q",
    ),
    (
        "discord",
        "https://discord.com/channels/1/2/3",
        "discord://-/channels/1/2/3",
    ),
    (
        "discord",
        "https://discord.gg/abc",
        "discord://-/invite/abc",
    ),
    (
        "telegram",
        "https://t.me/telegram",
        "tg://resolve?domain=telegram",
    ),
    (
        "telegram",
        "https://t.me/telegram/100?single",
        "tg://resolve?domain=telegram&post=100&single",
    ),
    (
        "telegram",
        "https://t.me/examplebot?start=a-b_c",
        "tg://resolve?domain=examplebot&start=a-b_c",
    ),
    (
        "telegram",
        "https://t.me/examplebot/shop?startapp=x",
        "tg://resolve?domain=examplebot&appname=shop&startapp=x",
    ),
    (
        "telegram",
        "https://t.me/c/1234567890/12/345",
        "tg://privatepost?channel=1234567890&post=345&thread=12",
    ),
    (
        "telegram",
        "https://t.me/+AbC-1_x",
        "tg://join?invite=AbC-1_x",
    ),
    (
        "telegram",
        "https://t.me/joinchat/AbC-1_x",
        "tg://join?invite=AbC-1_x",
    ),
    (
        "telegram",
        "https://t.me/+15551234567?text=Hi",
        "tg://resolve?phone=15551234567&text=Hi",
    ),
    (
        "telegram",
        "https://t.me/share/url?url=https%3A%2F%2Fexample.com&text=a%26b",
        "tg://msg_url?url=https%3A%2F%2Fexample.com&text=a%26b",
    ),
    (
        "telegram",
        "https://telegram.me/addstickers/Animals",
        "tg://addstickers?set=Animals",
    ),
    (
        "whatsapp",
        "https://wa.me/15551234567?text=Hi%20there&utm=1",
        "whatsapp://send/?phone=15551234567&text=Hi%20there",
    ),
    (
        "whatsapp",
        "https://api.whatsapp.com/send?text=Hi&phone=15551234567",
        "whatsapp://send/?phone=15551234567&text=Hi",
    ),
    (
        "whatsapp",
        "https://chat.whatsapp.com/AbCdEf123",
        "whatsapp://chat/?code=AbCdEf123",
    ),
    (
        "signal",
        "https://signal.me/#p/+15551234567",
        "sgnl://signal.me/#p/+15551234567",
    ),
    (
        "signal",
        "https://signal.group/#CjQKIA",
        "sgnl://signal.group/#CjQKIA",
    ),
    (
        "figma",
        "https://www.figma.com/design/AbC123/A-Page?node-id=1-2&t=x",
        "figma://design/AbC123/A-Page?node-id=1-2&t=x",
    ),
    (
        "notion",
        "https://www.notion.so/team/A-Page-0123456789abcdef0123456789abcdef?pvs=4",
        "notion://www.notion.so/team/A-Page-0123456789abcdef0123456789abcdef?pvs=4",
    ),
    (
        "linear",
        "https://linear.app/example/issue/ENG-123/a-title",
        "linear://linear.app/example/issue/ENG-123/a-title",
    ),
    (
        "todoist",
        "https://app.todoist.com/app/task/6XR4GqQQCW6Gv9h4",
        "todoist://task?id=6XR4GqQQCW6Gv9h4",
    ),
    (
        "todoist",
        "https://app.todoist.com/app/today",
        "todoist://today",
    ),
    (
        "asana",
        "https://app.asana.com/0/1200000000001/1200000000002",
        "asanadesktop:///app/0/1200000000001/1200000000002",
    ),
    (
        "clickup",
        "https://app.clickup.com/t/abc123",
        "clickup://t/abc123",
    ),
    (
        "clickup",
        "https://app.clickup.com/9012345/v/li/901?pr=1",
        "clickup://9012345/v/li/901?pr=1",
    ),
    (
        "workflowy",
        "https://workflowy.com/#/0123456789ab",
        "workflowy://workflowy.com/#/0123456789ab",
    ),
    (
        "evernote",
        "https://www.evernote.com/shard/s12/nl/76136038/0ab1-2c/",
        "evernote:///view/76136038/s12/0ab1-2c/0ab1-2c/",
    ),
    (
        "spotify",
        "https://open.spotify.com/track/6rqhFgbbKwnb9MLmUQDhG6?si=1",
        "spotify:track:6rqhFgbbKwnb9MLmUQDhG6",
    ),
    (
        "spotify",
        "https://open.spotify.com/intl-pt-br/album/6rqhFgbbKwnb9MLmUQDhG6",
        "spotify:album:6rqhFgbbKwnb9MLmUQDhG6",
    ),
    (
        "apple-music",
        "https://music.apple.com/us/album/a-title/1440857781?i=1440857795",
        "music://music.apple.com/us/album/a-title/1440857781?i=1440857795",
    ),
    (
        "tidal",
        "https://tidal.com/browse/track/251380837",
        "tidal://track/251380837",
    ),
    (
        "tidal",
        "https://tidal.com/album/251380837/u",
        "tidal://album/251380837",
    ),
    (
        "deezer",
        "https://www.deezer.com/en/track/3135556",
        "deezer://www.deezer.com/track/3135556",
    ),
    (
        "apple-podcasts",
        "https://podcasts.apple.com/us/podcast/a-title/id1042283903?i=1",
        "podcasts://podcasts.apple.com/us/podcast/a-title/id1042283903?i=1",
    ),
    (
        "apple-tv",
        "https://tv.apple.com/us/show/a-title/umc.cmc.1",
        "videos://tv.apple.com/us/show/a-title/umc.cmc.1",
    ),
    (
        "steam",
        "https://store.steampowered.com/app/440/Team_Fortress_2/",
        "steam://store/440",
    ),
    (
        "app-store",
        "https://apps.apple.com/us/app/xcode/id497799835?mt=12",
        "macappstore://apps.apple.com/us/app/xcode/id497799835?mt=12",
    ),
    (
        "microsoft-store",
        "https://apps.microsoft.com/detail/9wzdncrfhvjl?hl=en-US",
        "ms-windows-store://pdp/?ProductId=9wzdncrfhvjl",
    ),
];

#[test]
fn a_link_becomes_the_link_of_the_app() {
    for (key, web, own) in OPEN_IN_THE_APP {
        let service = service(web).unwrap_or_else(|| panic!("{web} belongs to nobody"));
        assert_eq!(service.key, *key, "{web}");
        assert_eq!(self::own(service, web).as_deref(), Ok(*own));
    }
    for service in SERVICES.iter().filter(|service| service.app.is_some()) {
        let has_case = OPEN_IN_THE_APP.iter().any(|(key, ..)| *key == service.key);
        assert!(has_case, "{} has no link in the tests", service.key);
    }
}

#[test]
fn other_pages_of_a_service_stay_links_like_any_other() {
    for web in [
        // Sign in, download, help and marketing.
        "https://zoom.us/signin",
        "https://zoom.us/download",
        "https://zoom.us/rec/share/abc",
        "https://zoom.us/my/a.name",
        "https://zoom.us/webinar/register/WN_abc",
        "https://zoom.us/s/81234567890",
        "https://zoom.us/w/81234567890?tk=abc&pwd=1",
        "https://zoom.us/j/not-a-number",
        "https://zoom.us.evil.example/j/81234567890",
        "https://teams.microsoft.com/v2/",
        "https://teams.microsoft.com/dl/launcher/launcher.html?url=x",
        "https://meet.google.com/",
        "https://meet.google.com/landing",
        "https://facetime.apple.com/join",
        "https://slack.com/intl/en-us/pricing",
        "https://discord.com/login",
        "https://discord.com/oauth2/authorize?client_id=1",
        "https://discord.com/developers/docs",
        "https://t.me/",
        "https://t.me/s/telegram",
        "https://t.me/iv?url=x",
        "https://t.me/proxy?server=1.2.3.4&port=1&secret=x",
        "https://t.me/auth/x",
        "https://t.me/share",
        "https://wa.me/message/ABC",
        "https://www.whatsapp.com/download",
        "https://signal.me/",
        "https://www.figma.com/files/recents",
        "https://www.figma.com/community/file/123",
        "https://www.figma.com/pricing",
        "https://www.notion.so/login",
        "https://www.notion.so/product/ai",
        "https://linear.app/docs/get-the-app",
        "https://linear.app/pricing",
        "https://app.todoist.com/auth/login",
        "https://app.todoist.com/app/task/a-title-6XR4GqQQCW6Gv9h4",
        "https://app.clickup.com/login",
        "https://app.clickup.com/t/9012345/CUSTOM-1",
        "https://workflowy.com/s/shared/abc",
        "https://www.evernote.com/shard/s12/sh/abc/def/",
        "https://open.spotify.com/search",
        "https://accounts.spotify.com/login",
        "https://tidal.com/track/251380837?noapp=true",
        "https://store.steampowered.com/login/",
        "https://steamcommunity.com/openid/login",
        // It can be about an app for a phone.
        "https://apps.apple.com/us/app/a-title/id1",
        "https://www.youtube.com/@channel",
        "https://x.com/settings/account",
        "https://x.com/i/flow/login",
        "https://www.reddit.com/login",
        "https://example.com/@name/a-title-0123456789abcdef",
        "https://example.com/@name/123",
        "zoommtg://zoom.us/join?confno=1",
    ] {
        assert_eq!(service(web).map(|service| service.key), None, "{web}");
    }
}

#[test]
fn some_links_belong_to_a_service_and_its_app_cannot_open_them() {
    for (key, web) in [
        ("slack", "https://example.slack.com/archives/C07345NC8/p1"),
        (
            "slack",
            "https://example.slack.com/huddle/T06AGC46Q/C07345NC8",
        ),
        ("slack", "https://app.slack.com/client/T06AGC46Q/later"),
        ("google-meet", "https://meet.google.com/abc-defg-hij"),
        ("webex", "https://example.webex.com/meet/a.name"),
        ("webex", "https://example.webex.com/example/j.php?MTID=m1"),
        ("youtube", "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1"),
        ("youtube", "https://youtu.be/dQw4w9WgXcQ"),
        ("x", "https://x.com/example"),
        ("x", "https://twitter.com/example/status/123/photo/1"),
        ("reddit", "https://old.reddit.com/r/rust/comments/1/a/"),
        ("bluesky", "https://bsky.app/profile/example.com/post/3k"),
        ("mastodon", "https://mastodon.social/@example"),
        (
            "mastodon",
            "https://social.example/@name@other.example/115734821234567890",
        ),
    ] {
        let service = service(web).unwrap_or_else(|| panic!("{web} belongs to nobody"));
        assert_eq!(service.key, key, "{web}");
        assert_eq!(own(service, web), Err(Refused::NoLink), "{web}");
    }
}

#[test]
fn a_link_cannot_smuggle_anything_into_the_link_of_the_app() {
    for (web, own) in [
        (
            "https://discord.gg/a%2F..%2Fb%3Fc",
            "discord://-/invite/a%2F..%2Fb%3Fc",
        ),
        (
            "https://t.me/+abc&invite=evil",
            "tg://join?invite=abc%26invite%3Devil",
        ),
        (
            "https://t.me/joinchat/a%26b%23c",
            "tg://join?invite=a%26b%23c",
        ),
        (
            "https://zoom.us/j/123?pwd=a&action=start&confno=9",
            "zoommtg://zoom.us/join?action=join&confno=123&pwd=a",
        ),
    ] {
        let service = service(web).unwrap();
        assert_eq!(self::own(service, web).as_deref(), Ok(own));
    }
}

#[test]
fn the_table_is_complete() {
    let mut keys = HashSet::new();
    for service in SERVICES {
        assert!(keys.insert(service.key), "{} is there twice", service.key);
        assert!(!service.name.is_empty() && !service.shapes.is_empty());
        for shape in service.shapes {
            let is_other = matches!(shape.into, Into::Other);
            assert_eq!(shape.source.is_empty(), is_other, "{}", service.key);
            // A page that anybody can open, or the day when somebody saw it.
            let names_it = ["https://", "observed on "].map(|part| shape.source.contains(part));
            assert!(is_other || names_it.contains(&true), "{}", shape.source);
            assert!(shape.path.starts_with('/'), "{}", shape.path);
            let Into::Link(template) = shape.into else {
                continue;
            };
            let app = service.app.expect("a link for an app needs the app");
            let scheme = template.split(':').next().unwrap();
            assert_eq!(scheme, app.scheme, "{}", service.key);
            for name in template
                .split('{')
                .skip(1)
                .filter_map(|part| part.split('}').next())
                .filter(|name| !matches!(*name, "host" | "url" | "query" | "signed-in"))
                .filter(|name| !name.starts_with('?'))
                // A moment has one point behind its name.
                .map(|name| match name.strip_suffix('.') {
                    Some(moment) if !moment.ends_with('.') => moment,
                    _ => name,
                })
            {
                let is_there = [format!("{{{name}}}"), format!("{{{name}:")]
                    .iter()
                    .any(|part| shape.path.contains(part.as_str()));
                assert!(is_there, "{} has no {name}", shape.path);
            }
        }
        for platform in Platform::ALL {
            assert!(service.has_app(platform) <= service.is_offered(platform));
        }
    }
}

/// A link of the workspace `acme`, and the link for the app.
const OF_A_WORKSPACE: &[(&str, &str)] = &[
    // Slack documents these.
    (
        "https://acme.slack.com/archives/C07345NC8",
        "slack://channel?team=T06AGC46Q&id=C07345NC8",
    ),
    (
        "https://acme.slack.com/archives/D07345NC8/",
        "slack://channel?team=T06AGC46Q&id=D07345NC8",
    ),
    (
        "https://ACME.slack.com/team/U07345NC8",
        "slack://user?team=T06AGC46Q&id=U07345NC8",
    ),
    (
        "https://acme.slack.com/files/U07345NC8/F08ABCDEF/a%20plan.pdf?origin_team=T1",
        "slack://file?team=T06AGC46Q&id=F08ABCDEF",
    ),
    (
        "https://acme.slack.com/files/U07345NC8/F08ABCDEF",
        "slack://file?team=T06AGC46Q&id=F08ABCDEF",
    ),
    // And these not.
    (
        "https://acme.slack.com/archives/C07345NC8/p1794186944520669",
        "slack://channel?team=T06AGC46Q&id=C07345NC8&message=1794186944.520669",
    ),
    (
        "https://acme.slack.com/archives/C07345NC8/p1794187000000100?thread_ts=1794186944.520669&cid=C07345NC8",
        "slack://channel?team=T06AGC46Q&id=C07345NC8&message=1794187000.000100&thread_ts=1794186944.520669",
    ),
    (
        "https://acme.slack.com/docs/T06AGC46Q/F08CANVAS1",
        "slack://doc?team=T06AGC46Q&id=F08CANVAS1",
    ),
];

fn acme() -> Workspaces {
    slack(&[
        ("T01OTHER", "other", "Other"),
        ("T06AGC46Q", "acme", "Acme"),
    ])
    .workspaces
}

#[test]
fn a_link_opens_in_its_workspace() {
    let slack = Service::find("slack").unwrap();
    assert!(slack.has_workspaces());
    assert!(!Service::find("zoom").unwrap().has_workspaces());
    for (web, own) in OF_A_WORKSPACE {
        assert_eq!(service(web).unwrap().key, "slack");
        let link = slack.own_link(&link(web), &acme(), None);
        assert_eq!(link.unwrap().as_str(), *own, "{web}");
    }
}

#[test]
fn a_link_of_an_unknown_workspace_is_refused_with_the_reason() {
    let slack = Service::find("slack").unwrap();
    let ask = |web: &str, workspaces: &Workspaces| slack.own_link(&link(web), workspaces, None);
    let channel = "https://acme.slack.com/archives/C07345NC8";
    for web in [
        "https://stranger.slack.com/archives/C07345NC8",
        // Workspaces of an organization and of the US government.
        "https://acme.enterprise.slack.com/archives/C07345NC8",
        "https://slack.com/archives/C07345NC8",
    ] {
        assert_eq!(ask(web, &acme()), Err(Refused::NotSignedIn), "{web}");
    }
    assert_eq!(
        service("https://acme.slack-gov.com/archives/C1").map(|it| it.key),
        None
    );
    assert_eq!(
        ask(channel, &Workspaces::Known(Vec::new())),
        Err(Refused::NotSignedIn)
    );
    let why = ProfilesUnknown::Unreadable;
    assert_eq!(ask(channel, &Workspaces::None), Err(Refused::Unknown(why)));
    assert_eq!(
        ask(channel, &Workspaces::Unknown(why)),
        Err(Refused::Unknown(why))
    );
    // A link that has the identity itself needs no list.
    let web = "https://app.slack.com/client/T06AGC46Q/C07345NC8";
    assert!(ask(web, &Workspaces::Unknown(why)).is_ok());
}

#[test]
fn a_workspace_link_needs_one_consistent_identity() {
    let slack = Service::find("slack").unwrap();
    let all = acme();
    let canvas = "https://acme.slack.com/docs/T06AGC46Q/F08CANVAS1";
    let mixed = "https://acme.slack.com/docs/T01OTHER/F08CANVAS1";
    for only in [None, all.find("T06AGC46Q"), all.find("T01OTHER")] {
        assert_eq!(
            slack.own_link(&link(mixed), &all, only),
            Err(Refused::OtherWorkspace)
        );
    }
    let acme = all.find("T06AGC46Q");
    assert_eq!(
        slack.own_link(&link(canvas), &all, acme).unwrap().as_str(),
        "slack://doc?team=T06AGC46Q&id=F08CANVAS1"
    );
    let same_domain =
        crate::ports::fake::slack(&[("T01OTHER", "ACME", "Other"), ("T06AGC46Q", "acme", "Acme")]);
    let web = "https://acme.slack.com/archives/C07345NC8";
    assert!(
        slack
            .own_link(&link(web), &same_domain.workspaces, None)
            .is_err()
    );
    let enterprise = "https://app.slack.com/client/E123/C07345NC8";
    assert!(
        slack
            .own_link(&link(enterprise), &Workspaces::None, None)
            .is_err()
    );
}

#[test]
fn one_workspace_takes_its_own_links_only() {
    let slack = Service::find("slack").unwrap();
    let all = acme();
    let ask = |web: &str, id: &str| slack.own_link(&link(web), &all, all.find(id));
    let channel = "https://acme.slack.com/archives/C07345NC8";
    assert!(ask(channel, "T06AGC46Q").is_ok());
    assert_eq!(ask(channel, "T01OTHER"), Err(Refused::OtherWorkspace));
    let web = "https://app.slack.com/client/T06AGC46Q/C07345NC8";
    assert!(ask(web, "T06AGC46Q").is_ok());
    assert_eq!(ask(web, "T01OTHER"), Err(Refused::OtherWorkspace));
}

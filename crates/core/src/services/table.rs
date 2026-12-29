//! The services and their links.
//!
//! An entry needs a source that says how the web link becomes the app's link:
//! the documentation of the service, its own page that hands over to the app,
//! or a program under a permissive license that does the same. A form that
//! nobody confirms stays out, because an app that does not understand a link
//! shows nothing, and the link is lost. `docs/reference/platforms.md` lists
//! the services that were looked at and left out.

use super::{DesktopApp, Into, Service, Shape};
use crate::feature::Platform::{self, Linux, Macos, Windows};
use crate::links::Hosts;

const ALL: &[Platform] = &[Macos, Windows, Linux];

const fn app(scheme: &'static str, on: &'static [Platform]) -> Option<DesktopApp> {
    Some(DesktopApp { scheme, on })
}

const fn shape(hosts: Hosts, path: &'static str, into: Into, source: &'static str) -> Shape {
    Shape {
        hosts,
        path,
        needs: &[],
        into,
        source,
    }
}

const fn needing(needs: &'static [&'static str], shape: Shape) -> Shape {
    Shape { needs, ..shape }
}

/// Links of the site that are no links of the service in this sense.
const fn other(hosts: Hosts, path: &'static str) -> Shape {
    shape(hosts, path, Into::Other, "")
}

const ZOOM: Hosts = Hosts::Below(&["zoom.us", "zoomgov.com"]);
const ZOOM_SOURCE: &str =
    "The launch page https://zoom.us/j/1234567890, observed on 22 December 2026";

const TEAMS: Hosts = Hosts::Only(&["teams.microsoft.com", "teams.cloud.microsoft"]);
const TEAMS_SOURCE: &str = "https://learn.microsoft.com/en-us/microsoftteams/platform/concepts/build-and-test/deep-link-workflow";
const TEAMS_LAUNCHER: &str =
    "The launcher page of teams.microsoft.com, observed on 22 December 2026";

const SLACK: Hosts = Hosts::Only(&["app.slack.com"]);
const SLACK_WORKSPACE: Hosts = Hosts::Below(&["slack.com"]);
const SLACK_SOURCE: &str = "https://docs.slack.dev/interactivity/deep-linking/";
/// Slack does not document `message` and `thread_ts`. The app passes every
/// parameter on to its page, so one without a meaning leaves the channel.
const SLACK_MESSAGE: &str = "Not documented by Slack. \
    https://github.com/Browsers-software/browsers (MIT), slack_url_parser.rs at b9264c7, and \
    https://github.com/vacuumlabs/report-bot, client/src/routes.js";
/// The app has this link for its own canvases.
const SLACK_CANVAS: &str = "Not documented by Slack. The program of Slack 4.53 for macOS, \
    observed on 26 December 2026";

const DISCORD: Hosts = Hosts::Only(&[
    "discord.com",
    "www.discord.com",
    "ptb.discord.com",
    "canary.discord.com",
    "discordapp.com",
    "www.discordapp.com",
]);
const DISCORD_SOURCE: &str =
    "https://github.com/fluffypony/yojam (BSD-3-Clause), DeepLinkTranslator.swift at 8ec8c33";

const TELEGRAM: Hosts = Hosts::Only(&["t.me", "telegram.me", "telegram.dog"]);
const TELEGRAM_SOURCE: &str = "https://core.telegram.org/api/links";

const WHATSAPP_SOURCE: &str = "The page of the link itself, observed on 22 December 2026";

const LINEAR: Hosts = Hosts::Only(&["linear.app"]);
const LINEAR_SOURCE: &str = "https://linear.app/docs/get-the-app";

const TODOIST: Hosts = Hosts::Only(&["app.todoist.com"]);
const TODOIST_SOURCE: &str = "https://developer.todoist.com/api/v1/";

const CLICKUP: Hosts = Hosts::Only(&["app.clickup.com"]);
const CLICKUP_SOURCE: &str =
    "https://www.todesktop.com/docs/application/app-protocols-and-deeplinks";

const NOTION: Hosts = Hosts::Only(&["notion.so", "www.notion.so"]);
const NOTION_SOURCE: &str =
    "https://github.com/friedrith/desktop-deep-link (MIT), notion.ts at 2072f9e";

const SPOTIFY: Hosts = Hosts::Only(&["open.spotify.com"]);
const SPOTIFY_SOURCE: &str =
    "https://developer.spotify.com/documentation/web-api/concepts/spotify-uris-ids";

const APPLE_SOURCE: &str =
    "The script of podcasts.apple.com and apps.apple.com, observed on 22 December 2026";

const TIDAL: Hosts = Hosts::Only(&["tidal.com", "www.tidal.com"]);
const TIDAL_SOURCE: &str = "The tag al:ios:url of the page, observed on 22 December 2026";

const DEEZER: Hosts = Hosts::Only(&["deezer.com", "www.deezer.com"]);
const DEEZER_SOURCE: &str = "The tag al:ios:url of the page, observed on 22 December 2026";

const YOUTUBE: Hosts = Hosts::Only(&["youtube.com", "www.youtube.com", "m.youtube.com"]);
const REDDIT: Hosts = Hosts::Below(&["reddit.com"]);
const X: Hosts = Hosts::Only(&[
    "x.com",
    "www.x.com",
    "twitter.com",
    "www.twitter.com",
    "mobile.twitter.com",
]);

// These services get no link for an app. The sources say that the address is
// one of theirs.
const YOUTUBE_SOURCE: &str =
    "https://www.youtube.com/oembed, which knows these addresses, observed on 24 December 2026";
const WEBEX_ROOM_SOURCE: &str = "https://help.webex.com/article/k3jv9i";
const WEBEX_MEETING_SOURCE: &str =
    "https://developer.webex.com/meeting/docs/api/v1/meetings/get-a-meeting";
const X_SOURCE: &str = "https://docs.x.com/x-for-websites/embedded-posts/overview";
const REDDIT_SOURCE: &str = "https://github.com/reddit-archive/reddit, r2/r2/config/routing.py, observed on 24 December 2026";
const REDDIT_SHORT_SOURCE: &str =
    "The redirect of https://redd.it/k967mm, observed on 24 December 2026";
const BLUESKY_SOURCE: &str =
    "https://github.com/bluesky-social/social-app, src/routes.ts, observed on 24 December 2026";

pub const SERVICES: &[Service] = &[
    // Meetings.
    Service {
        key: "zoom",
        name: "Zoom",
        app: app("zoommtg", ALL),
        shapes: &[
            shape(
                ZOOM,
                "/j/{id:digits}",
                Into::Link("zoommtg://{host}/join?action=join&confno={id}[&pwd={?pwd}]"),
                ZOOM_SOURCE,
            ),
            // The token belongs to a person who registered, and the app is
            // said to ignore it.
            needing(&["tk"], other(ZOOM, "/w/{id:digits}")),
            shape(
                ZOOM,
                "/w/{id:digits}",
                Into::Link("zoommtg://{host}/join?action=join&confno={id}[&pwd={?pwd}]"),
                ZOOM_SOURCE,
            ),
        ],
    },
    Service {
        key: "teams",
        name: "Microsoft Teams",
        app: app("msteams", ALL),
        shapes: &[
            shape(
                TEAMS,
                "/l/{rest...}",
                Into::Link("msteams:/l/{rest...}[?{query}]"),
                TEAMS_SOURCE,
            ),
            shape(
                TEAMS,
                "/meet/{id:digits}",
                Into::Link("msteams:/meet/{id}[?{query}]"),
                TEAMS_LAUNCHER,
            ),
            shape(
                Hosts::Only(&[
                    "teams.live.com",
                    "gov.teams.microsoft.us",
                    "dod.teams.microsoft.us",
                ]),
                "/{kind:l|meet}/{rest...}",
                Into::Link("msteams:/{kind}/{rest...}?fqdn={host}[&{query}]"),
                TEAMS_LAUNCHER,
            ),
        ],
    },
    Service {
        key: "facetime",
        name: "FaceTime",
        app: app("facetime-open-link", &[Macos]),
        shapes: &[needing(
            &["#"],
            shape(
                Hosts::Only(&["facetime.apple.com"]),
                "/join",
                Into::Link("facetime-open-link://?link={url}"),
                "The script of https://facetime.apple.com/join, observed on 22 December 2026",
            ),
        )],
    },
    Service {
        key: "google-meet",
        name: "Google Meet",
        app: None,
        shapes: &[
            other(
                Hosts::Only(&["meet.google.com"]),
                "/{page:about|landing|new}",
            ),
            shape(
                Hosts::Only(&["meet.google.com"]),
                "/{code}",
                Into::Nothing,
                "https://support.google.com/meet/answer/12387350",
            ),
        ],
    },
    Service {
        key: "webex",
        name: "Webex",
        app: None,
        shapes: &[
            shape(
                Hosts::Below(&["webex.com"]),
                "/{page:meet|join}/{name}",
                Into::Nothing,
                WEBEX_ROOM_SOURCE,
            ),
            shape(
                Hosts::Below(&["webex.com"]),
                "/{site}/j.php",
                Into::Nothing,
                WEBEX_MEETING_SOURCE,
            ),
        ],
    },
    // Chat.
    Service {
        key: "slack",
        name: "Slack",
        app: app("slack", ALL),
        shapes: &[
            shape(
                SLACK,
                "/client/{team:slack-team}/{channel:capitals}",
                Into::Link("slack://channel?team={team}&id={channel}"),
                SLACK_SOURCE,
            ),
            shape(
                SLACK,
                "/client/{team:slack-team}",
                Into::Link("slack://open?team={team}"),
                SLACK_SOURCE,
            ),
            // Look up the workspace by domain and, for a canvas, check the
            // path as well.
            shape(
                SLACK_WORKSPACE,
                "/archives/{channel:capitals}/p{message:moment}",
                Into::Link(
                    "slack://channel?team={signed-in}&id={channel}&message={message.}\
                     [&thread_ts={?thread_ts}]",
                ),
                SLACK_MESSAGE,
            ),
            shape(
                SLACK_WORKSPACE,
                "/archives/{channel:capitals}",
                Into::Link("slack://channel?team={signed-in}&id={channel}"),
                SLACK_SOURCE,
            ),
            shape(
                SLACK_WORKSPACE,
                "/team/{user:capitals}",
                Into::Link("slack://user?team={signed-in}&id={user}"),
                SLACK_SOURCE,
            ),
            shape(
                SLACK_WORKSPACE,
                "/files/{user:capitals}/{file:capitals}/{name...}",
                Into::Link("slack://file?team={signed-in}&id={file}"),
                SLACK_SOURCE,
            ),
            shape(
                SLACK_WORKSPACE,
                "/docs/{team:slack-team}/{canvas:capitals}",
                Into::Link("slack://doc?team={signed-in}&id={canvas}"),
                SLACK_CANVAS,
            ),
            // The other pages of a workspace.
            shape(
                SLACK_WORKSPACE,
                "/{page:archives|client|huddle}/{rest...}",
                Into::Nothing,
                SLACK_SOURCE,
            ),
        ],
    },
    Service {
        key: "discord",
        name: "Discord",
        app: app("discord", ALL),
        shapes: &[
            shape(
                DISCORD,
                "/{page:channels|invite}/{rest...}",
                Into::Link("discord://-/{page}/{rest...}"),
                DISCORD_SOURCE,
            ),
            shape(
                Hosts::Only(&["discord.gg"]),
                "/{code}",
                Into::Link("discord://-/invite/{code}"),
                DISCORD_SOURCE,
            ),
        ],
    },
    Service {
        key: "telegram",
        name: "Telegram",
        app: app("tg", ALL),
        shapes: &[
            shape(
                TELEGRAM,
                "/+{phone:digits}",
                Into::Link("tg://resolve?phone={phone}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/+{hash}",
                Into::Link("tg://join?invite={hash}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/joinchat/{hash}",
                Into::Link("tg://join?invite={hash}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{kind:addstickers|addemoji}/{set}",
                Into::Link("tg://{kind}?set={set}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{kind:addlist|addtheme|addstyle|call}/{slug}",
                Into::Link("tg://{kind}?slug={slug}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/m/{slug}",
                Into::Link("tg://message?slug={slug}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/contact/{token}",
                Into::Link("tg://contact?token={token}"),
                TELEGRAM_SOURCE,
            ),
            needing(
                &["url"],
                shape(
                    TELEGRAM,
                    "/share",
                    Into::Link("tg://msg_url?{query}"),
                    TELEGRAM_SOURCE,
                ),
            ),
            needing(
                &["url"],
                shape(
                    TELEGRAM,
                    "/{page:share|msg}/url",
                    Into::Link("tg://msg_url?{query}"),
                    TELEGRAM_SOURCE,
                ),
            ),
            shape(
                TELEGRAM,
                "/c/{channel:digits}/{id:digits}",
                Into::Link("tg://privatepost?channel={channel}&post={id}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/c/{channel:digits}/{thread:digits}/{id:digits}",
                Into::Link(
                    "tg://privatepost?channel={channel}&post={id}&thread={thread}[&{query}]",
                ),
                TELEGRAM_SOURCE,
            ),
            // A user cannot have one of these names.
            other(
                TELEGRAM,
                "/{page:auth|bg|boost|confirmphone|css|giftcode|invoice|js|login|msg|newbot|nft|oauth|proxy|setlanguage|share|socks|addstickers|addemoji|addlist|addtheme|addstyle|call|contact|joinchat}/{rest...}",
            ),
            shape(
                TELEGRAM,
                "/{user:account}",
                Into::Link("tg://resolve?domain={user}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{user:account}/{id:digits}",
                Into::Link("tg://resolve?domain={user}&post={id}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{user:account}/{thread:digits}/{id:digits}",
                Into::Link("tg://resolve?domain={user}&post={id}&thread={thread}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{user:account}/a/{album:digits}",
                Into::Link("tg://resolve?domain={user}&album={album}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{user:account}/s/{story}",
                Into::Link("tg://resolve?domain={user}&story={story}"),
                TELEGRAM_SOURCE,
            ),
            shape(
                TELEGRAM,
                "/{bot:account}/{app}",
                Into::Link("tg://resolve?domain={bot}&appname={app}[&{query}]"),
                TELEGRAM_SOURCE,
            ),
        ],
    },
    Service {
        key: "whatsapp",
        name: "WhatsApp",
        app: app("whatsapp", ALL),
        shapes: &[
            shape(
                Hosts::Only(&["wa.me"]),
                "/{phone:digits}",
                Into::Link("whatsapp://send/?phone={phone}[&text={?text}]"),
                WHATSAPP_SOURCE,
            ),
            needing(
                &["phone"],
                shape(
                    Hosts::Only(&["api.whatsapp.com"]),
                    "/send",
                    Into::Link("whatsapp://send/?phone={?phone}[&text={?text}]"),
                    WHATSAPP_SOURCE,
                ),
            ),
            shape(
                Hosts::Only(&["chat.whatsapp.com"]),
                "/{code:word}",
                Into::Link("whatsapp://chat/?code={code}"),
                WHATSAPP_SOURCE,
            ),
            shape(
                Hosts::Only(&["whatsapp.com", "www.whatsapp.com"]),
                "/channel/{id}",
                Into::Link("whatsapp://channel/{id}"),
                WHATSAPP_SOURCE,
            ),
        ],
    },
    Service {
        key: "signal",
        name: "Signal",
        app: app("sgnl", ALL),
        shapes: &[needing(
            &["#"],
            shape(
                Hosts::Only(&["signal.me", "signal.group"]),
                "/",
                Into::Scheme,
                "The scripts of https://signal.me/ and https://signal.group/, observed on 22 December 2026",
            ),
        )],
    },
    // Design, documents and projects.
    Service {
        key: "figma",
        name: "Figma",
        app: app("figma", &[Macos, Windows]),
        shapes: &[shape(
            Hosts::Only(&["figma.com", "www.figma.com"]),
            "/{kind:file|design|board|proto|slides|deck|buzz|site|make}/{key:word}/{rest...}",
            Into::Link("figma://{kind}/{key}/{rest...}[?{query}]"),
            "https://github.com/raycast/script-commands (MIT), open-desktop-url-from-clipboard.swift at 9f60fbb",
        )],
    },
    Service {
        key: "notion",
        name: "Notion",
        app: app("notion", &[Macos, Windows]),
        shapes: &[
            shape(NOTION, "/{page:ends-in-hex}", Into::Scheme, NOTION_SOURCE),
            shape(
                NOTION,
                "/{workspace}/{page:ends-in-hex}",
                Into::Scheme,
                NOTION_SOURCE,
            ),
        ],
    },
    Service {
        key: "linear",
        name: "Linear",
        app: app("linear", &[Macos, Windows]),
        shapes: &[
            shape(LINEAR, "/issue/{rest...}", Into::Scheme, LINEAR_SOURCE),
            other(
                LINEAR,
                "/{page:about|blog|changelog|developers|docs|download|features|integrations|join|login|method|now|pricing|signup}/{rest...}",
            ),
            shape(
                LINEAR,
                "/{workspace}/{kind:issue|team|my-issues|project|view|initiative|document|profiles|inbox|review}/{rest...}",
                Into::Scheme,
                LINEAR_SOURCE,
            ),
        ],
    },
    Service {
        key: "todoist",
        name: "Todoist",
        app: app("todoist", ALL),
        shapes: &[
            shape(
                TODOIST,
                "/app/{kind:task|project|filter|label}/{id:word}",
                Into::Link("todoist://{kind}?id={id}"),
                TODOIST_SOURCE,
            ),
            shape(
                TODOIST,
                "/app/{view:today|upcoming|inbox}",
                Into::Link("todoist://{view}"),
                TODOIST_SOURCE,
            ),
        ],
    },
    Service {
        key: "asana",
        name: "Asana",
        app: app("asanadesktop", &[Macos, Windows]),
        shapes: &[shape(
            Hosts::Only(&["app.asana.com"]),
            "/0/{rest...}",
            Into::Link("asanadesktop:///app/0/{rest...}[?{query}]"),
            "https://github.com/friedrith/desktop-deep-link (MIT), asana.ts at 2072f9e",
        )],
    },
    Service {
        key: "clickup",
        name: "ClickUp",
        app: app("clickup", ALL),
        shapes: &[
            shape(
                CLICKUP,
                "/t/{id:word}",
                Into::Link("clickup://t/{id}[?{query}]"),
                CLICKUP_SOURCE,
            ),
            shape(
                CLICKUP,
                "/{workspace:digits}/{rest...}",
                Into::Link("clickup://{workspace}/{rest...}[?{query}]"),
                CLICKUP_SOURCE,
            ),
        ],
    },
    Service {
        key: "workflowy",
        name: "WorkFlowy",
        app: app("workflowy", &[Macos, Windows]),
        shapes: &[needing(
            &["#"],
            shape(
                Hosts::Only(&["workflowy.com", "www.workflowy.com"]),
                "/",
                Into::Scheme,
                "https://github.com/Browsers-software/browsers (MIT), browser_repository.rs at b9264c7",
            ),
        )],
    },
    Service {
        key: "evernote",
        name: "Evernote",
        app: app("evernote", &[Macos, Windows]),
        shapes: &[shape(
            Hosts::Only(&["evernote.com", "www.evernote.com"]),
            "/shard/{shard:word}/nl/{user:digits}/{note}",
            Into::Link("evernote:///view/{user}/{shard}/{note}/{note}/"),
            "https://dev.evernote.com/doc/articles/note_links.php",
        )],
    },
    // Music, video and apps.
    Service {
        key: "spotify",
        name: "Spotify",
        app: app("spotify", ALL),
        shapes: &[
            shape(
                SPOTIFY,
                "/{kind:track|album|artist|playlist|show|episode}/{id:word}",
                Into::Link("spotify:{kind}:{id}"),
                SPOTIFY_SOURCE,
            ),
            shape(
                SPOTIFY,
                "/intl-{language:language}/{kind:track|album|artist|playlist|show|episode}/{id:word}",
                Into::Link("spotify:{kind}:{id}"),
                SPOTIFY_SOURCE,
            ),
        ],
    },
    Service {
        key: "apple-music",
        name: "Apple Music",
        app: app("music", &[Macos]),
        shapes: &[
            shape(
                Hosts::Only(&["music.apple.com"]),
                "/{country:language}/{kind:album|artist|playlist|station|curator|music-video|song}/{rest...}",
                Into::Scheme,
                APPLE_SOURCE,
            ),
            shape(
                Hosts::Only(&["music.apple.com"]),
                "/{kind:album|artist|playlist|station|curator|music-video|song}/{rest...}",
                Into::Scheme,
                APPLE_SOURCE,
            ),
        ],
    },
    Service {
        key: "tidal",
        name: "TIDAL",
        app: app("tidal", ALL),
        shapes: &[
            needing(&["noapp"], other(TIDAL, "/{rest...}")),
            shape(
                TIDAL,
                "/{kind:track|album|artist|playlist|video|mix}/{id}/{rest...}",
                Into::Link("tidal://{kind}/{id}"),
                TIDAL_SOURCE,
            ),
            shape(
                TIDAL,
                "/browse/{kind:track|album|artist|playlist|video|mix}/{id}/{rest...}",
                Into::Link("tidal://{kind}/{id}"),
                TIDAL_SOURCE,
            ),
        ],
    },
    Service {
        key: "deezer",
        name: "Deezer",
        app: app("deezer", ALL),
        shapes: &[
            shape(
                DEEZER,
                "/{kind:track|album|artist|playlist|show|episode}/{id:digits}",
                Into::Link("deezer://www.deezer.com/{kind}/{id}"),
                DEEZER_SOURCE,
            ),
            shape(
                DEEZER,
                "/{language:language}/{kind:track|album|artist|playlist|show|episode}/{id:digits}",
                Into::Link("deezer://www.deezer.com/{kind}/{id}"),
                DEEZER_SOURCE,
            ),
        ],
    },
    Service {
        key: "apple-podcasts",
        name: "Apple Podcasts",
        app: app("podcasts", &[Macos]),
        shapes: &[
            shape(
                Hosts::Only(&["podcasts.apple.com"]),
                "/{country:language}/podcast/{rest...}",
                Into::Scheme,
                APPLE_SOURCE,
            ),
            shape(
                Hosts::Only(&["podcasts.apple.com"]),
                "/podcast/{rest...}",
                Into::Scheme,
                APPLE_SOURCE,
            ),
        ],
    },
    Service {
        key: "apple-tv",
        name: "Apple TV",
        app: app("videos", &[Macos]),
        shapes: &[shape(
            Hosts::Only(&["tv.apple.com"]),
            "/{country:language}/{kind:episode|movie|movie-collection|show|season|sporting-event|person}/{rest...}",
            Into::Scheme,
            APPLE_SOURCE,
        )],
    },
    Service {
        key: "youtube",
        name: "YouTube",
        app: None,
        shapes: &[
            needing(
                &["v"],
                shape(YOUTUBE, "/watch", Into::Nothing, YOUTUBE_SOURCE),
            ),
            needing(
                &["list"],
                shape(YOUTUBE, "/playlist", Into::Nothing, YOUTUBE_SOURCE),
            ),
            shape(
                YOUTUBE,
                "/{kind:shorts|live}/{id}",
                Into::Nothing,
                YOUTUBE_SOURCE,
            ),
            shape(
                Hosts::Only(&["youtu.be"]),
                "/{id}",
                Into::Nothing,
                YOUTUBE_SOURCE,
            ),
        ],
    },
    Service {
        key: "steam",
        name: "Steam",
        app: app("steam", ALL),
        shapes: &[shape(
            Hosts::Only(&["store.steampowered.com"]),
            "/app/{id:digits}/{rest...}",
            Into::Link("steam://store/{id}"),
            "https://github.com/Walshyy15/open-in-steam (MIT), background.js at 436e6d5",
        )],
    },
    Service {
        key: "app-store",
        name: "App Store",
        app: app("macappstore", &[Macos]),
        shapes: &[needing(
            // Without it the page can be about an app for a phone.
            &["mt"],
            shape(
                Hosts::Only(&["apps.apple.com"]),
                "/{country:language}/app/{rest...}",
                Into::Scheme,
                APPLE_SOURCE,
            ),
        )],
    },
    Service {
        key: "microsoft-store",
        name: "Microsoft Store",
        app: app("ms-windows-store", &[Windows]),
        shapes: &[shape(
            Hosts::Only(&["apps.microsoft.com"]),
            "/detail/{id:word}",
            Into::Link("ms-windows-store://pdp/?ProductId={id}"),
            "https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-store-app",
        )],
    },
    // Social networks.
    Service {
        key: "x",
        name: "X",
        app: None,
        shapes: &[
            other(
                X,
                "/{page:compose|download|explore|hashtag|home|i|intent|jobs|login|logout|messages|notifications|privacy|search|settings|share|signup|tos}/{rest...}",
            ),
            shape(X, "/{user}", Into::Nothing, X_SOURCE),
            shape(
                X,
                "/{user}/status/{id:digits}/{rest...}",
                Into::Nothing,
                X_SOURCE,
            ),
        ],
    },
    Service {
        key: "reddit",
        name: "Reddit",
        app: None,
        shapes: &[
            shape(
                REDDIT,
                "/{kind:r|u|user}/{rest...}",
                Into::Nothing,
                REDDIT_SOURCE,
            ),
            shape(
                Hosts::Only(&["redd.it"]),
                "/{id}",
                Into::Nothing,
                REDDIT_SHORT_SOURCE,
            ),
        ],
    },
    Service {
        key: "bluesky",
        name: "Bluesky",
        app: None,
        shapes: &[shape(
            Hosts::Only(&["bsky.app"]),
            "/profile/{rest...}",
            Into::Nothing,
            BLUESKY_SOURCE,
        )],
    },
    Service {
        key: "mastodon",
        name: "Mastodon",
        app: None,
        shapes: &[
            // The servers that the project itself runs.
            shape(
                Hosts::Only(&["mastodon.social", "mastodon.online"]),
                "/@{user}",
                Into::Nothing,
                "https://joinmastodon.org/about",
            ),
            // A post on any server. Asking the server what it runs would take
            // a request, and Viareto sends none for this.
            shape(
                Hosts::Any,
                "/@{user}/{id:post}",
                Into::Nothing,
                "https://docs.joinmastodon.org/entities/Status/",
            ),
        ],
    },
];

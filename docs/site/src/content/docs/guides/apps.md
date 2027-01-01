---
title: Open links in desktop apps
description: Links to meetings, chats, documents, and music open in the app of the service.
---

Viareto knows the links of common services. If the app of the service is installed, a link to a meeting, a channel, a document, or a song opens there. Other pages of the same site, such as its help pages, open in your browser as usual.

The services include Zoom, Microsoft Teams, FaceTime, Webex, Slack, Discord, Telegram, WhatsApp, Signal, Figma, Notion, Linear, Todoist, Asana, ClickUp, Evernote, Spotify, Apple Music, TIDAL, Deezer, and Steam. Which ones you see depends on your system.

## Choose where a service opens

Open Settings and go to the page Apps. Each service has a row. Choose its app, a browser or profile, the picker, any other app, or no special treatment.

![The page Apps on a Mac with the installed apps of services and, below, services without an app.](../../../assets/apps.webp)

Google Meet has no app, for example. You can still send its links to Chrome here.

## Your rules come first

A rule decides before the apps do. So a rule for `zoom.us` that opens a browser wins over the Zoom app. If a rule should count only when the app does not take the link, choose **After the desktop apps** under **Order** in the editor of the rule.

## Slack with several workspaces

Viareto reads from the Slack app which workspaces you are signed in to. Links to these workspaces open in the app. Links to other workspaces open in your browser. A rule or the page Apps can also name one workspace.

On a Mac this works in the edition from viareto.com. The edition from the App Store does not read the files of Slack. There, a link opens in the app only when its address names the workspace by its identifier.

## If the app does not start

The link opens in your primary browser.

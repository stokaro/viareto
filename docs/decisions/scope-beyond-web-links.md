# Decision: Viareto routes web links, and neither mail nor other files

Status: decided on 27 December 2026 for [#68](https://github.com/stokaro/viareto/issues/68), by the criteria that the issue sets. The scope belongs to the owner, who can open the question again.

## Question

Viareto takes the links of the web, and the pages on the disk that a browser opens (`.html` and its relatives). Should it also take `mailto:` links, and files of other types such as PDF?

## Decision

No to both.

- A `mailto:` link stays with the mail app or the webmail that the user has chosen in the system.
- A PDF or any other document stays with its app. A web page on the disk is the only kind of file that Viareto takes.
- No story follows from this. "Copy mail addresses without mailto:" stays: it changes what is copied, and opens nothing.

## The criteria

The issue accepts only what uses the pipeline, the rules and the picker as they are, and does not turn the settings into a general "open with" tool.

| Step of a web link | A mail link | A PDF |
| --- | --- | --- |
| The system asks who opens it | A second registration on every system, and a second "Make Default…" in the welcome window | A third one. The viewer that the user has now would lose its place |
| Unwrap, expand, clean, HTTPS | Nothing of it applies | Nothing of it applies |
| Conditions | None of today's fits. The question is who the mail goes to, or from which account | Only the folder and the app of the click |
| Destinations | Mail apps, and webmail as an address with a place for the link. Both are new, and an account in a mail app cannot be named at all | Every app that opens the type. The list of browsers is of no use |
| Without a rule | A primary mail app, beside the primary browser | A primary viewer |
| A failure | "A link always opens somewhere" needs a mail app to fall back to | The same with a viewer |

So a mail link would need its own conditions, its own destinations, its own list and its own fallback. That is a second product behind the same window, which is what the criteria exclude. A PDF could use the rules, but only after Viareto has taken the place of the user's viewer for every PDF, to send most of them back to it.

## What others do

- OpenIn routes "URLs, mail links, phone links, and files", with a list of handlers for each type. It shows the size that this takes.
- Junction opens every link and file with a chooser and has no rules.
- Velja leaves mail to another app of its author, Mailway, and says so in its questions and answers.
- BrowserPicker has an open request with two thumbs-up. Its maintainer has no plans for it, because such links typically go to a mail client and not to a browser, and is open to a contribution.
- BrowserSelect has a request of 2019 with two thumbs-up, and no answer. Finicky closed one ("not something finicky can do today") and declined another one for a generic handler, with one thumb-up.

A search for "pdf" in the issues of Finicky found no request. The other trackers were not searched for it. The wish for Safari profiles has 30 thumbs-up in Finicky alone; that is [#67](https://github.com/stokaro/viareto/issues/67).

## What the user can do instead

- **Webmail.** Browsers let a web page register for `mailto:`, and `mailto` is among the schemes that [the standard interface](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/registerProtocolHandler) allows. With such a browser as the mail app of the system, mail links should open there. This was not tried.
- **Several mail accounts.** The choice of the account stays in the mail app.
- **A PDF from the web.** Its link is a web link, and a rule for the parameter or the text in the link can send it to another browser.

## What would change the answer

Many requests for one narrow case, such as "mail links in the browser profile of the same company", that needs no new kind of destination. Then the question comes back with that case.

## Safety

One more reason weighs little alone and is noted for a later decision. A mail link can carry header fields. [RFC 6068](https://www.rfc-editor.org/rfc/rfc6068#section-4) believes `Subject`, `Keywords` and `Body` to be safe and tells a program to look at every other field with suspicion. A router that hands such a link on would have to know that.

## What was not checked

What each system asks before another app becomes the mail app or the viewer. The pages of Apple and of Google that would say it could not be read, those of Microsoft give no current answer, and the decision does not need it. Whether the later part of Velja's page says something about PDF files.

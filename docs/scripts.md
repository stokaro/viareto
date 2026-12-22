# Scripts

A script changes a link before it opens. There are two places for one:

- `links.script` runs for every link when `links.run_script` is on. It runs after the cleanup and before the rules, so the rules match the link it leaves.
- `script` of a rule runs after that rule matched. What it leaves is what opens.

[settings.md](settings.md) has the fields. The editor for scripts is planned in [#27](https://github.com/stokaro/viareto/issues/27).

A script is JavaScript. It changes `$.url` or puts another link there:

```js
// Open the old address of the forum.
$.url.hostname = 'old.forum.example'
```

```js
// Mark links from the mail app.
if ($.sourceApp?.id === 'com.example.mail') {
  $.url.searchParams.set('from', 'mail')
}
```

```js
// Open tickets in the desktop app.
if (!$.url.pathname.startsWith('/ticket/')) return
$.url.setAnyProtocol('tickets')
```

## What a script gets

| Name | Meaning |
| --- | --- |
| `$.url` | The link as a [`URL`](https://developer.mozilla.org/docs/Web/API/URL). Change it, or replace it with another `URL` or a text |
| `$.url.setAnyProtocol(scheme)` | Changes the scheme to any other one. The standard does not let `$.url.protocol` turn a web link into the link of an app |
| `$.sourceApp` | The app the link came from, with `id` and `name`. It is `undefined` when the app is not known |
| `URL`, `URLSearchParams` | The classes of the web standard |
| `crypto.randomUUID()` | A new random identifier |
| `console.log()` | Writes a line for you to read. `info`, `debug`, `warn` and `error` do the same |

The language is complete, with classes, regular expressions, dates and `async` functions. There are no timers, modules, files, processes, other programs or network. Each run starts from nothing: a script cannot keep anything for the next link.

The script is the body of a function, so `return` ends it early. The value it returns does not count.

## When a script fails

The link continues as it was before the script, and the message says why. That happens when the script

- throws an error. The message names the line;
- leaves something that is not a link;
- runs longer than half a second. It is stopped;
- needs more than 64 MB of memory or calls itself too deeply.

## Try a script

```sh
viareto-cli route --dry-run https://example.com/
```

It shows what each script changed, what it wrote to the console and why it failed, and opens nothing.

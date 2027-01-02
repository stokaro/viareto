# The documentation for users

The pages of docs.viareto.com, built with [Astro](https://astro.build/) and [Starlight](https://starlight.astro.build/). They need Node.js 24 or later.

```sh
cd docs/site
npm ci --ignore-scripts
npm run dev             # http://localhost:4321/, updates while you write
npm run check           # the tests, the build, the links and a dry run of the deployment
npm run pictures        # makes the pictures again, which dev and build do too
npm run check:browser   # opens every page in Chrome, after a build
```

There is one documentation, for the latest version of Viareto. It has no folders for versions. A change that only a later release has belongs into the pull request of that release.

The documents in `docs/` beside this folder are for people who work on Viareto: contracts, decisions and observations. A page here says what a user does, in the words of the interface, and links to such a document only for a detail that few people need.

## Write a page

The pages are in `src/content/docs`, and the sidebar is in `astro.config.mjs`. Write a link as `/guides/rules/`. A page with components ends in `.mdx`.

- Write for somebody who has never seen Viareto. Say what to press and what happens then.
- The title and the first sentence of a guide name the problem in the words of somebody who searches for it, such as "Open Slack links in the browser you choose". Say also what the system or the other app can do without Viareto.
- Viareto is a browser picker. "Link router" makes search engines think of Wi-Fi, so it is not in a title or a heading.
- Name the system or the edition when something is not everywhere. "The edition from the App Store" and "the edition from viareto.com" are the two for the Mac.
- Describe the program in the present tense. The pages don't say whether or when an edition is released, and `npm test` looks for such sentences. To get Viareto, link to `https://viareto.com/#get` for the Mac and to the repository for Windows and Linux.
- The policies for customers are on viareto.com. Link to them and don't copy them.
- **Bold** is for a label of Viareto, exactly as the interface has it in English. Bold text that begins a paragraph ends with a period or a colon. Names from macOS, Windows or another app are in quotation marks.
- The description is the first thing on the page, below the title. Don't say the same again in the first paragraph.
- `systems` and `needs` in the front matter say where a feature works and whether free mode has it. The page shows both below its title.

`npm test` compares the pages with the program. It fails when

- a bold label is not in `crates/core/messages/en`,
- a command of `viareto-cli` does not exist, or the reference leaves one out,
- the page about policies has other policies than `docs/managed-settings.md`,
- the lists of browsers and services say something else than `crates/core/data/browsers.json` and `crates/core/src/services/table.rs`,
- a page is not in the sidebar.

CI also reads the prose with [Unswell](https://github.com/stokaro/unswell). Rewrite a sentence that it finds. On your computer: `unswell check docs/site/README.md docs/site/src/content/docs`. Its report ends with an index for each page. A high one mostly means a row of short sentences with the same shape, so join some of them or ask a question. Don't change a clear sentence for the number alone.

## Show a window

`<Picture name="rules" alt="The page Rules with a list of rules." />` shows a window of Viareto on the system of the reader, in light or dark colors, and a click makes it larger.

The pictures come from `screenshots/` at each build, so a new capture is in the documentation without a copy. `src/pictures.json` has a name for each and the file for every system. `scripts/pictures.mjs` cuts the Linux captures, which show a whole desktop, to the window. Before you add one, compare its words with the program: some captures in `screenshots/settings` show the samples of the shell tests and not the labels of the application. Use one from `screenshots/translation` or an installed Viareto then, or leave the system out.

Cloudflare builds the site when something in `docs/site` changes. After new captures alone, start the build there by hand.

## Look and server

The fonts and the colors are those of viareto.com (`src/styles`). The licenses of the fonts are beside them. The sizes of the stand-in fonts in `src/styles/fonts.css` belong to these files, so measure them again when a font changes. `src/components` replaces some parts of Starlight: the title of the site and of a page, the links in the header, the start page and the end of a page. After an update of Starlight, look at these.

`wrangler.jsonc` describes the site for Cloudflare: static files from `dist`, without a program. `public/_headers` has the response headers. `npm run preview` serves the built site with both on this computer, and the browser check uses the same server. No request goes to another host.

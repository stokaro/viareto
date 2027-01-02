// @ts-check
import { fileURLToPath } from 'node:url';
import { defineConfig, passthroughImageService } from 'astro/config';
import starlight from '@astrojs/starlight';

// Marks code with a long piece in it, such as a path. The styles let only that
// break anywhere in a table on a phone, so a short name stays in one piece.
const longCode = {
  name: 'viareto-long-code',
  element: [{
    filter: ['code'],
    visit(node, context) {
      if (/\S{15}/.test(context.textContent(node))) context.setProperty(node, 'className', ['long']);
    },
  }],
};

// There is one documentation, for the latest version, at the root of the site.
export default defineConfig({
  site: 'https://docs.viareto.com',
  trailingSlash: 'always',
  // scripts/pictures.mjs has made the pictures already.
  image: { service: passthroughImageService() },
  vite: { resolve: { alias: { '~': fileURLToPath(new URL('./src', import.meta.url)) } } },
  integrations: [
    {
      name: 'viareto-markdown',
      hooks: { 'astro:config:setup': ({ config }) => { config.markdown.processor.options.hastPlugins.push(longCode); } },
    },
    starlight({
      title: 'Viareto docs',
      favicon: '/favicon.svg',
      components: {
        Footer: './src/components/Footer.astro',
        Head: './src/components/Head.astro',
        Hero: './src/components/Hero.astro',
        PageTitle: './src/components/PageTitle.astro',
        SiteTitle: './src/components/SiteTitle.astro',
        SocialIcons: './src/components/SocialIcons.astro',
      },
      head: [
        // The tabs begin with the system of the reader. A choice stays.
        {
          tag: 'script',
          content: `try { const key = 'starlight-synced-tabs__system'; if (!localStorage.getItem(key)) { const agent = navigator.userAgent; localStorage.setItem(key, /Windows/.test(agent) ? 'Windows' : /Linux|X11/.test(agent) && !/Android/.test(agent) ? 'Linux' : 'macOS'); } } catch {}`,
        },
        { tag: 'meta', attrs: { property: 'og:image', content: 'https://docs.viareto.com/og.png' } },
        { tag: 'meta', attrs: { property: 'og:image:alt', content: 'Viareto docs. A browser picker for Mac, Windows, and Linux.' } },
        { tag: 'meta', attrs: { name: 'twitter:image', content: 'https://docs.viareto.com/og.png' } },
      ],
      editLink: { baseUrl: 'https://github.com/stokaro/viareto/edit/main/docs/site/' },
      customCss: ['./src/styles/fonts.css', './src/styles/theme.css'],
      sidebar: [
        {
          label: 'Start here',
          items: [
            { label: 'Overview', slug: 'index' },
            { label: 'Get and install Viareto', slug: 'start/install' },
            { label: 'Make it the default browser', slug: 'start/default-browser' },
            { label: 'Your first rule', slug: 'start/first-rule' },
            { label: 'How Viareto decides', slug: 'start/how-viareto-decides' },
          ],
        },
        {
          label: 'Open links where you want',
          items: [
            { label: 'In different browsers', slug: 'guides/open-links-in-different-browsers' },
            { label: 'In a Chrome profile', slug: 'guides/open-links-in-a-chrome-profile' },
            { label: 'In a private window', slug: 'guides/open-links-in-a-private-window' },
            { label: 'Ask at each click', slug: 'guides/choose-a-browser-for-each-link' },
            { label: 'By time of day or Focus', slug: 'guides/change-default-browser-by-time' },
            { label: 'Links from Slack', slug: 'guides/slack-links-in-another-browser' },
            { label: 'Links from Outlook and Teams', slug: 'guides/outlook-and-teams-links' },
            { label: 'Links from Discord', slug: 'guides/discord-links-in-another-browser' },
            { label: 'Google Meet in Chrome', slug: 'guides/google-meet-links-in-chrome' },
            { label: 'Zoom links in the app', slug: 'guides/zoom-links-in-the-app' },
          ],
        },
        {
          label: 'Rules',
          items: [
            { label: 'Work with rules', slug: 'guides/rules' },
            { label: 'Rule examples', slug: 'guides/rule-examples' },
            { label: 'Import rules from another app', slug: 'guides/import' },
            { label: 'Change from Velja', slug: 'guides/from-velja' },
            { label: 'Use several computers', slug: 'guides/several-computers' },
          ],
        },
        {
          label: 'Do more with links',
          items: [
            { label: 'Profiles and private windows', slug: 'guides/profiles' },
            { label: 'Open links in desktop apps', slug: 'guides/apps' },
            { label: 'Clean links', slug: 'guides/clean-links' },
            { label: 'Send links from a web page', slug: 'guides/web-pages' },
            { label: 'Open waiting links', slug: 'guides/waiting-links' },
            { label: 'See where links went', slug: 'guides/history' },
            { label: 'Change links with a script', slug: 'guides/scripts' },
            { label: 'Use Shortcuts and Focus on a Mac', slug: 'guides/shortcuts' },
            { label: 'Run a program for a link', slug: 'guides/automations' },
            { label: 'Stop using Viareto', slug: 'guides/stop' },
          ],
        },
        {
          label: 'Questions and problems',
          items: [
            { label: 'Questions and answers', slug: 'help/questions' },
            { label: "Links don't arrive", slug: 'help/no-links' },
            { label: 'A link opens in the wrong place', slug: 'help/wrong-place' },
            { label: 'A profile is missing', slug: 'help/missing-profile' },
            { label: 'Messages and what they mean', slug: 'help/messages' },
            { label: 'Get help', slug: 'support' },
          ],
        },
        {
          label: 'Editions and price',
          collapsed: true,
          items: [
            { label: 'Free mode and the full version', slug: 'editions/free-mode' },
            { label: 'Two editions for the Mac', slug: 'editions/mac' },
            { label: 'Windows and Linux', slug: 'editions/windows-linux' },
            { label: 'Privacy', slug: 'privacy' },
          ],
        },
        {
          label: 'Reference',
          collapsed: true,
          items: [
            { label: 'Settings, page by page', slug: 'reference/settings' },
            { label: 'The menu', slug: 'reference/menu' },
            { label: 'Keys', slug: 'reference/keys' },
            { label: 'Conditions of a rule', slug: 'reference/conditions' },
            { label: 'Browsers', slug: 'reference/browsers' },
            { label: 'Services with an app', slug: 'reference/services' },
            { label: 'Script objects', slug: 'reference/scripts' },
            { label: 'Command line', slug: 'reference/command-line' },
            { label: 'Links that control Viareto', slug: 'reference/url-scheme' },
            { label: 'Settings file', slug: 'reference/settings-file' },
            { label: 'Policies for organizations', slug: 'reference/policies' },
          ],
        },
      ],
    }),
  ],
});

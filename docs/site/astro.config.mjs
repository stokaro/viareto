// @ts-check
import { defineConfig, passthroughImageService } from 'astro/config';
import starlight from '@astrojs/starlight';

// There is one documentation, for the latest version, at the root of the site.
export default defineConfig({
  site: 'https://docs.viareto.com',
  trailingSlash: 'always',
  // The screenshots are lossless and small already.
  image: { service: passthroughImageService() },
  integrations: [
    starlight({
      title: 'Viareto docs',
      logo: { src: './public/favicon.svg', alt: '' },
      favicon: '/favicon.svg',
      social: [
        { icon: 'external', label: 'viareto.com', href: 'https://viareto.com/' },
        { icon: 'github', label: 'GitHub', href: 'https://github.com/stokaro/viareto' },
      ],
      editLink: { baseUrl: 'https://github.com/stokaro/viareto/edit/main/docs/site/' },
      customCss: ['./src/styles/fonts.css', './src/styles/theme.css'],
      sidebar: [
        {
          label: 'Start here',
          items: [
            { label: 'What Viareto does', slug: 'index' },
            { label: 'Get and install Viareto', slug: 'start/install' },
            { label: 'Make it the default browser', slug: 'start/default-browser' },
            { label: 'Your first rule', slug: 'start/first-rule' },
          ],
        },
        {
          label: 'Open links where you want',
          items: [
            { label: 'In different browsers', slug: 'guides/open-links-in-different-browsers' },
            { label: 'In a Chrome profile', slug: 'guides/open-links-in-a-chrome-profile' },
            { label: 'Ask at each click', slug: 'guides/choose-a-browser-for-each-link' },
            { label: 'By time of day or Focus', slug: 'guides/change-default-browser-by-time' },
            { label: 'Google Meet in Chrome', slug: 'guides/google-meet-links-in-chrome' },
            { label: 'Links from Slack', slug: 'guides/slack-links-in-another-browser' },
            { label: 'Links from Outlook and Teams', slug: 'guides/outlook-and-teams-links' },
            { label: 'Links from Discord', slug: 'guides/discord-links-in-another-browser' },
            { label: 'Zoom links in the app', slug: 'guides/zoom-links-in-the-app' },
          ],
        },
        {
          label: 'Do more with links',
          items: [
            { label: 'Work with rules', slug: 'guides/rules' },
            { label: 'Profiles and private windows', slug: 'guides/profiles' },
            { label: 'Open waiting links', slug: 'guides/waiting-links' },
            { label: 'Open links in desktop apps', slug: 'guides/apps' },
            { label: 'Clean links', slug: 'guides/clean-links' },
            { label: 'Change links with a script', slug: 'guides/scripts' },
            { label: 'Send links from a web page', slug: 'guides/web-pages' },
            { label: 'Use several computers', slug: 'guides/several-computers' },
            { label: 'Import rules from another app', slug: 'guides/import' },
            { label: 'Use Shortcuts and Focus on a Mac', slug: 'guides/shortcuts' },
            { label: 'Run a program for a link', slug: 'guides/automations' },
            { label: 'Stop using Viareto', slug: 'guides/stop' },
          ],
        },
        {
          label: 'Questions and problems',
          items: [
            { label: 'Questions and answers', slug: 'help/questions' },
            { label: 'Links do not arrive', slug: 'help/no-links' },
            { label: 'A link opens in the wrong place', slug: 'help/wrong-place' },
            { label: 'A profile is missing', slug: 'help/missing-profile' },
          ],
        },
        {
          label: 'Editions',
          items: [
            { label: 'Two editions for the Mac', slug: 'editions/mac' },
            { label: 'Free mode and the full version', slug: 'editions/free-mode' },
            { label: 'Windows and Linux', slug: 'editions/windows-linux' },
          ],
        },
        {
          label: 'Reference',
          items: [
            { label: 'Keys', slug: 'reference/keys' },
            { label: 'Conditions of a rule', slug: 'reference/conditions' },
            { label: 'Script objects', slug: 'reference/scripts' },
            { label: 'Command line', slug: 'reference/command-line' },
            { label: 'Links that control Viareto', slug: 'reference/url-scheme' },
            { label: 'Settings file', slug: 'reference/settings-file' },
            { label: 'Policies for organizations', slug: 'reference/policies' },
          ],
        },
        {
          label: 'Privacy and support',
          items: [
            { label: 'Privacy', slug: 'privacy' },
            { label: 'Get help', slug: 'support' },
          ],
        },
      ],
    }),
  ],
});

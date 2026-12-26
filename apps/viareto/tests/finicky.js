// A made-up configuration of Finicky, for the picture of the import.
const work = { name: "Google Chrome", profile: "Work" };

export default {
  defaultBrowser: "Firefox",
  handlers: [
    { match: ["wiki.example/*", "https://docs.example/team/*"], browser: work },
    { match: "shop.example/*", browser: "Orion" },
    { match: "code.example/*/pull/*", browser: "Firefox" },
    {
      match: (url, { opener }) => opener?.name === "Mail",
      browser: "Safari",
    },
  ],
};

// The sites whose links Viareto decides about.
//
// The list is the list of permissions that the user has given: a site is on it
// exactly when the browser lets the extension see its address. So it is also
// right when the user takes a permission away in the browser itself.

/** The host in what a user types, or null. Subdomains belong to it. */
export function host(text) {
  const typed = text.trim().toLowerCase();
  const address = /^[a-z][a-z0-9+.-]*:\/\//.test(typed) ? typed : `https://${typed}`;
  let url;
  try {
    url = new URL(address);
  } catch {
    return null;
  }
  const name = url.hostname.replace(/^(\*|www)\./, "").replace(/\.$/, "");
  const isHost = /^[a-z0-9_-]+(\.[a-z0-9_-]+)+$/.test(name) || name === "localhost";
  return isHost && /^https?:$/.test(url.protocol) ? name : null;
}

/** The permission for a site with its subdomains. */
export const pattern = (site) => `*://*.${site}/*`;

/** The sites in a list of permissions, in the order of the alphabet. */
export function sites(origins) {
  const names = (origins ?? []).map((origin) => /^\*:\/\/\*\.([^/*]+)\/\*$/.exec(origin)?.[1]);
  return [...new Set(names.filter(Boolean))].sort();
}

/** Whether the address is on one of the sites. */
export function isOn(names, address) {
  let url;
  try {
    url = new URL(address);
  } catch {
    return false;
  }
  const isWeb = url.protocol === "http:" || url.protocol === "https:";
  return isWeb && names.some((name) => `.${url.hostname}`.endsWith(`.${name}`));
}

/** What Chromium does with a navigation to one of the sites. */
export function rules(names, page) {
  return names.map((site, index) => ({
    id: index + 1,
    priority: 1,
    condition: {
      regexFilter: `^https?://([^/?#]*\\.)?${site.replaceAll(".", "\\.")}(:[0-9]+)?(/|$|\\?).*`,
      resourceTypes: ["main_frame"],
      // A form that sends something has to reach its site.
      requestMethods: ["get"],
    },
    action: { type: "redirect", redirect: { regexSubstitution: `${page}#\\0` } },
  }));
}

// The addresses that go to Viareto, and the command that carries them.
// docs/url-scheme.md describes the command.

const WEB = new Set(["http:", "https:"]);

// The views of a page that a browser makes itself, by their scheme. Each has
// the address of the page in the parameter "url".
const READERS = new Set(["about:", "read:", "chrome-distiller:"]);

function parse(address) {
  try {
    return new URL(address);
  } catch {
    return null;
  }
}

/**
 * The web address that another browser can open, or null when there is none.
 * A page in the reader mode or in the view of its source has the address of
 * the page itself.
 */
export function original(address) {
  const text = (address ?? "").trim().replace(/^view-source:/i, "");
  const url = parse(text);
  if (url === null) {
    return null;
  }
  if (WEB.has(url.protocol)) {
    return text;
  }
  if (!READERS.has(url.protocol)) {
    return null;
  }
  const inner = url.searchParams.get("url");
  const page = parse(inner ?? "");
  return page !== null && WEB.has(page.protocol) ? inner : null;
}

/** The link that hands an address to Viareto. */
export function command(address) {
  return `viareto:open?url=${encodeURIComponent(address)}&from=extension`;
}

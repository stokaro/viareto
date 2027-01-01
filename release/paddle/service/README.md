# Sell a single Viareto license with Paddle Billing

Use Node.js 24 LTS (24.2 or newer) for key generation, tests and the service. No npm dependencies. The Mac app never calls this service. A buyer opens a website, pays Paddle and pastes the emailed key into Settings in the direct edition. App Store purchases stay with Apple.

## Set up the sandbox first

1. In Paddle Billing, create a [product](https://developer.paddle.com/api-reference/products/create-product/) for the downloaded full version and a [one-time price](https://developer.paddle.com/api-reference/prices/create-price/). Choose the seller-approved amount, currency and tax treatment. Set both quantity limits to **1** and leave the billing cycle and trial empty. Use a dedicated product and price for one license. Bundles, subscriptions, free checkouts and multiple seats are outside this flow.
2. Generate an Ed25519 key pair on a trusted host. A new private file is created with mode 0600. The command prints only the public key for the server and the Mac build. Keep the private key in a secret store and back it up. Replacing it breaks compatibility with previously issued licenses and installed applications.
3. Deploy the webhook service and configure the website and Paddle as described below. Keep sandbox and live deployments separate, including their keys, databases, URLs, credentials and catalog IDs. Changing an environment label does not convert an account or price.
4. Use [Paddle's sandbox checkout](https://developer.paddle.com/build/checkout/build-overlay-checkout/) to make a one-time test purchase. Check the transaction, delivery, activation after restart and rejection by the App Store / live builds. The simulator alone cannot pass the service's lookup of a real sandbox order. Test a retry by replaying the notification. One transaction should still have only one email submission.
5. Before enabling live payments, confirm terms for commercial use of the downloaded app, refunds, privacy disclosures, verified sending domain, support access and the [Paddle go-live checklist](https://developer.paddle.com/build/go-live-checklist/). Build the direct application with the live configuration and enable sales on the website only after the delivery service is ready. Neither the repository nor the tests create a product or take payments.

Run from this directory. Use a private directory outside the repository and web root for keys, configuration and the database.

```sh
node --test service.test.mjs
node config.mjs keygen /private/viareto/sandbox.pem
```

## Website

[stokaro/viareto.com](https://github.com/stokaro/viareto.com#paddle-billing) owns the checkout page, its build configuration and browser tests. Use the same `PADDLE_ENV`, `PADDLE_PRODUCT_ID` and `PADDLE_PRICE_ID` for the site and the delivery service. Only the site needs the public `PADDLE_CLIENT_TOKEN`. Keep all service credentials out of the website build.

Set `VIARETO_CHECKOUT_URL` in the direct Mac build to the sandbox site's HTTPS `/buy` URL for testing and to `https://viareto.com/buy` for live sales. The page sells one item from the catalog. It blocks automatic `_ptxn` transaction links, so keep Paddle's [default payment link](https://developer.paddle.com/build/transactions/default-payment-link/) for existing transactions separate. Only the service can issue a key after verifying an order.

## Private service

Provide these fields in a private file or service environment.

| Field | Value |
| --- | --- |
| `PADDLE_ENV` | `sandbox` or `live`, matching the site and Mac build |
| `PADDLE_PRODUCT_ID` | The product ID `pro_…` for the direct download |
| `PADDLE_PRICE_ID` | The one-time price ID `pri_…` for that product |
| `PADDLE_API_KEY` | An API key for that environment with [read permissions](https://developer.paddle.com/api-reference/about/permissions/) for `transaction.read`, `customer.read` and `adjustment.read`. Monitor key expiry |
| `PADDLE_WEBHOOK_SECRET` | Endpoint secret of this notification destination, beginning with `pdl_ntfset_` |
| `VIARETO_LICENSE_KEY_FILE` | Absolute path to the matching private PKCS#8 PEM file, available only to this service |
| `VIARETO_LICENSE_PUBLIC_KEY` | The same 64 lowercase hex characters as in the direct Mac build |
| `RESEND_API_KEY`, `MAIL_FROM` | [Send-only Resend key](https://resend.com/docs/dashboard/api-keys/permissions) and plain sender email address on the verified domain. Disable open and click tracking |
| `SANDBOX_RECIPIENT` | Required tester email in sandbox, unset in live. Sandbox emails go only to this address |
| `ORDERS_DB` | Absolute path to a persistent local SQLite file in a protected directory |
| `PORT` | Optional local TCP port, default 8787 |

```sh
umask 077
node --env-file=/private/viareto/server.env service.mjs
```

Run one supervised instance. Proxy only HTTPS POST requests to `http://127.0.0.1:8787/webhook`, with the original body and `Paddle-Signature` header unchanged. Keep the server clock synchronized. Configure a Paddle notification destination for `transaction.completed` with API version 1. Disable request-body logging. Protect and back up the database, which holds transaction/customer IDs and delivery state. It contains no license, email address, links or settings.

## Delivery and recovery

The service [verifies the raw signature](https://developer.paddle.com/webhooks/about/signature-verification/) and timestamp, checks the completed single-item purchase and queues one row per environment and transaction before returning HTTP 200. Unrelated or ineligible orders receive a 200 without an email. On each delivery attempt the service [retrieves the order](https://developer.paddle.com/api-reference/transactions/get-transaction/) from the matching Paddle account with its customer and adjustments. An inconsistent order, active refund or other non-rejected adjustment stops delivery. No customer fields from the checkout page or custom data determine the recipient.

The key is the ASCII string `viareto.v1.<environment>.<transaction_id>`, a period and its Ed25519 signature encoded as unpadded base64url. The signature covers exactly the string before that last period. An already issued offline key has no remote revocation, account binding or device limit. Handle refunds and chargebacks in Paddle under the seller's terms. A refunded buyer may still have a valid key.

Monitor service errors, Paddle delivery failures and Resend bounces. Compare completed sales against the order table, particularly after catalog changes. A sent row means Resend accepted the message. Investigate pending or review rows with a private SQLite client.

```sql
SELECT environment, id, attempts, state FROM orders WHERE state <> 'sent';
```

- If the order lookup returns HTTP 403, check all three API key permissions. The request uses `include=customer,adjustments` to verify the recipient and check for refunds. Restore access in the matching Paddle environment and restart the service if the key changed. Pending orders retry automatically.
- A missing row after a failed notification or misconfigured price requires correcting the configuration and replaying the event in Paddle. Replays of an existing row do not reset it.
- Pending rows retry after 30 seconds with exponential backoff up to one hour. A crash leaves a 60-second lease. After 23 hours, automatic retries stop for review before the [24-hour Resend deduplication window](https://resend.com/changelog/idempotency-keys) ends.
- For a review row, check the exact transaction and delivery in both dashboards first. If accepted, mark the row sent. If still paid and undelivered, fix the cause, then reset only that specific row to `state = 'pending', attempts = 0, first_attempt = NULL, due = 0` while the service is stopped. A retry beyond 24 hours can send a second email, but signs the same key.
- For a lost key, confirm ownership privately against the original Paddle order. Re-send only to the verified purchaser after checking for refunds and prior delivery. Preserve the row and original signing key. Never ask someone to post a key or their receipt in a public issue.

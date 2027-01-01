import { createHmac, sign, timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';
import { DatabaseSync } from 'node:sqlite';
import { serverConfig } from './config.mjs';

function authentic(raw, header, secret) {
    if (typeof header !== 'string') return false;
    const fields = header.split(';').map(field => field.trim());
    const timestamps = fields.filter(field => field.startsWith('ts='));
    if (timestamps.length !== 1 || !/^ts=\d{10}$/.test(timestamps[0])) return false;
    const ts = timestamps[0].slice(3);
    if (Math.abs(Math.floor(Date.now() / 1000) - Number(ts)) > 5) return false;
    const expected = createHmac('sha256', secret).update(ts + ':').update(raw).digest();
    return fields.some(field => /^h1=[0-9a-f]{64}$/i.test(field)
        && timingSafeEqual(expected, Buffer.from(field.slice(3), 'hex')));
}

function eligible(order, config) {
    if (!Array.isArray(order?.items) || order.items.length !== 1) return false;
    const item = order.items[0];
    return /^txn_[a-z0-9]{26}$/.test(order.id) && order.status === 'completed'
        && order.subscription_id === null && item?.quantity === 1
        && item.price?.id === config.priceId && item.price.product_id === config.productId
        && item.price.billing_cycle === null && /^ctm_[a-z0-9]{26}$/.test(order.customer_id)
        && /^[1-9]\d*$/.test(order.details?.totals?.grand_total);
}

// Acknowledge only after a durable insert. The transaction, not the notification,
// identifies one license even if Paddle sends a second event for the same sale.
export function orders(file) {
    const db = new DatabaseSync(file);
    db.exec(`
        PRAGMA synchronous = FULL;
        CREATE TABLE IF NOT EXISTS orders (
            environment TEXT NOT NULL, id TEXT NOT NULL, customer TEXT NOT NULL,
            due INTEGER NOT NULL DEFAULT 0, attempts INTEGER NOT NULL DEFAULT 0,
            state TEXT NOT NULL DEFAULT 'pending', first_attempt INTEGER,
            PRIMARY KEY (environment, id)
        );
        CREATE INDEX IF NOT EXISTS ready ON orders(environment, state, due);
    `);
    return db;
}

async function receive(req, config, enqueue) {
    if (req.method !== 'POST' || req.url !== '/webhook') return 404;
    const chunks = [];
    let size = 0;
    for await (const chunk of req.iterator({ destroyOnReturn: false })) {
        size += chunk.length;
        if (size > 256 * 1024) {
            req.resume();
            return 413;
        }
        chunks.push(chunk);
    }
    const raw = Buffer.concat(chunks);
    if (!authentic(raw, req.headers['paddle-signature'], config.secret)) return 401;
    let event;
    try {
        event = JSON.parse(raw.toString('utf8'));
    } catch {
        return 400;
    }
    if (event?.event_type === 'transaction.completed' && eligible(event.data, config)) {
        enqueue.run(config.environment, event.data.id, event.data.customer_id);
    }
    return 200;
}

export function webhooks(db, config) {
    const enqueue = db.prepare(`INSERT INTO orders (environment, id, customer)
        VALUES (?, ?, ?) ON CONFLICT(environment, id) DO NOTHING`);
    return createServer(async (req, res) => {
        try {
            res.writeHead(await receive(req, config, enqueue)).end();
        } catch {
            // Do not log request data, customer information or credentials.
            console.error('Cannot record a Paddle notification. Check the orders database.');
            res.writeHead(503).end();
        }
    });
}

// Shared with the interoperability test for the native offline verifier.
export function licenseFor(environment, id, key) {
    if (!['live', 'sandbox'].includes(environment) || !/^txn_[a-z0-9]{26}$/.test(id)
        || key.asymmetricKeyType !== 'ed25519') throw new Error('Invalid license input');
    const payload = 'viareto.v1.' + environment + '.' + id;
    return payload + '.' + sign(null, Buffer.from(payload), key).toString('base64url');
}

class PaddlePermissionError extends Error {}

async function deliver(order, config, request) {
    // Reconcile against the right account and environment, even after a delayed replay.
    // Never use a buyer-controlled custom_data field to choose a recipient.
    const response = await request(config.api + '/transactions/' + order.id + '?include=customer,adjustments', {
        headers: { Authorization: 'Bearer ' + config.apiKey, 'Paddle-Version': '1' },
        redirect: 'error', signal: AbortSignal.timeout(10_000),
    });
    if (response.status === 403) {
        throw new PaddlePermissionError(
            'Paddle denied the order lookup (403). Check PADDLE_API_KEY for transaction.read, customer.read and adjustment.read.');
    }
    if (!response.ok) throw new Error('Paddle lookup failed');
    const { data } = await response.json();
    if (!eligible(data, config) || data.id !== order.id || data.customer_id !== order.customer
        || data.customer?.id !== order.customer || !data.customer.email
        || data.adjustments?.some(adj => adj.status !== 'rejected')) {
        throw new Error('Order needs review');
    }

    const license = licenseFor(config.environment, order.id, config.key);
    const mail = await request('https://api.resend.com/emails', {
        method: 'POST', redirect: 'error', signal: AbortSignal.timeout(10_000),
        headers: {
            Authorization: 'Bearer ' + config.mailKey, 'Content-Type': 'application/json',
            'Idempotency-Key': 'viareto/' + config.environment + '/' + order.id,
        },
        body: JSON.stringify({
            from: config.from, to: config.recipient ?? data.customer.email,
            subject: (config.recipient ? '[Sandbox] ' : '') + 'Your Viareto license',
            text: [
                'Copy the entire key below. In Viareto for macOS downloaded from the website, choose Settings → General → Paste License Key.',
                license,
                'Keep this email to activate Viareto again. The Mac App Store edition uses your Apple Account instead.',
                'For help, write to ask@stokaro.com.',
            ].join('\n\n'),
        }),
    });
    if (!mail.ok || !(await mail.json()).id) throw new Error('Mail submission failed');
}

export async function sendNext(db, config, request = fetch, now = Date.now()) {
    // The short lease survives a crash. A Resend idempotency key lasts for 24 hours.
    const order = db.prepare(`UPDATE orders SET due = ?, attempts = attempts + 1,
        first_attempt = COALESCE(first_attempt, ?)
        WHERE rowid = (SELECT rowid FROM orders WHERE environment = ? AND state = 'pending'
            AND due <= ? ORDER BY due LIMIT 1) RETURNING *`)
        .get(now + 60_000, now, config.environment, now);
    if (!order) return false;
    const finish = db.prepare('UPDATE orders SET state = ? WHERE environment = ? AND id = ?');
    if (now - order.first_attempt >= 23 * 3_600_000) {
        finish.run('review', order.environment, order.id);
        throw new Error('Check delivery before retrying outside the idempotency window');
    }
    try {
        await deliver(order, config, request);
    } catch (error) {
        const delay = Math.min(3_600_000, 30_000 * 2 ** (order.attempts - 1));
        db.prepare('UPDATE orders SET due = ? WHERE environment = ? AND id = ?')
            .run(now + delay, order.environment, order.id);
        throw error;
    }
    finish.run('sent', order.environment, order.id);
    return true;
}

if (import.meta.main) {
    const config = serverConfig(process.env);
    const db = orders(config.database);
    webhooks(db, config).listen(Number(process.env.PORT ?? 8787), '127.0.0.1');
    async function pump() {
        try {
            await sendNext(db, config);
        } catch (error) {
            // Only log messages we control. Provider errors can contain customer data.
            console.error(error instanceof PaddlePermissionError ? error.message
                : 'Viareto delivery failed. Check pending and review orders, Paddle and Resend.');
        }
        setTimeout(pump, 1000);
    }
    await pump();
}

import assert from 'node:assert/strict';
import { createHmac, generateKeyPairSync, verify } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, statSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { checkoutConfig, publicHex, serverConfig } from './config.mjs';
import { orders, webhooks, sendNext } from './service.mjs';
import { startCheckout } from './public/checkout.mjs';

const suffix = '01h123456789abcdefghjkmnpq';
const fakeKey = suffix + '_' + 'x'.repeat(22) + '_abc';
const { privateKey, publicKey } = generateKeyPairSync('ed25519');
const settings = {
    PADDLE_ENV: 'sandbox',
    PADDLE_PRODUCT_ID: 'pro_' + suffix,
    PADDLE_PRICE_ID: 'pri_' + suffix,
    PADDLE_CLIENT_TOKEN: 'test_' + suffix + '1',
    PADDLE_API_KEY: 'pdl_sdbx_apikey_' + fakeKey,
    PADDLE_WEBHOOK_SECRET: 'pdl_ntfset_' + suffix,
    VIARETO_LICENSE_PUBLIC_KEY: publicHex(privateKey),
    VIARETO_TERMS_URL: 'https://store.example/terms',
    VIARETO_REFUND_URL: 'https://store.example/refunds',
    VIARETO_PRIVACY_URL: 'https://store.example/privacy',
    MAIL_FROM: 'store@store.example',
    SANDBOX_RECIPIENT: 'operator@store.example',
    RESEND_API_KEY: 'test-only',
    ORDERS_DB: join(tmpdir(), 'unused'),
};
const config = serverConfig(settings, privateKey);
const order = {
    id: 'txn_' + suffix, status: 'completed', subscription_id: null,
    customer_id: 'ctm_' + suffix,
    items: [{ price: { id: settings.PADDLE_PRICE_ID, product_id: settings.PADDLE_PRODUCT_ID,
        billing_cycle: null }, quantity: 1 }],
    details: { totals: { grand_total: '499' } },
};
const event = { event_type: 'transaction.completed', data: order };
const raw = JSON.stringify(event, null, 2);
const customer = { id: order.customer_id, email: 'buyer@store.example' };

// Exercise the real HTTP entry point, including body buffering and SQLite persistence.
async function fixture(t) {
    const path = mkdtempSync(join(tmpdir(), 'viareto-orders-'));
    const file = join(path, 'orders.sqlite');
    const db = orders(file);
    const server = webhooks(db, config);
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    t.after(() => {
        server.close();
        db.close();
        rmSync(path, { recursive: true, force: true });
    });
    async function post(body = raw, signature = signed(body)) {
        const response = await fetch('http://127.0.0.1:' + server.address().port + '/webhook', {
            method: 'POST', headers: { 'Paddle-Signature': signature }, body,
        });
        return response.status;
    }
    return { file, db, post };
}

function signed(body, seconds = Math.floor(Date.now() / 1000)) {
    const hash = createHmac('sha256', settings.PADDLE_WEBHOOK_SECRET)
        .update(seconds + ':' + body).digest('hex');
    return 'ts=' + seconds + ';h1=' + hash;
}

function providers(transaction = { ...order, customer }) {
    const calls = [];
    async function request(url, options) {
        calls.push({ url, options });
        if (url.startsWith('https://api.resend.com/')) return Response.json({ id: 'sent' });
        return Response.json({ data: transaction });
    }
    return { calls, request };
}

test('bad signatures, stale or future timestamps, changed whitespace and invalid JSON never queue mail', async t => {
    const { db, post } = await fixture(t);
    const now = Math.floor(Date.now() / 1000);
    for (const header of ['', 'ts=0;h1=x', signed(raw, now - 60), signed(raw, now + 60)]) {
        assert.equal(await post(raw, header), 401);
    }
    assert.equal(await post(JSON.stringify(event), signed(raw)), 401);
    assert.equal(await post('{'), 400);
    assert.equal(await post('x'.repeat(300_000)), 413);
    assert.equal(await sendNext(db, config, providers().request), false);
});

test('other sales, subscriptions, unpaid orders and multiple seats do not issue a license', async t => {
    const { db, post } = await fixture(t);
    const item = order.items[0];
    for (const change of [
        { status: 'paid' }, { subscription_id: 'sub_' + suffix }, { items: [] },
        { id: 'txn_123' }, { details: { totals: { grand_total: '0' } } },
        { items: [item, item] }, { items: [{ ...item, quantity: 2 }] },
        ...[{ product_id: 'pro_other' }, { id: 'pri_other' }, { billing_cycle: {} }]
            .map(fields => ({ items: [{ ...item, price: { ...item.price, ...fields } }] })),
    ]) {
        assert.equal(await post(JSON.stringify({ ...event, data: { ...order, ...change } })), 200);
    }
    assert.equal(await post(JSON.stringify({ ...event, event_type: 'transaction.created' })), 200);
    assert.equal(await sendNext(db, config, providers().request), false);
});

test('retries and process restarts produce one signed key and one sandbox message', async t => {
    const { file, post } = await fixture(t);
    assert.equal(await post(raw, signed(raw).replace(';', ';h1=' + '0'.repeat(64) + ';')), 200);
    assert.equal(await post(), 200);
    const db = orders(file);
    t.after(() => db.close());
    const { calls, request } = providers();
    assert.equal(await sendNext(db, config, request), true);
    assert.equal(await post(), 200);
    assert.equal(await sendNext(db, config, request), false);
    assert.equal(calls.length, 2);
    assert.equal(calls[0].url, 'https://sandbox-api.paddle.com/transactions/' + order.id + '?include=customer,adjustments');
    const mail = calls[1];
    assert.equal(mail.url, 'https://api.resend.com/emails');
    const body = JSON.parse(mail.options.body);
    assert.equal(body.to, settings.SANDBOX_RECIPIENT);
    assert.ok(!body.text.includes(customer.email));
    const key = body.text.match(/viareto\.v1\.sandbox\.txn_[a-z0-9]{26}\.[\w-]{86}/)[0];
    const payload = 'viareto.v1.sandbox.' + order.id;
    assert.ok(key.startsWith(payload + '.'));
    assert.ok(verify(null, Buffer.from(payload), publicKey, Buffer.from(key.split('.').at(-1), 'base64url')));
});

test('live delivery uses the customer from Paddle, ignoring custom data', async t => {
    const { db, post } = await fixture(t);
    const liveConfig = serverConfig({ ...settings, PADDLE_ENV: 'live',
        PADDLE_API_KEY: 'pdl_live_apikey_' + fakeKey, SANDBOX_RECIPIENT: undefined }, privateKey);
    await post();
    // Pending sandbox orders must not move to a live sender when the environment changes.
    assert.equal(await sendNext(db, liveConfig, providers().request), false);
    const liveServer = webhooks(db, liveConfig);
    await new Promise(resolve => liveServer.listen(0, '127.0.0.1', resolve));
    t.after(() => liveServer.close());
    const data = JSON.stringify({ ...event, data: { ...order, custom_data: { email: 'other@store.example' } } });
    await fetch('http://127.0.0.1:' + liveServer.address().port + '/webhook', {
        method: 'POST', headers: { 'Paddle-Signature': signed(data) }, body: data,
    });
    const { calls, request } = providers();
    assert.equal(await sendNext(db, liveConfig, request), true);
    assert.match(calls[0].url, /^https:\/\/api\.paddle\.com\//);
    const body = JSON.parse(calls[1].options.body);
    assert.equal(body.to, customer.email);
    assert.match(body.text, /viareto\.v1\.live\./);
});

test('an order under refund or with an inconsistent Paddle record does not send mail', async t => {
    for (const change of [{ adjustments: [{ action: 'refund', status: 'approved' }] },
        { id: 'txn_other' }, { status: 'paid' }, { customer: { ...customer, id: 'ctm_other' } }]) {
        const { db, post } = await fixture(t);
        const { calls, request } = providers({ ...order, customer, ...change });
        await post();
        await assert.rejects(sendNext(db, config, request));
        assert.equal(calls.length, 1);
    }
});

test('a provider outage retries the same message with a stable idempotency key', async t => {
    const { db, post } = await fixture(t);
    const { calls, request } = providers();
    await post();
    const now = Date.now();
    await assert.rejects(sendNext(db, config, async (...args) => {
        const response = await request(...args);
        return calls.length === 2 ? new Response('', { status: 503 }) : response;
    }, now));
    assert.equal(await sendNext(db, config, request, now), false);
    assert.equal(await sendNext(db, config, request, now + 120_000), true);
    assert.equal(calls[1].options.body, calls[3].options.body);
    assert.ok(calls[1].options.headers['Idempotency-Key']);
    assert.equal(calls[1].options.headers['Idempotency-Key'], calls[3].options.headers['Idempotency-Key']);
});

test('checkout contains only public fields and refuses mixed environments or signing keys', () => {
    const page = checkoutConfig(settings);
    assert.deepEqual(Object.keys(page).sort(), ['environment', 'priceId', 'privacy', 'refund', 'terms', 'token']);
    assert.throws(() => checkoutConfig({ ...settings, PADDLE_ENV: 'live' }));
    assert.throws(() => checkoutConfig({ ...settings, PADDLE_CLIENT_TOKEN: settings.PADDLE_API_KEY }));
    assert.throws(() => checkoutConfig({ ...settings, PADDLE_CLIENT_TOKEN: 'test_' + suffix }));
    assert.throws(() => serverConfig({ ...settings, PADDLE_API_KEY: 'pdl_sdbx_apikey_' + suffix }, privateKey));
    assert.throws(() => checkoutConfig({ ...settings, VIARETO_TERMS_URL: 'javascript:noop()' }));
    assert.throws(() => serverConfig({ ...settings, PADDLE_ENV: 'live' }, privateKey));
    assert.throws(() => serverConfig({ ...settings, SANDBOX_RECIPIENT: '' }, privateKey));
    assert.throws(() => serverConfig(settings, generateKeyPairSync('ed25519').privateKey));
});

test('checkout loads a localized price and opens one item only after a click', async () => {
    const page = checkoutConfig(settings);
    const elements = {};
    const element = id => elements[id] ??= {};
    let initialized, opened, sandbox;
    const provider = {
        Environment: { set: value => sandbox = value },
        Initialize: options => initialized = options,
        PricePreview: async () => ({ data: { details: { lineItems: [{
            price: { id: page.priceId, billingCycle: null, quantity: { maximum: 1 } },
            formattedTotals: { total: '€5' },
        }] } } }),
        Checkout: { open: options => opened = options },
    };
    await startCheckout(page, provider, element);
    assert.equal(sandbox, 'sandbox');
    assert.equal(initialized.token, page.token);
    assert.equal(opened, undefined);
    assert.ok(element('buy').textContent.includes('€5'));
    element('buy').onclick();
    assert.deepEqual(opened.items, [{ priceId: page.priceId, quantity: 1 }]);
    initialized.eventCallback({ name: 'checkout.completed' });
    assert.equal(element('buy').disabled, true);
    assert.match(element('status').textContent, /email/);
});

test('checkout cannot sell a recurring price or one with an adjustable quantity', async () => {
    const page = checkoutConfig(settings);
    for (const price of [
        { id: page.priceId, billingCycle: {}, quantity: { maximum: 1 } },
        { id: page.priceId, billingCycle: null, quantity: { maximum: 100 } },
    ]) {
        const elements = { buy: { disabled: true } };
        const item = { price, formattedTotals: { total: '€5' } };
        const provider = {
            Environment: { set() {} }, Initialize() {},
            PricePreview: async () => ({ data: { details: { lineItems: [item] } } }),
        };
        await startCheckout(page, provider, id => elements[id] ??= {});
        assert.equal(elements.buy.disabled, true);
        assert.equal(elements.buy.onclick, undefined);
        assert.match(elements.status.textContent, /unavailable/);
    }
});

test('delivery pauses for review instead of risking duplicate mail after a long outage', async t => {
    const { db, post } = await fixture(t);
    const { calls, request } = providers();
    const now = Date.now();
    await post();
    await assert.rejects(sendNext(db, config, async () => { throw new Error('timeout'); }, now));
    const later = now + 24 * 3_600_000;
    await assert.rejects(sendNext(db, config, request, later), /before retrying/);
    await post();
    assert.equal(await sendNext(db, config, request, later), false);
    assert.equal(calls.length, 0);
});

test('key generation refuses the public site, symlinks to it and existing files', {
    skip: process.platform === 'win32',
}, t => {
    const folder = mkdtempSync(join(tmpdir(), 'viareto-keys-'));
    t.after(() => rmSync(folder, { recursive: true, force: true }));
    const generate = path => spawnSync(process.execPath, [join(import.meta.dirname, 'config.mjs'), 'keygen', path],
        { encoding: 'utf8' });
    const target = join(folder, 'new.pem');
    const created = generate(target);
    assert.equal(created.status, 0);
    assert.match(created.stdout, /^VIARETO_LICENSE_PUBLIC_KEY=[a-f0-9]{64}\n$/);
    assert.equal(statSync(target).mode & 0o777, 0o600);
    assert.notEqual(generate(target).status, 0);
    const website = join(import.meta.dirname, 'public');
    const alias = join(folder, 'alias');
    symlinkSync(website, alias);
    for (const dir of [website, alias]) {
        assert.match(generate(join(dir, 'test.pem')).stderr, /outside the repository/);
    }
});

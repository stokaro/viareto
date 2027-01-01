import { createPrivateKey, createPublicKey, generateKeyPairSync } from 'node:crypto';
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, resolve, sep } from 'node:path';

function field(env, name, pattern) {
    const value = env[name];
    if (typeof value !== 'string' || !pattern.test(value)) throw new Error('Check ' + name);
    return value;
}

// Resolve the parent too, so a symlink outside the checkout cannot put a
// signing key or the order ledger inside a published directory by mistake.
function privatePath(path) {
    if (!path || !isAbsolute(path)) throw new Error('Provide an absolute path for private files');
    const folder = realpathSync(dirname(path));
    const root = resolve(import.meta.dirname, '../../..');
    const tree = existsSync(join(root, 'Cargo.toml')) ? root : import.meta.dirname;
    const target = existsSync(path) ? realpathSync(path) : folder;
    for (const resolved of [target, folder]) {
        if (resolved === tree || resolved.startsWith(tree + sep)
            || resolved.toLowerCase().split(sep).includes('public')) {
            throw new Error('Keep private files outside the repository and public directories');
        }
    }
    return path;
}

export function publicHex(key) {
    if (key.asymmetricKeyType !== 'ed25519') throw new Error('Expected an Ed25519 signing key');
    return Buffer.from(createPublicKey(key).export({ format: 'jwk' }).x, 'base64url').toString('hex');
}

const email = /^[^@\s,<>;]+@[^@\s,<>;]+$/;

export function serverConfig(env, key = createPrivateKey(readFileSync(privatePath(env.VIARETO_LICENSE_KEY_FILE)))) {
    const environment = field(env, 'PADDLE_ENV', /^(sandbox|live)$/);
    if (publicHex(key) !== env.VIARETO_LICENSE_PUBLIC_KEY) {
        throw new Error('Signing key does not match VIARETO_LICENSE_PUBLIC_KEY');
    }
    const live = environment === 'live';
    if (live && env.SANDBOX_RECIPIENT) throw new Error('Unset SANDBOX_RECIPIENT for live sales');
    return {
        environment, key, database: privatePath(env.ORDERS_DB),
        priceId: field(env, 'PADDLE_PRICE_ID', /^pri_[a-z0-9]{26}$/),
        productId: field(env, 'PADDLE_PRODUCT_ID', /^pro_[a-z0-9]{26}$/),
        secret: field(env, 'PADDLE_WEBHOOK_SECRET', /^pdl_ntfset_\S+$/),
        apiKey: field(env, 'PADDLE_API_KEY', live
            ? /^pdl_live_apikey_[a-z0-9]{26}_[a-zA-Z0-9]{22}_[a-zA-Z0-9]{3}$/
            : /^pdl_sdbx_apikey_[a-z0-9]{26}_[a-zA-Z0-9]{22}_[a-zA-Z0-9]{3}$/),
        api: live ? 'https://api.paddle.com' : 'https://sandbox-api.paddle.com',
        mailKey: field(env, 'RESEND_API_KEY', /^\S+$/),
        from: field(env, 'MAIL_FROM', email),
        recipient: live ? undefined : field(env, 'SANDBOX_RECIPIENT', email),
    };
}

if (import.meta.main) {
    if (process.argv[2] !== 'keygen') {
        throw new Error('Use config.mjs keygen /path/to/private.pem');
    }
    const path = privatePath(process.argv[3]);
    const { privateKey } = generateKeyPairSync('ed25519');
    writeFileSync(path, privateKey.export({ type: 'pkcs8', format: 'pem' }), { mode: 0o600, flag: 'wx' });
    console.log('VIARETO_LICENSE_PUBLIC_KEY=' + publicHex(privateKey));
}

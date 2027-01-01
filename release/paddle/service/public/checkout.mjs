export async function startCheckout(config, paddle, element) {
    const button = element('buy');
    const status = element('status');
    try {
        for (const name of ['terms', 'privacy', 'refund']) element(name).href = config[name];
        if (config.environment === 'sandbox') {
            element('sandbox').hidden = false;
            paddle.Environment.set('sandbox');
        }
        let complete = false;
        paddle.Initialize({
            token: config.token,
            eventCallback(event) {
                if (event.name === 'checkout.completed') {
                    complete = true;
                    button.disabled = true;
                    status.textContent = 'Check your email for your license key. You can close this page.';
                } else if (event.name === 'checkout.error') {
                    status.textContent = 'Checkout could not open. Reload the page or contact support.';
                }
            },
        });
        const items = [{ priceId: config.priceId, quantity: 1 }];
        const preview = await paddle.PricePreview({ items });
        const item = preview.data.details.lineItems[0];
        if (item.price.id !== config.priceId || item.price.billingCycle !== null
            || item.price.quantity?.maximum !== 1) {
            throw new Error('Expected a single, one-time license');
        }
        const price = item.formattedTotals.total;
        if (complete) return;
        if (!price) throw new Error('Missing price');
        button.textContent = 'Buy Viareto · ' + price;
        button.onclick = () => paddle.Checkout.open({ items, settings: { showAddDiscounts: false } });
        button.disabled = false;
        status.textContent = 'Paddle will confirm the total for your billing address.';
    } catch {
        status.textContent = 'Checkout is unavailable. Reload the page or contact support.';
    }
}
